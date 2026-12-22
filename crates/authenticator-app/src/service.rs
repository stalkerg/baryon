// SPDX-License-Identifier: GPL-3.0-only

use authenticator_domain::{
    AuthenticatorItem, GeneratedCode, ItemDraft, LocalEntryState, generate_codes,
};
use authenticator_import::{
    ImportFailure, ImportProvider, ImportSummary, automatic_backup_file_name, export_items,
    export_items_with_password, import_items, plan_backup_pruning,
};
use authenticator_security::{
    CipherTag, CryptoError, OfflineVerifier, PasswordError, PasswordKdf, PasswordVerifier,
    SecretStore, SecretStoreError, StorageKey, StorageKeyError, StorageKeyRef, StorageKeySource,
    decrypt, encrypt,
};
use authenticator_storage::{LibsqlItemRepository, StorageError};
use authenticator_sync::{
    AuthenticatorApiClient, AuthenticatorApiError, AuthenticatorCryptoSyncError, LocalSyncEntry,
    ParsedRemoteEntries, ProtonAPISession, RemoteEncryptionKey, RemoteEntryUpdate,
    RemoteKeySyncError, RemoteSyncEntry, SessionAuthenticationError, SyncError, SyncOperation,
    calculate_sync_operations, encrypt_items_for_remote_key, load_or_create_remote_encryption_keys,
    parse_remote_entries,
};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use chrono::{Local, NaiveDate, Utc};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::Mutex;
use uuid::Uuid;
use zeroize::Zeroizing;

const BACKUP_DIRECTORY_KEY: &str = "backupDirectory";
const LEGACY_BACKUP_DIRECTORY_KEY: &str = "directory";
const BACKUP_PASSWORD_KEY: &str = "password";
const LAST_BACKUP_EPOCH_KEY: &str = "lastBackupEpoch";
const FAILED_UNLOCK_ATTEMPTS_KEY: &str = "failedUnlockAttempts";
const BIOMETRIC_UNLOCK_KEY_ID_KEY: &str = "biometricUnlockKeyId";
const VAULT_ID_KEY: &str = "vaultId";
const PROTON_SIGNOUT_PENDING_KEY: &str = "protonSignoutPending";
const BIOMETRIC_UNLOCK_SECRET_PREFIX: &str = "adapter::biometric::";
const MAX_FAILED_UNLOCK_ATTEMPTS: u8 = 10;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StartupStatus {
    Ready,
    Locked,
    NeedsFallbackConsent { reason: String },
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("secret store error: {0}")]
    SecretStore(#[from] SecretStoreError),
    #[error("domain error: {0}")]
    Domain(#[from] authenticator_domain::DomainError),
    #[error("storage key has invalid length: {0}")]
    InvalidStorageKey(#[from] StorageKeyError),
    #[error("storage key ref is missing adapter key id")]
    MissingAdapterKeyId,
    #[error("fallback storage key ref is missing unsafe key bytes")]
    MissingUnsafeKey,
    #[error("service is not unlocked")]
    NotUnlocked,
    #[error("service is not waiting for fallback consent")]
    NotWaitingForFallbackConsent,
    #[error("password error: {0}")]
    Password(#[from] PasswordError),
    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("storage key ref does not contain a password verifier")]
    MissingPasswordVerifier,
    #[error("fingerprint unlock requires password app lock")]
    BiometricRequiresPasswordLock,
    #[error("fingerprint unlock is not enabled")]
    BiometricUnlockNotEnabled,
    #[error("import/export error: {0}")]
    ImportExport(#[from] authenticator_import::ImportError),
    #[error("maximum unlock attempts reached; local app data was reset")]
    TooManyFailedUnlockAttempts,
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
    #[error("backup directory must stay inside the user's home directory")]
    BackupDirectoryOutsideHome,
    #[error("backup path must not be a symlink")]
    BackupPathSymlink,
    #[error("automatic backup is not configured")]
    BackupNotConfigured,
    #[error("backup state is corrupted: {0}")]
    CorruptBackupState(String),
    #[error("Proton session authentication error: {0}")]
    ProtonAuthentication(#[from] SessionAuthenticationError),
    #[error("Authenticator sync API error: {0}")]
    SyncApi(#[from] AuthenticatorApiError),
    #[error("Authenticator sync crypto error: {0}")]
    SyncCrypto(#[from] AuthenticatorCryptoSyncError),
    #[error("Authenticator remote key sync error: {0}")]
    RemoteKeySync(#[from] RemoteKeySyncError),
    #[error("Authenticator sync operation error: {0}")]
    SyncOperation(#[from] SyncError),
    #[error("remote Authenticator encryption key is missing: {0}")]
    MissingRemoteEncryptionKey(String),
    #[error("sync invariant failed: {0}")]
    SyncInvariant(String),
    #[error(
        "{operation} failed: {primary_error}; cleanup of the newly created secret also failed: {cleanup_error}"
    )]
    SecretCompensationFailed {
        operation: &'static str,
        primary_error: String,
        cleanup_error: String,
    },
    #[error("{operation} completed, but obsolete secret cleanup failed: {cleanup_error}")]
    SecretCleanupFailed {
        operation: &'static str,
        cleanup_error: String,
    },
    #[error("local data was wiped, but initializing a new storage key failed: {0}")]
    PostWipeKeyInitFailed(String),
}

impl AppError {
    pub fn requires_proton_reauthentication(&self) -> bool {
        match self {
            Self::ProtonAuthentication(error) => error.requires_reauthentication(),
            Self::SyncApi(error) => error.requires_proton_reauthentication(),
            Self::SyncCrypto(error) => error.requires_proton_reauthentication(),
            Self::RemoteKeySync(error) => error.requires_proton_reauthentication(),
            _ => false,
        }
    }

    pub fn requires_proton_key_unlock(&self) -> bool {
        matches!(self, Self::RemoteKeySync(error) if error.requires_proton_key_unlock())
    }

    pub fn local_data_was_wiped(&self) -> bool {
        matches!(
            self,
            Self::TooManyFailedUnlockAttempts
                | Self::PostWipeKeyInitFailed(_)
                | Self::SecretCleanupFailed {
                    operation: "local data was reset",
                    ..
                }
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackupWriteSummary {
    pub path: PathBuf,
    pub pruned: Vec<PathBuf>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SyncSummary {
    pub remote_keys_created: bool,
    pub skipped_remote_keys: usize,
    pub fetched_remote_entries: usize,
    pub skipped_remote_entries: usize,
    pub duplicate_remote_entries: usize,
    pub local_upserts: usize,
    pub local_deletes: usize,
    pub remote_creates: usize,
    pub remote_updates: usize,
    pub remote_deletes: usize,
    pub remote_reorders: usize,
    pub pending_order_retained: bool,
}

#[derive(Debug)]
struct PlannedRemoteUpdate {
    item: AuthenticatorItem,
    remote_id: String,
    revision: u32,
    key_id: String,
}

#[derive(Debug, Default)]
struct SyncPlan {
    local_upserts: Vec<AuthenticatorItem>,
    local_delete_ids: Vec<String>,
    remote_create_items: Vec<AuthenticatorItem>,
    remote_updates: Vec<PlannedRemoteUpdate>,
    remote_delete_ids: Vec<String>,
    remote_order_by_id: HashMap<String, usize>,
}

#[derive(Debug, Default)]
struct SyncExecutionResult {
    local_upserts: Vec<AuthenticatorItem>,
    local_delete_ids: Vec<String>,
    remote_order_by_id: HashMap<String, usize>,
    remote_creates: usize,
    remote_updates: usize,
    remote_deletes: usize,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PendingOrderReplay {
    pub remote_reorders: usize,
    pub retained_for_unsynced_items: bool,
}

pub struct LocalAuthenticatorService<S>
where
    S: SecretStore,
{
    repository: LibsqlItemRepository,
    secret_store: S,
    vault_id: String,
    storage_key: Option<StorageKey>,
    startup_status: StartupStatus,
    password_verifier: PasswordVerifier,
    failed_unlock_attempts: u8,
    max_failed_unlock_attempts: u8,
    local_mutation_lock: Arc<Mutex<()>>,
}

impl<S> Clone for LocalAuthenticatorService<S>
where
    S: SecretStore + Clone,
{
    fn clone(&self) -> Self {
        Self {
            repository: self.repository.clone(),
            secret_store: self.secret_store.clone(),
            vault_id: self.vault_id.clone(),
            storage_key: self.storage_key.clone(),
            startup_status: self.startup_status.clone(),
            password_verifier: self.password_verifier.clone(),
            failed_unlock_attempts: self.failed_unlock_attempts,
            max_failed_unlock_attempts: self.max_failed_unlock_attempts,
            local_mutation_lock: self.local_mutation_lock.clone(),
        }
    }
}

impl<S> LocalAuthenticatorService<S>
where
    S: SecretStore,
{
    pub async fn open(
        repository: LibsqlItemRepository,
        secret_store: S,
        allow_fallback_creation: bool,
    ) -> Result<Self, AppError> {
        Self::open_with_password_kdf(
            repository,
            secret_store,
            allow_fallback_creation,
            PasswordKdf::default(),
        )
        .await
    }

    pub async fn open_with_password_kdf(
        repository: LibsqlItemRepository,
        secret_store: S,
        allow_fallback_creation: bool,
        password_kdf: PasswordKdf,
    ) -> Result<Self, AppError> {
        let vault_id = match repository.get_setting(VAULT_ID_KEY).await? {
            Some(existing) if !existing.is_empty() => existing,
            _ => {
                let existing_key_ref = match repository.get_storage_key_ref().await {
                    Ok(key_ref) => Some(key_ref),
                    Err(StorageError::StorageKeyRefNotFound) => None,
                    Err(error) => return Err(error.into()),
                };
                let generated = Uuid::new_v4().to_string();
                if let Some(key_ref) = existing_key_ref
                    && let Err(error) =
                        authenticator_sync::ProtonSessionStore::migrate_legacy_account_binding(
                            &secret_store,
                            &generated,
                        )
                    && key_ref.source != StorageKeySource::Fallback
                {
                    return Err(AppError::SecretStore(SecretStoreError::Keyring(format!(
                        "failed to preserve legacy Proton account binding during vault upgrade: {error}"
                    ))));
                }
                repository.put_setting(VAULT_ID_KEY, &generated).await?;
                generated
            }
        };
        let mut service = Self {
            repository,
            secret_store,
            vault_id,
            storage_key: None,
            startup_status: StartupStatus::Ready,
            password_verifier: PasswordVerifier::new(password_kdf),
            failed_unlock_attempts: 0,
            max_failed_unlock_attempts: MAX_FAILED_UNLOCK_ATTEMPTS,
            local_mutation_lock: Arc::new(Mutex::new(())),
        };
        service.resolve_storage_key(allow_fallback_creation).await?;
        service.failed_unlock_attempts = service.load_failed_unlock_attempts().await?;
        Ok(service)
    }

    pub fn vault_id(&self) -> &str {
        &self.vault_id
    }

    pub fn startup_status(&self) -> &StartupStatus {
        &self.startup_status
    }

    pub fn is_ready(&self) -> bool {
        matches!(self.startup_status, StartupStatus::Ready) && self.storage_key.is_some()
    }

    pub fn failed_unlock_attempts(&self) -> u8 {
        self.failed_unlock_attempts
    }

    pub fn max_failed_unlock_attempts(&self) -> u8 {
        self.max_failed_unlock_attempts
    }

    async fn load_failed_unlock_attempts(&self) -> Result<u8, AppError> {
        let Some(value) = self
            .repository
            .get_setting(FAILED_UNLOCK_ATTEMPTS_KEY)
            .await?
        else {
            return Ok(0);
        };

        Ok(value
            .parse::<u8>()
            .ok()
            .unwrap_or_default()
            .min(self.max_failed_unlock_attempts))
    }

    async fn set_failed_unlock_attempts(&mut self, attempts: u8) -> Result<(), AppError> {
        self.failed_unlock_attempts = attempts.min(self.max_failed_unlock_attempts);
        if self.failed_unlock_attempts == 0 {
            self.repository
                .delete_setting(FAILED_UNLOCK_ATTEMPTS_KEY)
                .await?;
        } else {
            self.repository
                .put_setting(
                    FAILED_UNLOCK_ATTEMPTS_KEY,
                    &self.failed_unlock_attempts.to_string(),
                )
                .await?;
        }
        Ok(())
    }

    pub fn repository(&self) -> &LibsqlItemRepository {
        &self.repository
    }

    pub async fn storage_key_source(&self) -> Result<StorageKeySource, AppError> {
        Ok(self.repository.get_storage_key_ref().await?.source)
    }

    pub async fn put_setting(&self, key: &str, value: &str) -> Result<(), AppError> {
        self.repository.put_setting(key, value).await?;
        Ok(())
    }

    pub async fn get_setting(&self, key: &str) -> Result<Option<String>, AppError> {
        Ok(self.repository.get_setting(key).await?)
    }

    pub async fn delete_setting(&self, key: &str) -> Result<(), AppError> {
        self.repository.delete_setting(key).await?;
        Ok(())
    }

    pub async fn accept_fallback_storage(&mut self) -> Result<(), AppError> {
        if !matches!(
            self.startup_status,
            StartupStatus::NeedsFallbackConsent { .. }
        ) {
            return Err(AppError::NotWaitingForFallbackConsent);
        }
        let key = StorageKey::generate();
        let key_ref = StorageKeyRef::new_fallback(&key);
        self.repository.put_storage_key_ref(&key_ref).await?;
        self.storage_key = Some(key);
        self.startup_status = StartupStatus::Ready;
        Ok(())
    }

    pub async fn enable_password_lock(&mut self, password: &str) -> Result<(), AppError> {
        let previous_key_ref = self.repository.get_storage_key_ref().await?;
        let old_key = self.storage_key()?.clone();
        let (new_key, verifier) = self.password_verifier.create(password)?;
        let key_ref = StorageKeyRef::new_password(verifier.salt, verifier.encrypted_payload);
        self.disable_biometric_unlock().await?;
        self.set_failed_unlock_attempts(0).await?;
        let reencoded_backup_password = self
            .reencoded_backup_password_for_rotation(&old_key, &new_key)
            .await?;
        self.repository
            .rotate_storage_key(
                &old_key,
                &new_key,
                &key_ref,
                reencoded_backup_password
                    .as_deref()
                    .map(|value| (BACKUP_PASSWORD_KEY, value)),
            )
            .await?;
        self.storage_key = Some(new_key);
        self.startup_status = StartupStatus::Ready;
        self.delete_keyring_secret_if_needed(&previous_key_ref)
            .map_err(|error| AppError::SecretCleanupFailed {
                operation: "password lock was enabled",
                cleanup_error: error.to_string(),
            })?;
        Ok(())
    }

    pub async fn disable_password_lock(&mut self) -> Result<(), AppError> {
        if self.storage_key_source().await? != StorageKeySource::Password {
            return Ok(());
        }
        self.disable_biometric_unlock().await?;
        self.rotate_current_storage_key_to_keyring().await?;
        self.startup_status = StartupStatus::Ready;
        self.set_failed_unlock_attempts(0).await?;
        Ok(())
    }

    pub async fn biometric_unlock_enabled(&self) -> Result<bool, AppError> {
        Ok(self
            .repository
            .get_setting(BIOMETRIC_UNLOCK_KEY_ID_KEY)
            .await?
            .is_some())
    }

    pub async fn enable_biometric_unlock(&mut self) -> Result<(), AppError> {
        if self.storage_key_source().await? != StorageKeySource::Password {
            return Err(AppError::BiometricRequiresPasswordLock);
        }
        let key = self.storage_key()?.clone();
        self.disable_biometric_unlock().await?;

        let key_id = format!("{BIOMETRIC_UNLOCK_SECRET_PREFIX}{}", Uuid::new_v4());
        self.secret_store.set_secret(&key_id, key.as_bytes())?;
        if let Err(error) = self
            .repository
            .put_setting(BIOMETRIC_UNLOCK_KEY_ID_KEY, &key_id)
            .await
        {
            return Err(self.storage_error_after_secret_cleanup(
                "enabling biometric unlock",
                &key_id,
                error,
            ));
        }
        Ok(())
    }

    pub async fn disable_biometric_unlock(&mut self) -> Result<(), AppError> {
        let Some(key_id) = self
            .repository
            .get_setting(BIOMETRIC_UNLOCK_KEY_ID_KEY)
            .await?
        else {
            return Ok(());
        };
        self.delete_secret_ignoring_not_found(&key_id)?;
        self.repository
            .delete_setting(BIOMETRIC_UNLOCK_KEY_ID_KEY)
            .await?;
        Ok(())
    }

    pub async fn unlock_with_biometric_secret(&mut self) -> Result<(), AppError> {
        let Some(key_id) = self
            .repository
            .get_setting(BIOMETRIC_UNLOCK_KEY_ID_KEY)
            .await?
        else {
            return Err(AppError::BiometricUnlockNotEnabled);
        };
        let secret = self.secret_store.get_secret(&key_id)?;
        self.storage_key = Some(StorageKey::from_slice(&secret)?);
        self.startup_status = StartupStatus::Ready;
        self.set_failed_unlock_attempts(0).await?;
        Ok(())
    }

    pub async fn secure_fallback_storage(&mut self) -> Result<(), AppError> {
        if self.storage_key_source().await? != StorageKeySource::Fallback {
            return Ok(());
        }
        self.rotate_current_storage_key_to_keyring().await?;
        self.startup_status = StartupStatus::Ready;
        Ok(())
    }

    pub async fn unlock_with_password(&mut self, password: &str) -> Result<(), AppError> {
        let key_ref = self.repository.get_storage_key_ref().await?;
        if key_ref.source != StorageKeySource::Password {
            return Err(AppError::NotUnlocked);
        }
        let verifier = OfflineVerifier {
            salt: key_ref.salt,
            encrypted_payload: key_ref
                .offline_verifier
                .ok_or(AppError::MissingPasswordVerifier)?,
        };
        match self.password_verifier.verify(password, &verifier) {
            Ok(key) => {
                self.storage_key = Some(key);
                self.startup_status = StartupStatus::Ready;
                self.set_failed_unlock_attempts(0).await?;
                Ok(())
            }
            Err(err) => {
                self.set_failed_unlock_attempts(self.failed_unlock_attempts.saturating_add(1))
                    .await?;
                if self.failed_unlock_attempts >= self.max_failed_unlock_attempts {
                    match self.reset_local_data().await {
                        Ok(()) => Err(AppError::TooManyFailedUnlockAttempts),
                        Err(error) if error.local_data_was_wiped() => {
                            // Local SQLite wipe already committed. Report the terminal wipe so
                            // callers clear cached UI and Proton session state.
                            Err(AppError::TooManyFailedUnlockAttempts)
                        }
                        Err(error) => Err(error),
                    }
                } else {
                    Err(AppError::Password(err))
                }
            }
        }
    }

    pub async fn proton_signout_pending_vault_id(&self) -> Result<Option<String>, AppError> {
        let Some(value) = self
            .repository
            .get_setting(PROTON_SIGNOUT_PENDING_KEY)
            .await?
        else {
            return Ok(None);
        };
        if value.is_empty() {
            Ok(None)
        } else if value == "1" {
            Ok(Some(self.vault_id.clone()))
        } else {
            Ok(Some(value))
        }
    }

    pub async fn proton_signout_pending(&self) -> Result<bool, AppError> {
        Ok(self.proton_signout_pending_vault_id().await?.is_some())
    }

    pub async fn clear_proton_signout_pending(&self) -> Result<(), AppError> {
        self.repository
            .delete_setting(PROTON_SIGNOUT_PENDING_KEY)
            .await?;
        Ok(())
    }

    pub async fn reset_local_data(&mut self) -> Result<(), AppError> {
        let previous_key_ref = match self.repository.get_storage_key_ref().await {
            Ok(key_ref) => Some(key_ref),
            Err(StorageError::StorageKeyRefNotFound) => None,
            Err(error) => return Err(error.into()),
        };
        let previous_biometric_key_id = self
            .repository
            .get_setting(BIOMETRIC_UNLOCK_KEY_ID_KEY)
            .await?;
        let already_pending_vault_id = self.proton_signout_pending_vault_id().await?;
        let require_proton_signout = already_pending_vault_id.is_some()
            || matches!(self.startup_status, StartupStatus::Locked)
            || previous_key_ref
                .as_ref()
                .is_some_and(|key_ref| key_ref.source == StorageKeySource::Password);
        let next_vault_id = if require_proton_signout {
            Uuid::new_v4().to_string()
        } else {
            self.vault_id.clone()
        };
        let pending_vault_id = if require_proton_signout {
            Some(already_pending_vault_id.unwrap_or_else(|| self.vault_id.clone()))
        } else {
            None
        };
        let mut initial_settings: Vec<(&str, &str)> = vec![(VAULT_ID_KEY, next_vault_id.as_str())];
        if let Some(pending) = pending_vault_id.as_deref() {
            initial_settings.push((PROTON_SIGNOUT_PENDING_KEY, pending));
        }

        self.repository.reset_local_data(&initial_settings).await?;
        self.vault_id = next_vault_id;
        self.storage_key = None;
        self.failed_unlock_attempts = 0;
        if let Err(error) = self.create_first_run_key(false).await {
            self.startup_status = StartupStatus::NeedsFallbackConsent {
                reason: error.to_string(),
            };
            return Err(AppError::PostWipeKeyInitFailed(error.to_string()));
        }

        let mut cleanup_errors = Vec::new();
        if let Some(key_ref) = previous_key_ref
            && let Err(error) = self.delete_keyring_secret_if_needed(&key_ref)
        {
            cleanup_errors.push(error.to_string());
        }
        if let Some(key_id) = previous_biometric_key_id
            && let Err(error) = self.delete_secret_ignoring_not_found(&key_id)
        {
            cleanup_errors.push(error.to_string());
        }
        if !cleanup_errors.is_empty() {
            return Err(AppError::SecretCleanupFailed {
                operation: "local data was reset",
                cleanup_error: cleanup_errors.join("; "),
            });
        }
        Ok(())
    }

    pub async fn add_item(&self, item: ItemDraft) -> Result<AuthenticatorItem, AppError> {
        let _guard = self.local_mutation_lock.lock().await;
        let key = self.storage_key()?;
        let order = self
            .repository
            .max_order()
            .await?
            .map_or(0.0, |max| max + 1.0);
        let mut item = item.into_item(order)?;
        if let Some(sync) = item.sync_metadata.as_mut() {
            sync.local_modify_time = Some(now_unix_seconds());
        }
        self.repository.upsert_item(&item, key).await?;
        Ok(item)
    }

    pub async fn update_item(
        &self,
        id: &str,
        update: ItemDraft,
    ) -> Result<AuthenticatorItem, AppError> {
        let _guard = self.local_mutation_lock.lock().await;
        let key = self.storage_key()?;
        let mut item = self.repository.get_item(id, key).await?;
        update.apply_to(&mut item)?;
        if let Some(sync) = item.sync_metadata.as_mut() {
            sync.local_modify_time = Some(now_unix_seconds());
        }
        self.repository.upsert_item(&item, key).await?;
        Ok(item)
    }

    pub async fn delete_item(&self, id: &str) -> Result<(), AppError> {
        let _guard = self.local_mutation_lock.lock().await;
        let key = self.storage_key()?;
        let mut item = self.repository.get_item(id, key).await?;
        if has_remote_sync_metadata(&item) {
            if let Some(sync) = item.sync_metadata.as_mut() {
                sync.state = LocalEntryState::PendingToDelete;
                sync.local_modify_time = Some(now_unix_seconds());
            }
            self.repository.upsert_item(&item, key).await?;
        } else {
            self.repository.delete_item(id).await?;
        }
        Ok(())
    }

    pub async fn reorder_items(&self, ordered_ids: &[String]) -> Result<(), AppError> {
        let _guard = self.local_mutation_lock.lock().await;
        self.storage_key()?;
        self.repository.reorder_items(ordered_ids).await?;
        self.repository.put_pending_order(ordered_ids).await?;
        Ok(())
    }

    pub async fn replay_pending_order_with_proton(
        &self,
        session: &mut ProtonAPISession,
    ) -> Result<PendingOrderReplay, AppError> {
        let key = self.storage_key()?.clone();
        if !self.repository.has_pending_order().await? {
            return Ok(PendingOrderReplay::default());
        }

        session.ensure_authenticated().await?;
        self.restore_pending_order_snapshot(&key).await?;

        let items = visible_items(self.repository.list_items(&key).await?);
        let replay = pending_remote_order_replay(&items);
        let api_client = AuthenticatorApiClient::default();
        for request in &replay.requests {
            api_client
                .reorder_entry(session, &request.entry_id, request.after_id.clone())
                .await?;
        }

        if !replay.retained_for_unsynced_items {
            self.repository.clear_pending_order().await?;
        }

        Ok(PendingOrderReplay {
            remote_reorders: replay.requests.len(),
            retained_for_unsynced_items: replay.retained_for_unsynced_items,
        })
    }

    pub async fn disconnect_proton_sync_state(&self) -> Result<(), AppError> {
        let _guard = self.local_mutation_lock.lock().await;
        let key = self.storage_key()?.clone();
        let items = self.repository.list_items(&key).await?;
        for mut item in items {
            if is_pending_delete(&item) {
                self.repository.delete_item(&item.id).await?;
            } else {
                item.sync_metadata = None;
                self.repository.upsert_item(&item, &key).await?;
            }
        }
        self.repository.clear_remote_keys().await?;
        self.repository.clear_pending_order().await?;
        Ok(())
    }

    pub async fn list_items(&self) -> Result<Vec<AuthenticatorItem>, AppError> {
        let key = self.storage_key()?;
        Ok(visible_items(self.repository.list_items(key).await?))
    }

    pub async fn search_items(&self, query: &str) -> Result<Vec<AuthenticatorItem>, AppError> {
        let key = self.storage_key()?;
        Ok(visible_items(
            self.repository.search_items(query, key).await?,
        ))
    }

    pub async fn import_from_bytes(
        &self,
        provider: ImportProvider,
        bytes: &[u8],
        password: Option<&str>,
    ) -> Result<ImportSummary, AppError> {
        let _guard = self.local_mutation_lock.lock().await;
        let key = self.storage_key()?;
        let mut summary = import_items(provider, bytes, password)?;
        let mut order = self
            .repository
            .max_order()
            .await?
            .map_or(0.0, |max| max + 1.0);
        for item in &mut summary.imported {
            item.order = order;
            order += 1.0;
        }
        let inserted_flags = self
            .repository
            .insert_items_ignoring_conflicts(&summary.imported, key)
            .await?;
        let mut newly_imported = Vec::with_capacity(summary.imported.len());
        for (item, inserted) in summary.imported.into_iter().zip(inserted_flags) {
            if inserted {
                newly_imported.push(item);
            } else {
                let context = if item.issuer.is_empty() {
                    item.name
                } else {
                    format!("{} ({})", item.issuer, item.name)
                };
                summary.skipped.push(ImportFailure {
                    context,
                    message: "entry with the same id already exists".to_string(),
                });
            }
        }
        summary.imported = newly_imported;
        Ok(summary)
    }

    pub async fn export_to_proton_json(&self, password: Option<&str>) -> Result<String, AppError> {
        let items = self.list_items().await?;
        match password {
            Some(password) => Ok(export_items_with_password(&items, password)?),
            None => Ok(export_items(&items)?),
        }
    }

    pub async fn encrypted_backup_json(&self, password: &str) -> Result<String, AppError> {
        self.export_to_proton_json(Some(password)).await
    }

    pub async fn configure_automatic_backup(
        &self,
        directory: &Path,
        password: &str,
        home_dir: &Path,
    ) -> Result<(), AppError> {
        let key = self.storage_key()?;
        let directory = validate_backup_directory(directory, home_dir)?;
        let encrypted_password = encrypt(password.as_bytes(), key, CipherTag::BackupPassword)?;
        self.repository
            .put_backup_state(BACKUP_DIRECTORY_KEY, &directory.display().to_string())
            .await?;
        self.repository
            .delete_backup_state(LEGACY_BACKUP_DIRECTORY_KEY)
            .await?;
        self.repository
            .put_backup_state(BACKUP_PASSWORD_KEY, &BASE64.encode(encrypted_password))
            .await?;
        Ok(())
    }

    pub async fn disable_automatic_backup(&self) -> Result<(), AppError> {
        self.repository
            .delete_backup_state(BACKUP_DIRECTORY_KEY)
            .await?;
        self.repository
            .delete_backup_state(LEGACY_BACKUP_DIRECTORY_KEY)
            .await?;
        self.repository
            .delete_backup_state(BACKUP_PASSWORD_KEY)
            .await?;
        self.repository
            .delete_backup_state(LAST_BACKUP_EPOCH_KEY)
            .await?;
        Ok(())
    }

    pub async fn configured_backup_directory(&self) -> Result<Option<PathBuf>, AppError> {
        let directory = self
            .repository
            .get_backup_state(BACKUP_DIRECTORY_KEY)
            .await?
            .or(self
                .repository
                .get_backup_state(LEGACY_BACKUP_DIRECTORY_KEY)
                .await?);
        Ok(directory.map(PathBuf::from))
    }

    pub async fn last_backup_epoch(&self) -> Result<Option<i64>, AppError> {
        self.repository
            .get_backup_state(LAST_BACKUP_EPOCH_KEY)
            .await?
            .map(|value| {
                value
                    .parse::<i64>()
                    .map_err(|err| AppError::CorruptBackupState(err.to_string()))
            })
            .transpose()
    }

    pub async fn run_configured_backup(&self) -> Result<Option<BackupWriteSummary>, AppError> {
        let Some(directory) = self.configured_backup_directory().await? else {
            return Ok(None);
        };
        let Some(encoded_password) = self
            .repository
            .get_backup_state(BACKUP_PASSWORD_KEY)
            .await?
        else {
            return Err(AppError::BackupNotConfigured);
        };
        let key = self.storage_key()?;
        let encrypted_password = BASE64
            .decode(encoded_password.as_bytes())
            .map_err(|err| AppError::CorruptBackupState(err.to_string()))?;
        let password = decrypt(&encrypted_password, key, CipherTag::BackupPassword)?;
        let password = String::from_utf8(password)
            .map_err(|err| AppError::CorruptBackupState(err.to_string()))?;
        let summary = self
            .write_encrypted_backup_for_date(&directory, &password, Local::now().date_naive())
            .await?;
        self.repository
            .put_backup_state(LAST_BACKUP_EPOCH_KEY, &Utc::now().timestamp().to_string())
            .await?;
        Ok(Some(summary))
    }

    pub async fn sync_with_proton(
        &self,
        session: &mut ProtonAPISession,
    ) -> Result<SyncSummary, AppError> {
        let key = self.storage_key()?.clone();
        session.ensure_authenticated().await?;

        let api_client = AuthenticatorApiClient::default();
        let remote_key_summary =
            load_or_create_remote_encryption_keys(&api_client, session).await?;
        let primary_remote_key = remote_key_summary.keys.first().cloned().ok_or_else(|| {
            AppError::SyncInvariant("remote key loader returned no Authenticator keys".to_string())
        })?;

        let remote_api_entries = api_client.get_all_entries(session).await?;
        let parsed_remote_entries =
            parse_remote_entries(&remote_api_entries, &remote_key_summary.keys)?;
        ensure_no_skipped_remote_entries(remote_api_entries.len(), parsed_remote_entries.skipped)?;
        let has_pending_order = self.repository.has_pending_order().await?;

        let local_items = self.repository.list_items(&key).await?;
        let plan = plan_sync(&parsed_remote_entries, &local_items)?;

        let mut summary = SyncSummary {
            remote_keys_created: remote_key_summary.created_key,
            skipped_remote_keys: remote_key_summary.skipped_remote_keys,
            fetched_remote_entries: remote_api_entries.len(),
            skipped_remote_entries: parsed_remote_entries.skipped,
            duplicate_remote_entries: parsed_remote_entries.duplicates,
            local_upserts: 0,
            local_deletes: 0,
            remote_creates: 0,
            remote_updates: 0,
            remote_deletes: 0,
            remote_reorders: 0,
            pending_order_retained: false,
        };
        let execution = execute_remote_sync_plan(
            &api_client,
            session,
            &remote_key_summary.keys,
            &primary_remote_key,
            plan,
        )
        .await?;
        let (applied_upserts, applied_deletes) = self
            .apply_local_sync_result(&key, &local_items, &execution)
            .await?;
        summary.local_upserts = applied_upserts;
        summary.local_deletes = applied_deletes;
        summary.remote_creates = execution.remote_creates;
        summary.remote_updates = execution.remote_updates;
        summary.remote_deletes = execution.remote_deletes;

        let has_pending_order = has_pending_order || self.repository.has_pending_order().await?;
        if has_pending_order {
            let replay = self.replay_pending_order_with_proton(session).await?;
            summary.remote_reorders = replay.remote_reorders;
            summary.pending_order_retained = replay.retained_for_unsynced_items;
        } else {
            self.apply_sync_order(&key, &execution.remote_order_by_id)
                .await?;
        }

        Ok(summary)
    }

    pub async fn write_encrypted_backup_for_date(
        &self,
        directory: &Path,
        password: &str,
        date: NaiveDate,
    ) -> Result<BackupWriteSummary, AppError> {
        reject_symlink(directory)?;
        let file_name = automatic_backup_file_name(date);
        let path = directory.join(file_name);
        if path.exists() {
            reject_symlink(&path)?;
        }
        let json = self.encrypted_backup_json(password).await?;
        write_private_file_atomically(&path, json.as_bytes())?;

        let paths = fs::read_dir(directory)?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .collect::<Vec<_>>();
        let plan = plan_backup_pruning(paths);
        let mut pruned = Vec::new();
        for candidate in plan.prune {
            if candidate.path.symlink_metadata()?.file_type().is_symlink() {
                continue;
            }
            fs::remove_file(&candidate.path)?;
            pruned.push(candidate.path);
        }
        Ok(BackupWriteSummary { path, pruned })
    }

    pub fn generate_codes_for_items(
        &self,
        items: &[AuthenticatorItem],
        unix_time: u64,
    ) -> Result<Vec<GeneratedCode>, AppError> {
        self.storage_key()?;
        Ok(generate_codes(items, unix_time)?)
    }

    async fn apply_sync_order(
        &self,
        key: &StorageKey,
        remote_order_by_id: &HashMap<String, usize>,
    ) -> Result<(), AppError> {
        let _guard = self.local_mutation_lock.lock().await;
        if self.repository.has_pending_order().await? {
            return Ok(());
        }
        let mut items = visible_items(self.repository.list_items(key).await?);
        items.sort_by(|left, right| {
            let left_remote_order = left
                .sync_metadata
                .as_ref()
                .and_then(|sync| remote_order_by_id.get(&sync.entry_id))
                .copied();
            let right_remote_order = right
                .sync_metadata
                .as_ref()
                .and_then(|sync| remote_order_by_id.get(&sync.entry_id))
                .copied();
            match (left_remote_order, right_remote_order) {
                (Some(left), Some(right)) => left.cmp(&right),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => left
                    .order
                    .partial_cmp(&right.order)
                    .unwrap_or(std::cmp::Ordering::Equal),
            }
        });
        if items.len() > 1 {
            let ids = items.into_iter().map(|item| item.id).collect::<Vec<_>>();
            self.repository.reorder_items(&ids).await?;
        }
        Ok(())
    }

    async fn apply_local_sync_result(
        &self,
        key: &StorageKey,
        snapshot_items: &[AuthenticatorItem],
        execution: &SyncExecutionResult,
    ) -> Result<(usize, usize), AppError> {
        let _guard = self.local_mutation_lock.lock().await;
        let current_items = self.repository.list_items(key).await?;
        let snapshot_by_id = snapshot_items
            .iter()
            .map(|item| (item.id.as_str(), item))
            .collect::<HashMap<_, _>>();
        let current_by_id = current_items
            .iter()
            .map(|item| (item.id.as_str(), item))
            .collect::<HashMap<_, _>>();

        let mut applied_upserts = 0;
        for item in &execution.local_upserts {
            let snapshot_item = snapshot_by_id.get(item.id.as_str()).copied();
            let current_item = current_by_id.get(item.id.as_str()).copied();
            if snapshot_item != current_item {
                // If an unsynced local item was physically deleted while its remote create was in
                // flight, record a PendingToDelete tombstone with the new remote metadata so the
                // next sync deletes the remote entry instead of re-importing it.
                if snapshot_item.is_some()
                    && current_item.is_none()
                    && has_remote_sync_metadata(item)
                {
                    let mut tombstone = item.clone();
                    if let Some(sync) = tombstone.sync_metadata.as_mut() {
                        sync.state = LocalEntryState::PendingToDelete;
                        sync.local_modify_time = Some(now_unix_seconds());
                    }
                    self.repository.upsert_item(&tombstone, key).await?;
                }
                continue;
            }
            self.repository.upsert_item(item, key).await?;
            applied_upserts += 1;
        }

        let mut applied_deletes = 0;
        for item_id in &execution.local_delete_ids {
            let Some(current) = current_by_id.get(item_id.as_str()) else {
                continue;
            };
            if snapshot_by_id.get(item_id.as_str()) != Some(current) {
                continue;
            }
            self.repository.delete_item(item_id).await?;
            applied_deletes += 1;
        }

        Ok((applied_upserts, applied_deletes))
    }

    async fn restore_pending_order_snapshot(&self, key: &StorageKey) -> Result<(), AppError> {
        let Some(pending_ids) = self.repository.get_pending_order().await? else {
            return Ok(());
        };
        let items = visible_items(self.repository.list_items(key).await?);
        let ordered_ids = pending_ordered_visible_ids(&pending_ids, &items);
        if ordered_ids.len() > 1 {
            self.repository.reorder_items(&ordered_ids).await?;
        }
        Ok(())
    }

    async fn resolve_storage_key(&mut self, allow_fallback_creation: bool) -> Result<(), AppError> {
        match self.repository.get_storage_key_ref().await {
            Ok(key_ref) => self.resolve_existing_key_ref(key_ref).await,
            Err(StorageError::StorageKeyRefNotFound) => {
                self.create_first_run_key(allow_fallback_creation).await
            }
            Err(err) => Err(AppError::Storage(err)),
        }
    }

    async fn resolve_existing_key_ref(&mut self, key_ref: StorageKeyRef) -> Result<(), AppError> {
        match key_ref.source {
            StorageKeySource::Keyring => {
                let key_id = key_ref
                    .adapter_key_id
                    .ok_or(AppError::MissingAdapterKeyId)?;
                let secret = self.secret_store.get_secret(&key_id)?;
                self.storage_key = Some(StorageKey::from_slice(&secret)?);
                self.startup_status = StartupStatus::Ready;
                Ok(())
            }
            StorageKeySource::Fallback => {
                let unsafe_key = key_ref.unsafe_key.ok_or(AppError::MissingUnsafeKey)?;
                self.storage_key = Some(StorageKey::from_slice(&unsafe_key)?);
                self.startup_status = StartupStatus::Ready;
                Ok(())
            }
            StorageKeySource::Password => {
                self.startup_status = StartupStatus::Locked;
                Ok(())
            }
        }
    }

    async fn create_first_run_key(
        &mut self,
        allow_fallback_creation: bool,
    ) -> Result<(), AppError> {
        let key = StorageKey::generate();
        let key_id = format!("adapter::keyring::{}", Uuid::new_v4());
        match self.secret_store.set_secret(&key_id, key.as_bytes()) {
            Ok(()) => {
                if let Err(error) = self
                    .repository
                    .put_storage_key_ref(&StorageKeyRef::new_keyring(key_id.clone()))
                    .await
                {
                    return Err(self.storage_error_after_secret_cleanup(
                        "creating the first-run storage key",
                        &key_id,
                        error,
                    ));
                }
                self.storage_key = Some(key);
                self.startup_status = StartupStatus::Ready;
                Ok(())
            }
            Err(_err) if allow_fallback_creation => {
                self.repository
                    .put_storage_key_ref(&StorageKeyRef::new_fallback(&key))
                    .await?;
                self.storage_key = Some(key);
                self.startup_status = StartupStatus::Ready;
                Ok(())
            }
            Err(err) => {
                self.storage_key = None;
                self.startup_status = StartupStatus::NeedsFallbackConsent {
                    reason: err.to_string(),
                };
                Ok(())
            }
        }
    }

    fn storage_key(&self) -> Result<&StorageKey, AppError> {
        self.storage_key.as_ref().ok_or(AppError::NotUnlocked)
    }

    async fn reencoded_backup_password_for_rotation(
        &self,
        old_key: &StorageKey,
        new_key: &StorageKey,
    ) -> Result<Option<String>, AppError> {
        let Some(encoded_password) = self
            .repository
            .get_backup_state(BACKUP_PASSWORD_KEY)
            .await?
        else {
            return Ok(None);
        };
        let encrypted_password = BASE64
            .decode(encoded_password.as_bytes())
            .map_err(|err| AppError::CorruptBackupState(err.to_string()))?;
        let password = Zeroizing::new(decrypt(
            &encrypted_password,
            old_key,
            CipherTag::BackupPassword,
        )?);
        let reencrypted = encrypt(&password, new_key, CipherTag::BackupPassword)?;
        Ok(Some(BASE64.encode(reencrypted)))
    }

    async fn rotate_current_storage_key_to_keyring(&mut self) -> Result<(), AppError> {
        let old_key = self.storage_key()?.clone();
        let new_key = StorageKey::generate();
        let reencoded_backup_password = self
            .reencoded_backup_password_for_rotation(&old_key, &new_key)
            .await?;
        let key_id = format!("adapter::keyring::{}", Uuid::new_v4());
        self.secret_store.set_secret(&key_id, new_key.as_bytes())?;
        let key_ref = StorageKeyRef::new_keyring(key_id.clone());
        if let Err(err) = self
            .repository
            .rotate_storage_key(
                &old_key,
                &new_key,
                &key_ref,
                reencoded_backup_password
                    .as_deref()
                    .map(|value| (BACKUP_PASSWORD_KEY, value)),
            )
            .await
        {
            return Err(self.storage_error_after_secret_cleanup(
                "rotating the storage key to keyring storage",
                &key_id,
                err,
            ));
        }
        self.storage_key = Some(new_key);
        Ok(())
    }

    fn delete_keyring_secret_if_needed(&self, key_ref: &StorageKeyRef) -> Result<(), AppError> {
        if key_ref.source != StorageKeySource::Keyring {
            return Ok(());
        }
        let key_id = key_ref
            .adapter_key_id
            .as_ref()
            .ok_or(AppError::MissingAdapterKeyId)?;
        self.delete_secret_ignoring_not_found(key_id)
    }

    fn delete_secret_ignoring_not_found(&self, key_id: &str) -> Result<(), AppError> {
        match self.secret_store.delete_secret(key_id) {
            Ok(()) | Err(SecretStoreError::NotFound) => Ok(()),
            Err(err) => Err(AppError::SecretStore(err)),
        }
    }

    fn storage_error_after_secret_cleanup(
        &self,
        operation: &'static str,
        key_id: &str,
        storage_error: StorageError,
    ) -> AppError {
        match self.delete_secret_ignoring_not_found(key_id) {
            Ok(()) => AppError::Storage(storage_error),
            Err(cleanup_error) => AppError::SecretCompensationFailed {
                operation,
                primary_error: storage_error.to_string(),
                cleanup_error: cleanup_error.to_string(),
            },
        }
    }
}

fn plan_sync(
    parsed_remote_entries: &ParsedRemoteEntries,
    local_items: &[AuthenticatorItem],
) -> Result<SyncPlan, AppError> {
    let remote_by_id = parsed_remote_entries
        .entries
        .iter()
        .map(|entry| (entry.remote_id.clone(), entry.clone()))
        .collect::<HashMap<_, _>>();
    let local_by_id = local_items
        .iter()
        .map(|item| (item.id.clone(), item.clone()))
        .collect::<HashMap<_, _>>();
    let mut plan = SyncPlan {
        remote_order_by_id: parsed_remote_entries
            .entries
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.remote_id.clone(), index))
            .collect(),
        ..SyncPlan::default()
    };
    let operations = calculate_sync_operations(
        parsed_remote_entries.entries.clone(),
        local_sync_entries(local_items),
    )?;

    for operation in operations {
        match operation {
            SyncOperation::Upsert { remote_id, .. } => {
                let remote_id = remote_id.ok_or_else(|| {
                    AppError::SyncInvariant(
                        "remote upsert operation is missing its remote entry ID".to_string(),
                    )
                })?;
                let remote_entry = remote_by_id.get(&remote_id).ok_or_else(|| {
                    AppError::SyncInvariant(format!(
                        "remote upsert operation references unknown entry {remote_id}"
                    ))
                })?;
                plan.local_upserts.push(remote_entry.item.clone());
            }
            SyncOperation::DeleteLocal { item_id } => plan.local_delete_ids.push(item_id),
            SyncOperation::DeleteLocalAndRemote {
                remote_id, item_id, ..
            } => {
                plan.local_delete_ids.push(item_id.clone());
                if let Some(remote_id) = remote_id {
                    plan.remote_delete_ids.extend(remote_delete_ids_for_item(
                        &item_id,
                        remote_id,
                        &parsed_remote_entries.duplicate_remote_ids_by_item_id,
                    ));
                }
            }
            SyncOperation::Push {
                remote_id,
                revision,
                item_id,
            } => {
                let item = local_by_id.get(&item_id).cloned().ok_or_else(|| {
                    AppError::SyncInvariant(format!(
                        "push operation references unknown local item {item_id}"
                    ))
                })?;
                if is_pending_delete(&item) {
                    plan.local_delete_ids.push(item_id);
                    continue;
                }
                if let Some(remote_id) = remote_id {
                    let revision = revision.ok_or_else(|| {
                        AppError::SyncInvariant(format!(
                            "remote update operation for {remote_id} has no revision"
                        ))
                    })?;
                    let key_id = sync_key_id_for_update(&item, &remote_id, &remote_by_id)?;
                    plan.remote_updates.push(PlannedRemoteUpdate {
                        item,
                        remote_id,
                        revision,
                        key_id,
                    });
                } else {
                    if revision.is_some() {
                        return Err(AppError::SyncInvariant(format!(
                            "remote create operation for {item_id} unexpectedly has a revision"
                        )));
                    }
                    plan.remote_create_items.push(item);
                }
            }
        }
    }

    plan.local_delete_ids.sort();
    plan.local_delete_ids.dedup();
    plan.remote_delete_ids.sort();
    plan.remote_delete_ids.dedup();
    plan.remote_create_items.sort_by(|left, right| {
        left.order
            .partial_cmp(&right.order)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(plan)
}

async fn execute_remote_sync_plan(
    api_client: &AuthenticatorApiClient,
    session: &mut ProtonAPISession,
    remote_keys: &[RemoteEncryptionKey],
    primary_remote_key: &RemoteEncryptionKey,
    plan: SyncPlan,
) -> Result<SyncExecutionResult, AppError> {
    let SyncPlan {
        mut local_upserts,
        local_delete_ids,
        remote_create_items,
        remote_updates,
        remote_delete_ids,
        remote_order_by_id,
    } = plan;

    let remote_deletes = remote_delete_ids.len();
    if remote_deletes > 0 {
        api_client
            .delete_entries(session, remote_delete_ids)
            .await?;
    }

    let remote_creates = remote_create_items.len();
    if remote_creates > 0 {
        let encrypted = encrypt_items_for_remote_key(&remote_create_items, primary_remote_key)?;
        let created = api_client
            .create_entries(session, encrypted, primary_remote_key.id.clone())
            .await?;
        if created.len() != remote_creates {
            return Err(AppError::SyncInvariant(format!(
                "created {remote_creates} remote entries but received {} metadata entries",
                created.len()
            )));
        }
        let parsed_created = parse_remote_entries(&created, remote_keys)?;
        if parsed_created.entries.len() != created.len() {
            return Err(AppError::SyncInvariant(
                "failed to parse newly created remote entries".to_string(),
            ));
        }
        for (remote_entry, local_item) in parsed_created
            .entries
            .into_iter()
            .zip(remote_create_items.iter())
        {
            let mut item = remote_entry.item;
            item.order = local_item.order;
            local_upserts.push(item);
        }
    }

    let remote_update_count = remote_updates.len();
    if remote_update_count > 0 {
        let remote_key_by_id = remote_keys
            .iter()
            .map(|key| (key.id.as_str(), key))
            .collect::<HashMap<_, _>>();
        let mut update_requests = Vec::with_capacity(remote_update_count);
        let mut update_source_items = Vec::with_capacity(remote_update_count);
        for update in remote_updates {
            let remote_key = remote_key_by_id
                .get(update.key_id.as_str())
                .ok_or_else(|| AppError::MissingRemoteEncryptionKey(update.key_id.clone()))?;
            let mut encrypted =
                encrypt_items_for_remote_key(std::slice::from_ref(&update.item), remote_key)?;
            let encrypted = encrypted.pop().ok_or_else(|| {
                AppError::SyncInvariant("entry encryption returned no payload".to_string())
            })?;
            update_requests.push(RemoteEntryUpdate::new(
                update.remote_id,
                update.key_id,
                encrypted,
                update.revision,
            ));
            update_source_items.push(update.item);
        }
        let updated = api_client.update_entries(session, update_requests).await?;
        if updated.len() != remote_update_count {
            return Err(AppError::SyncInvariant(format!(
                "updated {remote_update_count} remote entries but received {} metadata entries",
                updated.len()
            )));
        }
        let parsed_updated = parse_remote_entries(&updated, remote_keys)?;
        if parsed_updated.entries.len() != updated.len() {
            return Err(AppError::SyncInvariant(
                "failed to parse updated remote entries".to_string(),
            ));
        }
        for (remote_entry, local_item) in parsed_updated
            .entries
            .into_iter()
            .zip(update_source_items.iter())
        {
            let mut item = remote_entry.item;
            item.order = local_item.order;
            local_upserts.push(item);
        }
    }

    Ok(SyncExecutionResult {
        local_upserts,
        local_delete_ids,
        remote_order_by_id,
        remote_creates,
        remote_updates: remote_update_count,
        remote_deletes,
    })
}

fn validate_backup_directory(directory: &Path, home_dir: &Path) -> Result<PathBuf, AppError> {
    let portal_doc_dir = xdg_documents_portal_dir();
    validate_backup_directory_with_portal(directory, home_dir, portal_doc_dir.as_deref())
}

fn validate_backup_directory_with_portal(
    directory: &Path,
    home_dir: &Path,
    portal_doc_dir: Option<&Path>,
) -> Result<PathBuf, AppError> {
    reject_symlink(directory)?;
    let directory = directory.canonicalize()?;
    let home_dir = home_dir.canonicalize()?;
    let in_home = directory.starts_with(&home_dir);
    let in_portal = portal_doc_dir
        .and_then(|portal| portal.canonicalize().ok())
        .is_some_and(|portal| directory.starts_with(portal));
    if !in_home && !in_portal {
        return Err(AppError::BackupDirectoryOutsideHome);
    }
    Ok(directory)
}

fn xdg_documents_portal_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|runtime_dir| PathBuf::from(runtime_dir).join("doc"))
}

pub fn write_private_file_atomically(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let portal_doc_dir = xdg_documents_portal_dir();
    write_private_file_atomically_with_portal(path, contents, portal_doc_dir.as_deref())
}

fn write_private_file_atomically_with_portal(
    path: &Path,
    contents: &[u8],
    portal_doc_dir: Option<&Path>,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("baryon");
        let tmp_path = parent.join(format!(".{file_name}.tmp-{}", Uuid::new_v4()));
        match open_private_new_file(&tmp_path) {
            Ok(mut file) => {
                let write_result = write_private_to_opened_file(&mut file, contents);
                drop(file);
                if let Err(error) = write_result {
                    let _ = fs::remove_file(&tmp_path);
                    return Err(error);
                }
                if let Err(error) = fs::rename(&tmp_path, path) {
                    let _ = fs::remove_file(&tmp_path);
                    return Err(error);
                }
                return Ok(());
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::PermissionDenied
                        | std::io::ErrorKind::ReadOnlyFilesystem
                        | std::io::ErrorKind::NotFound
                ) && path_is_inside_portal_dir(path, portal_doc_dir) =>
            {
                // Documents Portal mounts may expose only the selected destination path and
                // disallow creating sibling temp files in the parent directory.
            }
            Err(error) => return Err(error),
        }
    } else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "destination path has no parent directory",
        ));
    }

    let mut file = open_private_portal_file(path)?;
    write_private_to_opened_file(&mut file, contents)
}

fn path_is_inside_portal_dir(path: &Path, portal_doc_dir: Option<&Path>) -> bool {
    let Some(portal_root) = portal_doc_dir.and_then(|dir| dir.canonicalize().ok()) else {
        return false;
    };
    let Some(parent) = path.parent().and_then(|dir| dir.canonicalize().ok()) else {
        return false;
    };
    parent.starts_with(portal_root)
}

fn open_private_new_file(path: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn open_private_portal_file(path: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    options.open(path)
}

fn write_private_to_opened_file(file: &mut fs::File, contents: &[u8]) -> std::io::Result<()> {
    write_private_to_opened_file_with_chmod(file, contents, set_private_file_mode)
}

#[cfg(unix)]
fn set_private_file_mode(file: &fs::File) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn set_private_file_mode(_file: &fs::File) -> std::io::Result<()> {
    Ok(())
}

fn write_private_to_opened_file_with_chmod(
    file: &mut fs::File,
    contents: &[u8],
    chmod_private: impl FnOnce(&fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::io::Write;

    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "refusing to write secrets to a non-regular file",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(err) = chmod_private(file)
            && metadata.permissions().mode() & 0o077 != 0
        {
            return Err(err);
        }
        let updated = file.metadata()?;
        if updated.permissions().mode() & 0o077 != 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "refusing to write secrets to a file with group or world permissions",
            ));
        }
    }
    #[cfg(not(unix))]
    {
        chmod_private(file)?;
    }

    file.set_len(0)?;
    file.write_all(contents)?;
    file.sync_all()
}

fn visible_items(items: Vec<AuthenticatorItem>) -> Vec<AuthenticatorItem> {
    items
        .into_iter()
        .filter(|item| {
            !matches!(
                item.sync_metadata.as_ref().map(|sync| sync.state),
                Some(LocalEntryState::PendingToDelete)
            )
        })
        .collect()
}

fn local_sync_entries(items: &[AuthenticatorItem]) -> Vec<LocalSyncEntry> {
    items
        .iter()
        .map(|item| {
            let state = item
                .sync_metadata
                .as_ref()
                .map(|sync| sync.state)
                .unwrap_or(LocalEntryState::PendingSync);
            let modify_time = item
                .sync_metadata
                .as_ref()
                .map(|sync| sync.modify_time)
                .unwrap_or_default();
            let local_modify_time = item
                .sync_metadata
                .as_ref()
                .and_then(|sync| sync.local_modify_time);
            LocalSyncEntry {
                item: item.clone(),
                state,
                modify_time,
                local_modify_time,
            }
        })
        .collect()
}

fn ensure_no_skipped_remote_entries(
    fetched_entries: usize,
    skipped_entries: usize,
) -> Result<(), AppError> {
    if skipped_entries == 0 {
        return Ok(());
    }

    Err(AppError::SyncInvariant(format!(
        "refusing to apply sync because {skipped_entries} of {fetched_entries} remote Authenticator entries could not be read safely"
    )))
}

fn remote_delete_ids_for_item(
    item_id: &str,
    canonical_remote_id: String,
    duplicate_remote_ids_by_item_id: &HashMap<String, Vec<String>>,
) -> Vec<String> {
    std::iter::once(canonical_remote_id)
        .chain(
            duplicate_remote_ids_by_item_id
                .get(item_id)
                .into_iter()
                .flatten()
                .cloned(),
        )
        .collect()
}

fn has_remote_sync_metadata(item: &AuthenticatorItem) -> bool {
    item.sync_metadata
        .as_ref()
        .is_some_and(|sync| !sync.entry_id.is_empty() && !sync.key_id.is_empty())
}

fn is_pending_delete(item: &AuthenticatorItem) -> bool {
    matches!(
        item.sync_metadata.as_ref().map(|sync| sync.state),
        Some(LocalEntryState::PendingToDelete)
    )
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct RemoteOrderRequest {
    entry_id: String,
    after_id: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct PendingRemoteOrderReplay {
    requests: Vec<RemoteOrderRequest>,
    retained_for_unsynced_items: bool,
}

fn pending_remote_order_replay(items: &[AuthenticatorItem]) -> PendingRemoteOrderReplay {
    let mut previous_remote_id = None;
    let mut requests = Vec::new();
    let mut retained_for_unsynced_items = false;

    for item in items {
        match synced_remote_entry_id(item) {
            Some(entry_id) => {
                let entry_id = entry_id.to_string();
                requests.push(RemoteOrderRequest {
                    entry_id: entry_id.clone(),
                    after_id: previous_remote_id.clone(),
                });
                previous_remote_id = Some(entry_id);
            }
            None => retained_for_unsynced_items = true,
        }
    }

    PendingRemoteOrderReplay {
        requests,
        retained_for_unsynced_items,
    }
}

fn pending_ordered_visible_ids(pending_ids: &[String], items: &[AuthenticatorItem]) -> Vec<String> {
    let visible_ids = items
        .iter()
        .map(|item| item.id.as_str())
        .collect::<HashSet<_>>();
    let mut seen = HashSet::new();
    let mut ordered = Vec::with_capacity(items.len());

    for id in pending_ids {
        if visible_ids.contains(id.as_str()) && seen.insert(id.as_str()) {
            ordered.push(id.clone());
        }
    }

    for item in items {
        if seen.insert(item.id.as_str()) {
            ordered.push(item.id.clone());
        }
    }

    ordered
}

fn synced_remote_entry_id(item: &AuthenticatorItem) -> Option<&str> {
    if is_pending_delete(item) {
        return None;
    }
    item.sync_metadata.as_ref().and_then(|sync| {
        (!sync.entry_id.is_empty() && !sync.key_id.is_empty()).then_some(sync.entry_id.as_str())
    })
}

fn sync_key_id_for_update(
    item: &AuthenticatorItem,
    remote_id: &str,
    remote_by_id: &HashMap<String, RemoteSyncEntry>,
) -> Result<String, AppError> {
    if let Some(key_id) = item
        .sync_metadata
        .as_ref()
        .map(|sync| sync.key_id.as_str())
        .filter(|key_id| !key_id.is_empty())
    {
        return Ok(key_id.to_string());
    }
    remote_by_id
        .get(remote_id)
        .and_then(|remote| {
            remote
                .item
                .sync_metadata
                .as_ref()
                .map(|sync| sync.key_id.clone())
        })
        .filter(|key_id| !key_id.is_empty())
        .ok_or_else(|| AppError::MissingRemoteEncryptionKey(remote_id.to_string()))
}

fn now_unix_seconds() -> i64 {
    Utc::now().timestamp()
}

fn reject_symlink(path: &Path) -> Result<(), AppError> {
    if path.symlink_metadata()?.file_type().is_symlink() {
        return Err(AppError::BackupPathSymlink);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use authenticator_domain::{EntryType, ItemSyncMetadata, OtpAlgorithm};
    use authenticator_security::MemorySecretStore;
    use authenticator_security::{SecretStore, SecretStoreError};
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct InspectableSecretStore {
        values: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    }

    impl InspectableSecretStore {
        fn is_empty(&self) -> bool {
            self.values.lock().unwrap().is_empty()
        }

        fn contains_key_with_prefix(&self, prefix: &str) -> bool {
            self.values
                .lock()
                .unwrap()
                .keys()
                .any(|key| key.starts_with(prefix))
        }
    }

    impl SecretStore for InspectableSecretStore {
        fn set_secret(&self, key_id: &str, secret: &[u8]) -> Result<(), SecretStoreError> {
            self.values
                .lock()
                .unwrap()
                .insert(key_id.to_string(), secret.to_vec());
            Ok(())
        }

        fn get_secret(&self, key_id: &str) -> Result<Vec<u8>, SecretStoreError> {
            self.values
                .lock()
                .unwrap()
                .get(key_id)
                .cloned()
                .ok_or(SecretStoreError::NotFound)
        }

        fn delete_secret(&self, key_id: &str) -> Result<(), SecretStoreError> {
            self.values.lock().unwrap().remove(key_id);
            Ok(())
        }
    }

    fn new_item(name: &str) -> ItemDraft {
        ItemDraft {
            entry_type: EntryType::Totp,
            issuer: "Example".to_string(),
            name: name.to_string(),
            note: String::new(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            secret: "JBSWY3DPEHPK3PXP".to_string(),
        }
    }

    fn synced_item(name: &str, remote_id: &str) -> AuthenticatorItem {
        let mut item = new_item(name).into_item(0.0).unwrap();
        item.sync_metadata = Some(ItemSyncMetadata {
            entry_id: remote_id.to_string(),
            revision: 1,
            key_id: "remote-key-id".to_string(),
            modify_time: 10,
            state: LocalEntryState::Synced,
            local_modify_time: None,
        });
        item
    }

    fn parsed_remote_entries(
        entries: Vec<RemoteSyncEntry>,
        duplicate_remote_ids_by_item_id: HashMap<String, Vec<String>>,
    ) -> ParsedRemoteEntries {
        let duplicates = duplicate_remote_ids_by_item_id.values().map(Vec::len).sum();
        ParsedRemoteEntries {
            entries,
            skipped: 0,
            duplicates,
            duplicate_remote_ids_by_item_id,
        }
    }

    fn remote_sync_entry(item: AuthenticatorItem, remote_id: &str) -> RemoteSyncEntry {
        RemoteSyncEntry {
            remote_id: remote_id.to_string(),
            revision: 1,
            item,
            modify_time: 10,
        }
    }

    #[test]
    fn complete_remote_entry_set_is_safe_to_sync() {
        ensure_no_skipped_remote_entries(3, 0).unwrap();
    }

    #[test]
    fn skipped_remote_entry_stops_sync() {
        let error = ensure_no_skipped_remote_entries(3, 1).unwrap_err();

        assert!(matches!(
            error,
            AppError::SyncInvariant(message)
                if message.contains("1 of 3 remote Authenticator entries")
        ));
    }

    #[test]
    fn sync_plan_creates_remote_entries_in_local_order() {
        let mut later = new_item("later").into_item(20.0).unwrap();
        let mut earlier = new_item("earlier").into_item(10.0).unwrap();
        later.sync_metadata = None;
        earlier.sync_metadata = None;
        let remote = parsed_remote_entries(Vec::new(), HashMap::new());

        let plan = plan_sync(&remote, &[later.clone(), earlier.clone()]).unwrap();

        assert_eq!(plan.remote_create_items, vec![earlier, later]);
        assert!(plan.local_upserts.is_empty());
        assert!(plan.local_delete_ids.is_empty());
        assert!(plan.remote_updates.is_empty());
        assert!(plan.remote_delete_ids.is_empty());
    }

    #[test]
    fn sync_plan_upserts_remote_only_entry_locally() {
        let remote_item = synced_item("remote-only", "remote-entry");
        let remote = parsed_remote_entries(
            vec![remote_sync_entry(remote_item.clone(), "remote-entry")],
            HashMap::new(),
        );

        let plan = plan_sync(&remote, &[]).unwrap();

        assert_eq!(plan.local_upserts, vec![remote_item]);
        assert_eq!(plan.remote_order_by_id.get("remote-entry"), Some(&0));
        assert!(plan.local_delete_ids.is_empty());
        assert!(plan.remote_create_items.is_empty());
        assert!(plan.remote_updates.is_empty());
        assert!(plan.remote_delete_ids.is_empty());
    }

    #[test]
    fn sync_plan_updates_changed_local_entry_with_remote_revision() {
        let mut remote_item = synced_item("server", "remote-entry");
        remote_item.sync_metadata.as_mut().unwrap().revision = 7;
        let mut remote_entry = remote_sync_entry(remote_item.clone(), "remote-entry");
        remote_entry.revision = 7;
        let remote = parsed_remote_entries(vec![remote_entry], HashMap::new());
        let mut local_item = remote_item;
        local_item.name = "local".to_string();
        let local_sync = local_item.sync_metadata.as_mut().unwrap();
        local_sync.state = LocalEntryState::PendingSync;
        local_sync.local_modify_time = Some(20);

        let plan = plan_sync(&remote, &[local_item.clone()]).unwrap();

        assert_eq!(plan.remote_updates.len(), 1);
        let update = &plan.remote_updates[0];
        assert_eq!(update.item, local_item);
        assert_eq!(update.remote_id, "remote-entry");
        assert_eq!(update.revision, 7);
        assert_eq!(update.key_id, "remote-key-id");
        assert!(plan.local_upserts.is_empty());
        assert!(plan.local_delete_ids.is_empty());
        assert!(plan.remote_create_items.is_empty());
        assert!(plan.remote_delete_ids.is_empty());
    }

    #[test]
    fn sync_plan_deletes_all_remote_duplicates_for_one_local_tombstone() {
        let mut local_item = synced_item("deleted", "current-remote-id");
        let item_id = local_item.id.clone();
        let local_sync = local_item.sync_metadata.as_mut().unwrap();
        local_sync.state = LocalEntryState::PendingToDelete;
        local_sync.local_modify_time = Some(20);
        let mut remote_item = local_item.clone();
        let remote_sync = remote_item.sync_metadata.as_mut().unwrap();
        remote_sync.state = LocalEntryState::Synced;
        remote_sync.local_modify_time = None;
        let duplicates = HashMap::from([(
            item_id.clone(),
            vec![
                "older-remote-id".to_string(),
                "oldest-remote-id".to_string(),
            ],
        )]);
        let remote = parsed_remote_entries(
            vec![remote_sync_entry(remote_item, "current-remote-id")],
            duplicates,
        );

        let plan = plan_sync(&remote, &[local_item]).unwrap();

        assert_eq!(plan.local_delete_ids, vec![item_id]);
        assert_eq!(
            plan.remote_delete_ids,
            vec![
                "current-remote-id".to_string(),
                "older-remote-id".to_string(),
                "oldest-remote-id".to_string(),
            ]
        );
        assert!(plan.local_upserts.is_empty());
        assert!(plan.remote_create_items.is_empty());
        assert!(plan.remote_updates.is_empty());
    }

    #[tokio::test]
    async fn first_run_uses_keyring_secret_store_when_available() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let service = LocalAuthenticatorService::open(repo, store.clone(), false)
            .await
            .unwrap();
        assert_eq!(service.startup_status(), &StartupStatus::Ready);
        let key_ref = service.repository().get_storage_key_ref().await.unwrap();
        assert_eq!(key_ref.source, StorageKeySource::Keyring);
        assert!(
            store
                .get_secret(key_ref.adapter_key_id.as_ref().unwrap())
                .is_ok()
        );
    }

    #[tokio::test]
    async fn ui_settings_are_persisted_without_unlocking_storage() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let service = LocalAuthenticatorService::open(repo, MemorySecretStore::default(), false)
            .await
            .unwrap();

        assert_eq!(service.get_setting("theme").await.unwrap(), None);
        service.put_setting("theme", "light").await.unwrap();
        assert_eq!(
            service.get_setting("theme").await.unwrap().as_deref(),
            Some("light")
        );
        service.delete_setting("theme").await.unwrap();
        assert_eq!(service.get_setting("theme").await.unwrap(), None);
    }

    #[tokio::test]
    async fn add_search_delete_local_item() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let service = LocalAuthenticatorService::open(repo, store, false)
            .await
            .unwrap();
        let item = service.add_item(new_item("alice")).await.unwrap();
        assert_eq!(service.list_items().await.unwrap().len(), 1);
        assert_eq!(service.search_items("ali").await.unwrap().len(), 1);
        service.delete_item(&item.id).await.unwrap();
        assert!(service.list_items().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn deleting_synced_item_marks_hidden_tombstone() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let service = LocalAuthenticatorService::open(repo, store, false)
            .await
            .unwrap();
        let mut item = service.add_item(new_item("alice")).await.unwrap();
        item.sync_metadata = Some(ItemSyncMetadata {
            entry_id: "remote-entry-id".to_string(),
            revision: 2,
            key_id: "remote-key-id".to_string(),
            modify_time: 10,
            state: LocalEntryState::Synced,
            local_modify_time: None,
        });
        let key = service.storage_key().unwrap().clone();
        service.repository().upsert_item(&item, &key).await.unwrap();

        service.delete_item(&item.id).await.unwrap();

        assert!(service.list_items().await.unwrap().is_empty());
        assert!(service.search_items("alice").await.unwrap().is_empty());
        let tombstone = service.repository().get_item(&item.id, &key).await.unwrap();
        let sync = tombstone.sync_metadata.unwrap();
        assert_eq!(sync.state, LocalEntryState::PendingToDelete);
        assert!(sync.local_modify_time.is_some());
    }

    #[tokio::test]
    async fn disconnecting_proton_sync_clears_metadata_and_keeps_local_deletes() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let service = LocalAuthenticatorService::open(repo, store, false)
            .await
            .unwrap();
        let mut synced = service.add_item(new_item("synced")).await.unwrap();
        synced.sync_metadata = Some(ItemSyncMetadata {
            entry_id: "remote-synced".to_string(),
            revision: 2,
            key_id: "remote-key-id".to_string(),
            modify_time: 10,
            state: LocalEntryState::Synced,
            local_modify_time: None,
        });
        let mut tombstone = service.add_item(new_item("deleted")).await.unwrap();
        tombstone.sync_metadata = Some(ItemSyncMetadata {
            entry_id: "remote-deleted".to_string(),
            revision: 2,
            key_id: "remote-key-id".to_string(),
            modify_time: 10,
            state: LocalEntryState::PendingToDelete,
            local_modify_time: Some(11),
        });
        let key = service.storage_key().unwrap().clone();
        service
            .repository()
            .upsert_item(&synced, &key)
            .await
            .unwrap();
        service
            .repository()
            .upsert_item(&tombstone, &key)
            .await
            .unwrap();
        service
            .repository()
            .put_pending_order(&[synced.id.clone(), tombstone.id.clone()])
            .await
            .unwrap();
        service
            .repository()
            .connection()
            .execute(
                "INSERT INTO remote_keys (id, user_key_id, encrypted_data) VALUES ('remote-key-id', 'user-key-id', x'010203')",
                (),
            )
            .await
            .unwrap();

        service.disconnect_proton_sync_state().await.unwrap();

        let items = service.repository().list_items(&key).await.unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, synced.id);
        assert_eq!(items[0].sync_metadata, None);
        assert!(!service.repository().has_pending_order().await.unwrap());
        let mut remote_key_rows = service
            .repository()
            .connection()
            .query("SELECT id FROM remote_keys", ())
            .await
            .unwrap();
        assert!(remote_key_rows.next().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn unavailable_keyring_requires_explicit_fallback_consent() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let service = LocalAuthenticatorService::open(repo, FailingStore, false)
            .await
            .unwrap();
        assert!(matches!(
            service.startup_status(),
            StartupStatus::NeedsFallbackConsent { .. }
        ));
    }

    #[tokio::test]
    async fn explicit_fallback_consent_creates_fallback_key_ref() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let mut service = LocalAuthenticatorService::open(repo, FailingStore, false)
            .await
            .unwrap();
        service.accept_fallback_storage().await.unwrap();
        assert_eq!(service.startup_status(), &StartupStatus::Ready);
        let key_ref = service.repository().get_storage_key_ref().await.unwrap();
        assert_eq!(key_ref.source, StorageKeySource::Fallback);
        assert!(key_ref.unsafe_key.is_some());
    }

    #[tokio::test]
    async fn service_reorders_items() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let service = LocalAuthenticatorService::open(repo, store, false)
            .await
            .unwrap();
        let first = service.add_item(new_item("first")).await.unwrap();
        let second = service.add_item(new_item("second")).await.unwrap();
        service
            .reorder_items(&[second.id.clone(), first.id.clone()])
            .await
            .unwrap();
        let items = service.list_items().await.unwrap();
        assert_eq!(
            items
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            vec![second.id.as_str(), first.id.as_str()]
        );
        assert_eq!(
            service.repository().get_pending_order().await.unwrap(),
            Some(vec![second.id.clone(), first.id.clone()])
        );
    }

    #[test]
    fn pending_remote_order_replay_uses_local_synced_order() {
        let local_only = new_item("local-only").into_item(0.0).unwrap();
        let first = synced_item("first", "remote-first");
        let second = synced_item("second", "remote-second");
        let third = synced_item("third", "remote-third");
        let items = vec![first, local_only, second, third];

        assert_eq!(
            pending_remote_order_replay(&items),
            PendingRemoteOrderReplay {
                requests: vec![
                    RemoteOrderRequest {
                        entry_id: "remote-first".to_string(),
                        after_id: None,
                    },
                    RemoteOrderRequest {
                        entry_id: "remote-second".to_string(),
                        after_id: Some("remote-first".to_string()),
                    },
                    RemoteOrderRequest {
                        entry_id: "remote-third".to_string(),
                        after_id: Some("remote-second".to_string()),
                    },
                ],
                retained_for_unsynced_items: true,
            }
        );
    }

    #[test]
    fn pending_remote_order_replay_clears_when_all_visible_items_are_synced() {
        let first = synced_item("first", "remote-first");
        let second = synced_item("second", "remote-second");
        let items = vec![second, first];

        assert_eq!(
            pending_remote_order_replay(&items),
            PendingRemoteOrderReplay {
                requests: vec![
                    RemoteOrderRequest {
                        entry_id: "remote-second".to_string(),
                        after_id: None,
                    },
                    RemoteOrderRequest {
                        entry_id: "remote-first".to_string(),
                        after_id: Some("remote-second".to_string()),
                    },
                ],
                retained_for_unsynced_items: false,
            }
        );
    }

    #[test]
    fn pending_remote_order_replay_retains_all_unsynced_order() {
        let unsynced = new_item("unsynced").into_item(0.0).unwrap();

        assert_eq!(
            pending_remote_order_replay(&[unsynced]),
            PendingRemoteOrderReplay {
                requests: vec![],
                retained_for_unsynced_items: true,
            }
        );
    }

    #[test]
    fn pending_order_snapshot_filters_deleted_items_and_appends_new_items() {
        let first = synced_item("first", "remote-first");
        let second = synced_item("second", "remote-second");
        let new_remote = synced_item("new-remote", "remote-new");

        let ordered = pending_ordered_visible_ids(
            &[
                "deleted-item".to_string(),
                second.id.clone(),
                second.id.clone(),
                first.id.clone(),
            ],
            &[new_remote.clone(), first.clone(), second.clone()],
        );

        assert_eq!(ordered, vec![second.id, first.id, new_remote.id]);
    }

    #[tokio::test]
    async fn service_exports_and_imports_proton_json() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let service = LocalAuthenticatorService::open(repo, store, false)
            .await
            .unwrap();
        service.add_item(new_item("alice")).await.unwrap();
        let exported = service.export_to_proton_json(None).await.unwrap();

        let target_repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let target_store = MemorySecretStore::default();
        let target = LocalAuthenticatorService::open(target_repo, target_store, false)
            .await
            .unwrap();
        let summary = target
            .import_from_bytes(
                ImportProvider::ProtonAuthenticatorJson,
                exported.as_bytes(),
                None,
            )
            .await
            .unwrap();
        assert_eq!(summary.imported.len(), 1);
        assert_eq!(target.list_items().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn password_lock_rotates_storage_and_requires_unlock() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let mut service = LocalAuthenticatorService::open_with_password_kdf(
            repo.clone(),
            store.clone(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        let item = service.add_item(new_item("alice")).await.unwrap();
        let initial_key_id = service
            .repository()
            .get_storage_key_ref()
            .await
            .unwrap()
            .adapter_key_id
            .unwrap();
        assert!(store.get_secret(&initial_key_id).is_ok());

        service.enable_password_lock("correct").await.unwrap();
        assert_eq!(
            service
                .repository()
                .get_storage_key_ref()
                .await
                .unwrap()
                .source,
            StorageKeySource::Password
        );
        assert!(matches!(
            store.get_secret(&initial_key_id),
            Err(SecretStoreError::NotFound)
        ));

        let mut locked = LocalAuthenticatorService::open_with_password_kdf(
            repo,
            store,
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        assert_eq!(locked.startup_status(), &StartupStatus::Locked);
        assert!(matches!(
            locked.list_items().await,
            Err(AppError::NotUnlocked)
        ));
        assert!(locked.unlock_with_password("wrong").await.is_err());
        assert_eq!(locked.failed_unlock_attempts(), 1);
        locked.unlock_with_password("correct").await.unwrap();
        let restored = locked.list_items().await.unwrap();
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].id, item.id);
    }

    #[tokio::test]
    async fn first_run_storage_failure_removes_new_keyring_secret() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        repo.connection()
            .execute(
                "CREATE TRIGGER fail_first_run_key_ref \
                 BEFORE INSERT ON storage_key_ref \
                 BEGIN SELECT RAISE(FAIL, 'forced first-run failure'); END",
                (),
            )
            .await
            .unwrap();
        let store = InspectableSecretStore::default();

        let result = LocalAuthenticatorService::open(repo, store.clone(), false).await;

        assert!(matches!(result, Err(AppError::Storage(_))));
        assert!(store.is_empty());
    }

    #[tokio::test]
    async fn failed_password_lock_rotation_keeps_original_key_and_data() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let mut service = LocalAuthenticatorService::open_with_password_kdf(
            repo.clone(),
            store.clone(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        service.add_item(new_item("alice")).await.unwrap();
        let previous_key_ref = repo.get_storage_key_ref().await.unwrap();
        let previous_key_id = previous_key_ref.adapter_key_id.clone().unwrap();
        repo.connection()
            .execute(
                "CREATE TRIGGER fail_password_rotation \
                 BEFORE DELETE ON storage_key_ref \
                 BEGIN SELECT RAISE(FAIL, 'forced password rotation failure'); END",
                (),
            )
            .await
            .unwrap();

        assert!(matches!(
            service.enable_password_lock("correct").await,
            Err(AppError::Storage(_))
        ));

        assert_eq!(repo.get_storage_key_ref().await.unwrap(), previous_key_ref);
        assert!(store.get_secret(&previous_key_id).is_ok());
        assert_eq!(service.list_items().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn biometric_setting_failure_removes_new_secondary_secret() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = InspectableSecretStore::default();
        let mut service = LocalAuthenticatorService::open_with_password_kdf(
            repo.clone(),
            store.clone(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        service.enable_password_lock("correct").await.unwrap();
        assert!(store.is_empty());
        repo.connection()
            .execute(
                "CREATE TRIGGER fail_biometric_setting \
                 BEFORE INSERT ON settings \
                 WHEN NEW.key = 'biometricUnlockKeyId' \
                 BEGIN SELECT RAISE(FAIL, 'forced biometric setting failure'); END",
                (),
            )
            .await
            .unwrap();

        let result = service.enable_biometric_unlock().await;

        assert!(matches!(result, Err(AppError::Storage(_))));
        assert!(!store.contains_key_with_prefix(BIOMETRIC_UNLOCK_SECRET_PREFIX));
        assert!(!service.biometric_unlock_enabled().await.unwrap());
    }

    #[tokio::test]
    async fn failed_local_reset_keeps_existing_key_and_data_readable() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let mut service = LocalAuthenticatorService::open(repo.clone(), store.clone(), false)
            .await
            .unwrap();
        service.add_item(new_item("alice")).await.unwrap();
        let previous_key_ref = repo.get_storage_key_ref().await.unwrap();
        let previous_key_id = previous_key_ref.adapter_key_id.clone().unwrap();
        repo.connection()
            .execute(
                "CREATE TRIGGER fail_local_reset \
                 BEFORE DELETE ON storage_key_ref \
                 BEGIN SELECT RAISE(FAIL, 'forced reset failure'); END",
                (),
            )
            .await
            .unwrap();

        assert!(matches!(
            service.reset_local_data().await,
            Err(AppError::Storage(_))
        ));
        assert_eq!(repo.get_storage_key_ref().await.unwrap(), previous_key_ref);
        assert!(store.get_secret(&previous_key_id).is_ok());
        assert_eq!(service.list_items().await.unwrap().len(), 1);

        drop(service);
        let reopened = LocalAuthenticatorService::open(repo, store, false)
            .await
            .unwrap();
        assert_eq!(reopened.list_items().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn password_lock_allows_ten_failed_attempts_like_original_client() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let service = LocalAuthenticatorService::open_with_password_kdf(
            repo,
            MemorySecretStore::default(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();

        assert_eq!(service.max_failed_unlock_attempts(), 10);
    }

    #[tokio::test]
    async fn password_lock_failed_attempts_persist_until_success() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let mut service = LocalAuthenticatorService::open_with_password_kdf(
            repo.clone(),
            store.clone(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        service.enable_password_lock("correct").await.unwrap();

        let mut locked = LocalAuthenticatorService::open_with_password_kdf(
            repo.clone(),
            store.clone(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        assert!(locked.unlock_with_password("wrong").await.is_err());
        assert_eq!(locked.failed_unlock_attempts(), 1);

        let mut reopened = LocalAuthenticatorService::open_with_password_kdf(
            repo.clone(),
            store.clone(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        assert_eq!(reopened.failed_unlock_attempts(), 1);

        reopened.unlock_with_password("correct").await.unwrap();
        let reopened_again = LocalAuthenticatorService::open_with_password_kdf(
            repo,
            store,
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        assert_eq!(reopened_again.failed_unlock_attempts(), 0);
    }

    #[tokio::test]
    async fn password_lock_can_be_disabled_back_to_keyring_storage() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let mut service = LocalAuthenticatorService::open_with_password_kdf(
            repo,
            store.clone(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        let item = service.add_item(new_item("alice")).await.unwrap();

        service.enable_password_lock("correct").await.unwrap();
        service.disable_password_lock().await.unwrap();

        let key_ref = service.repository().get_storage_key_ref().await.unwrap();
        assert_eq!(key_ref.source, StorageKeySource::Keyring);
        assert!(
            store
                .get_secret(key_ref.adapter_key_id.as_ref().unwrap())
                .is_ok()
        );
        let restored = service.list_items().await.unwrap();
        assert_eq!(restored[0].id, item.id);
    }

    #[tokio::test]
    async fn biometric_unlock_requires_password_lock() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let mut service = LocalAuthenticatorService::open_with_password_kdf(
            repo,
            MemorySecretStore::default(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();

        assert!(matches!(
            service.enable_biometric_unlock().await,
            Err(AppError::BiometricRequiresPasswordLock)
        ));
    }

    #[tokio::test]
    async fn biometric_unlock_stores_secondary_secret_for_password_locked_storage() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let mut service = LocalAuthenticatorService::open_with_password_kdf(
            repo.clone(),
            store.clone(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        let item = service.add_item(new_item("alice")).await.unwrap();
        service.enable_password_lock("correct").await.unwrap();
        service.enable_biometric_unlock().await.unwrap();
        assert!(service.biometric_unlock_enabled().await.unwrap());

        let key_id = service
            .repository()
            .get_setting(BIOMETRIC_UNLOCK_KEY_ID_KEY)
            .await
            .unwrap()
            .unwrap();
        assert!(key_id.starts_with(BIOMETRIC_UNLOCK_SECRET_PREFIX));
        assert!(store.get_secret(&key_id).is_ok());

        let mut locked = LocalAuthenticatorService::open_with_password_kdf(
            repo,
            store,
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        assert_eq!(locked.startup_status(), &StartupStatus::Locked);
        locked.unlock_with_biometric_secret().await.unwrap();
        let restored = locked.list_items().await.unwrap();
        assert_eq!(restored[0].id, item.id);
        assert_eq!(locked.failed_unlock_attempts(), 0);
    }

    #[tokio::test]
    async fn disabling_biometric_unlock_removes_setting_and_secret() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let mut service = LocalAuthenticatorService::open_with_password_kdf(
            repo,
            store.clone(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();

        service.enable_password_lock("correct").await.unwrap();
        service.enable_biometric_unlock().await.unwrap();
        let key_id = service
            .repository()
            .get_setting(BIOMETRIC_UNLOCK_KEY_ID_KEY)
            .await
            .unwrap()
            .unwrap();

        service.disable_biometric_unlock().await.unwrap();

        assert!(!service.biometric_unlock_enabled().await.unwrap());
        assert!(matches!(
            store.get_secret(&key_id),
            Err(SecretStoreError::NotFound)
        ));
    }

    #[tokio::test]
    async fn reset_local_data_removes_biometric_unlock_secret() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let mut service = LocalAuthenticatorService::open_with_password_kdf(
            repo,
            store.clone(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();

        service.enable_password_lock("correct").await.unwrap();
        service.enable_biometric_unlock().await.unwrap();
        let key_id = service
            .repository()
            .get_setting(BIOMETRIC_UNLOCK_KEY_ID_KEY)
            .await
            .unwrap()
            .unwrap();

        service.reset_local_data().await.unwrap();

        assert!(!service.biometric_unlock_enabled().await.unwrap());
        assert!(matches!(
            store.get_secret(&key_id),
            Err(SecretStoreError::NotFound)
        ));
    }

    #[tokio::test]
    async fn fallback_storage_can_be_secured_later_with_keyring_storage() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let mut fallback = LocalAuthenticatorService::open(repo.clone(), FailingStore, false)
            .await
            .unwrap();
        fallback.accept_fallback_storage().await.unwrap();
        let item = fallback.add_item(new_item("alice")).await.unwrap();
        assert_eq!(
            fallback.storage_key_source().await.unwrap(),
            StorageKeySource::Fallback
        );

        let store = MemorySecretStore::default();
        let mut secured = LocalAuthenticatorService::open(repo, store.clone(), false)
            .await
            .unwrap();
        secured.secure_fallback_storage().await.unwrap();

        let key_ref = secured.repository().get_storage_key_ref().await.unwrap();
        assert_eq!(key_ref.source, StorageKeySource::Keyring);
        assert!(
            store
                .get_secret(key_ref.adapter_key_id.as_ref().unwrap())
                .is_ok()
        );
        let restored = secured.list_items().await.unwrap();
        assert_eq!(restored[0].id, item.id);
    }

    #[tokio::test]
    async fn too_many_failed_unlock_attempts_reset_local_data() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let mut service = LocalAuthenticatorService::open_with_password_kdf(
            repo.clone(),
            store,
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        service.max_failed_unlock_attempts = 2;
        service.add_item(new_item("alice")).await.unwrap();
        service.enable_password_lock("correct").await.unwrap();

        let mut locked = LocalAuthenticatorService::open_with_password_kdf(
            repo,
            MemorySecretStore::default(),
            false,
            PasswordKdf::fast_for_tests(),
        )
        .await
        .unwrap();
        locked.max_failed_unlock_attempts = 2;
        assert!(locked.unlock_with_password("wrong").await.is_err());
        assert!(matches!(
            locked.unlock_with_password("wrong").await,
            Err(AppError::TooManyFailedUnlockAttempts)
        ));
        assert_eq!(locked.startup_status(), &StartupStatus::Ready);
        assert!(locked.list_items().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn encrypted_backup_configuration_writes_and_prunes_backups() {
        let home_dir = std::env::temp_dir().join(format!("baryon-{}", Uuid::new_v4()));
        let backup_dir = home_dir.join("backups");
        std::fs::create_dir_all(&backup_dir).unwrap();

        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let service = LocalAuthenticatorService::open(repo, store, false)
            .await
            .unwrap();
        service.add_item(new_item("alice")).await.unwrap();
        service
            .configure_automatic_backup(&backup_dir, "backup-password", &home_dir)
            .await
            .unwrap();
        assert_eq!(
            service
                .configured_backup_directory()
                .await
                .unwrap()
                .as_deref(),
            Some(backup_dir.as_path())
        );

        let stored_password = service
            .repository()
            .get_backup_state(BACKUP_PASSWORD_KEY)
            .await
            .unwrap()
            .unwrap();
        assert!(!stored_password.contains("backup-password"));
        service.disable_automatic_backup().await.unwrap();
        assert_eq!(service.configured_backup_directory().await.unwrap(), None);
        assert_eq!(
            service
                .repository()
                .get_backup_state(BACKUP_PASSWORD_KEY)
                .await
                .unwrap(),
            None
        );

        service
            .configure_automatic_backup(&backup_dir, "backup-password", &home_dir)
            .await
            .unwrap();
        for day in 1..=7 {
            let path = backup_dir.join(automatic_backup_file_name(
                NaiveDate::from_ymd_opt(2026, 6, day).unwrap(),
            ));
            std::fs::write(path, b"old").unwrap();
        }

        let summary = service
            .write_encrypted_backup_for_date(
                &backup_dir,
                "backup-password",
                NaiveDate::from_ymd_opt(2026, 6, 8).unwrap(),
            )
            .await
            .unwrap();
        let backup = std::fs::read_to_string(&summary.path).unwrap();
        assert!(!backup.contains("JBSWY3DPEHPK3PXP"));
        assert_eq!(summary.pruned.len(), 3);

        let remaining_backup_count = std::fs::read_dir(&backup_dir).unwrap().count();
        assert_eq!(remaining_backup_count, 5);
        std::fs::remove_dir_all(home_dir).unwrap();
    }

    #[tokio::test]
    async fn configured_backup_run_persists_last_backup_epoch() {
        let home_dir = std::env::temp_dir().join(format!("baryon-{}", Uuid::new_v4()));
        let backup_dir = home_dir.join("backups");
        std::fs::create_dir_all(&backup_dir).unwrap();

        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let service = LocalAuthenticatorService::open(repo, MemorySecretStore::default(), false)
            .await
            .unwrap();
        service.add_item(new_item("alice")).await.unwrap();
        service
            .configure_automatic_backup(&backup_dir, "backup-password", &home_dir)
            .await
            .unwrap();

        let before = Utc::now().timestamp() - 1;
        let summary = service.run_configured_backup().await.unwrap().unwrap();
        assert!(summary.path.exists());
        assert!(service.last_backup_epoch().await.unwrap().unwrap() >= before);

        std::fs::remove_dir_all(home_dir).unwrap();
    }

    #[tokio::test]
    async fn storage_key_rotation_preserves_automatic_backups() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let mut service = LocalAuthenticatorService::open(repo, store, false)
            .await
            .unwrap();
        let home_dir =
            std::env::temp_dir().join(format!("baryon-backup-rotate-{}", Uuid::new_v4()));
        let backup_dir = home_dir.join("backups");
        std::fs::create_dir_all(&backup_dir).unwrap();

        service.add_item(new_item("alice")).await.unwrap();
        service
            .configure_automatic_backup(&backup_dir, "backup-password", &home_dir)
            .await
            .unwrap();

        service.enable_password_lock("app-lock-pw").await.unwrap();
        let after_lock = service.run_configured_backup().await.unwrap().unwrap();
        let exported = std::fs::read(&after_lock.path).unwrap();
        let reimported = authenticator_import::import_items(
            ImportProvider::ProtonAuthenticatorEncryptedJson,
            &exported,
            Some("backup-password"),
        )
        .unwrap();
        assert_eq!(reimported.imported.len(), 1);

        service.disable_password_lock().await.unwrap();
        let after_unlock = service.run_configured_backup().await.unwrap().unwrap();
        assert!(after_unlock.path.exists());

        std::fs::remove_dir_all(home_dir).unwrap();
    }

    #[tokio::test]
    async fn apply_local_sync_result_preserves_concurrent_local_edits_and_deletes() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let service = LocalAuthenticatorService::open(repo, MemorySecretStore::default(), false)
            .await
            .unwrap();

        let edited = service.add_item(new_item("edited")).await.unwrap();
        let deleted = service.add_item(new_item("deleted")).await.unwrap();
        let unchanged = service.add_item(new_item("unchanged")).await.unwrap();
        let key = service.storage_key().unwrap().clone();
        let snapshot = service.repository.list_items(&key).await.unwrap();

        // Simulate concurrent user mutations while remote sync requests are in flight.
        let mut updated_draft = new_item("edited");
        updated_draft.name = "edited-locally-during-sync".to_string();
        service
            .update_item(&edited.id, updated_draft)
            .await
            .unwrap();
        service.delete_item(&deleted.id).await.unwrap();

        let mut stale_edited = edited.clone();
        stale_edited.name = "stale-remote-name".to_string();
        let mut stale_deleted = deleted.clone();
        stale_deleted.name = "resurrected-remote-name".to_string();
        stale_deleted.sync_metadata = Some(authenticator_domain::ItemSyncMetadata {
            entry_id: "remote-created-during-sync".to_string(),
            revision: 1,
            key_id: "remote-key".to_string(),
            state: LocalEntryState::Synced,
            modify_time: 100,
            local_modify_time: None,
        });
        let mut updated_unchanged = unchanged.clone();
        updated_unchanged.name = "synced-unchanged".to_string();
        let new_remote = new_item("new-remote").into_item(99.0).unwrap();

        let execution = SyncExecutionResult {
            local_upserts: vec![
                stale_edited,
                stale_deleted,
                updated_unchanged.clone(),
                new_remote.clone(),
            ],
            local_delete_ids: vec![edited.id.clone()],
            remote_creates: 0,
            remote_updates: 0,
            remote_deletes: 0,
            remote_order_by_id: HashMap::new(),
        };

        let (applied_upserts, applied_deletes) = service
            .apply_local_sync_result(&key, &snapshot, &execution)
            .await
            .unwrap();
        assert_eq!(applied_upserts, 2);
        assert_eq!(applied_deletes, 0);

        let final_items = service.list_items().await.unwrap();
        let by_id = final_items
            .iter()
            .map(|item| (item.id.as_str(), item.name.as_str()))
            .collect::<HashMap<_, _>>();
        assert_eq!(
            by_id.get(edited.id.as_str()),
            Some(&"edited-locally-during-sync")
        );
        assert!(!by_id.contains_key(deleted.id.as_str()));
        let stored_tombstone = service
            .repository
            .get_item(&deleted.id, &key)
            .await
            .expect("deleted item with completed remote create should become a tombstone");
        assert_eq!(
            stored_tombstone
                .sync_metadata
                .as_ref()
                .map(|sync| (sync.entry_id.as_str(), sync.state)),
            Some((
                "remote-created-during-sync",
                LocalEntryState::PendingToDelete
            ))
        );
        assert_eq!(by_id.get(unchanged.id.as_str()), Some(&"synced-unchanged"));
        assert_eq!(by_id.get(new_remote.id.as_str()), Some(&"new-remote"));
    }

    #[tokio::test]
    async fn max_failed_unlock_attempts_reports_wipe_even_if_secret_cleanup_fails() {
        #[derive(Clone)]
        struct DeleteFailingStore(MemorySecretStore);

        impl SecretStore for DeleteFailingStore {
            fn set_secret(&self, key_id: &str, secret: &[u8]) -> Result<(), SecretStoreError> {
                self.0.set_secret(key_id, secret)
            }

            fn get_secret(&self, key_id: &str) -> Result<Vec<u8>, SecretStoreError> {
                self.0.get_secret(key_id)
            }

            fn delete_secret(&self, _key_id: &str) -> Result<(), SecretStoreError> {
                Err(SecretStoreError::Keyring("delete blocked".to_string()))
            }
        }

        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = DeleteFailingStore(MemorySecretStore::default());
        let mut service = LocalAuthenticatorService::open(repo, store, false)
            .await
            .unwrap();
        service.add_item(new_item("alice")).await.unwrap();
        // Enable password lock (cleanup of previous keyring key will fail, but password lock commits)
        let _ = service.enable_password_lock("correct-password").await;
        // Enable biometric unlock so wipe has a secret to clean up
        service.enable_biometric_unlock().await.unwrap();

        let locked_repo = service.repository.clone();
        let mut locked =
            LocalAuthenticatorService::open(locked_repo, service.secret_store.clone(), false)
                .await
                .unwrap();

        let max_attempts = locked.max_failed_unlock_attempts();
        for _ in 0..(max_attempts - 1) {
            assert!(matches!(
                locked.unlock_with_password("wrong").await,
                Err(AppError::Password(_))
            ));
        }
        assert!(matches!(
            locked.unlock_with_password("wrong").await,
            Err(AppError::TooManyFailedUnlockAttempts)
        ));
        assert!(locked.list_items().await.unwrap().is_empty());
    }

    #[test]
    fn only_terminal_token_refresh_errors_require_reauthentication() {
        let terminal = AppError::ProtonAuthentication(SessionAuthenticationError::TokenRefresh(
            authenticator_sync::TokenRefreshError::ReauthenticationRequired {
                details: "refresh token rejected".to_string(),
            },
        ));
        assert!(terminal.requires_proton_reauthentication());

        let network = AppError::ProtonAuthentication(SessionAuthenticationError::TokenRefresh(
            authenticator_sync::TokenRefreshError::Network {
                details: "connection timed out".to_string(),
            },
        ));
        assert!(!network.requires_proton_reauthentication());

        let nested_api = AppError::SyncApi(AuthenticatorApiError::TokenRefresh(
            authenticator_sync::TokenRefreshError::ReauthenticationRequired {
                details: "invalid refresh token".to_string(),
            },
        ));
        assert!(nested_api.requires_proton_reauthentication());
    }

    #[test]
    fn missing_remote_sync_user_keys_require_an_unlock_prompt() {
        let error = AppError::RemoteKeySync(RemoteKeySyncError::MissingUserKeys);

        assert!(error.requires_proton_key_unlock());
        assert!(!error.requires_proton_reauthentication());
    }

    #[tokio::test]
    async fn locked_reset_marks_proton_signout_pending_until_cleared() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let mut service = LocalAuthenticatorService::open(repo.clone(), store.clone(), false)
            .await
            .unwrap();
        service.add_item(new_item("alice")).await.unwrap();
        service.enable_password_lock("secret-pass").await.unwrap();

        let mut locked = LocalAuthenticatorService::open(repo.clone(), store.clone(), false)
            .await
            .unwrap();
        assert_eq!(locked.startup_status(), &StartupStatus::Locked);

        locked.reset_local_data().await.unwrap();
        assert!(locked.proton_signout_pending().await.unwrap());

        // A second reset before Proton sign-out completes must preserve the pending flag even
        // though the replacement vault is no longer password-locked.
        locked.reset_local_data().await.unwrap();
        assert!(locked.proton_signout_pending().await.unwrap());

        let reopened = LocalAuthenticatorService::open(repo, store, false)
            .await
            .unwrap();
        assert!(reopened.proton_signout_pending().await.unwrap());

        reopened.clear_proton_signout_pending().await.unwrap();
        assert!(!reopened.proton_signout_pending().await.unwrap());
    }

    #[tokio::test]
    async fn import_from_bytes_skips_existing_ids_without_overwriting_sync_metadata() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let service = LocalAuthenticatorService::open(repo, MemorySecretStore::default(), false)
            .await
            .unwrap();
        let mut existing = service
            .add_item(new_item("existing@example.com"))
            .await
            .unwrap();
        existing.sync_metadata = Some(authenticator_domain::ItemSyncMetadata {
            entry_id: "remote-id-1".to_string(),
            revision: 7,
            key_id: "remote-key-1".to_string(),
            state: LocalEntryState::Synced,
            modify_time: 1_700_000_000,
            local_modify_time: None,
        });
        let key = service.storage_key().unwrap().clone();
        service
            .repository
            .upsert_item(&existing, &key)
            .await
            .unwrap();

        let exported = service.export_to_proton_json(None).await.unwrap();
        let summary = service
            .import_from_bytes(
                ImportProvider::ProtonAuthenticatorJson,
                exported.as_bytes(),
                None,
            )
            .await
            .unwrap();
        assert!(summary.imported.is_empty());
        assert_eq!(summary.skipped.len(), 1);
        assert!(summary.skipped[0].message.contains("already exists"));

        let stored = service
            .repository
            .get_item(&existing.id, &key)
            .await
            .unwrap();
        assert_eq!(stored.sync_metadata, existing.sync_metadata);
    }

    #[test]
    fn validate_backup_directory_allows_portal_doc_tree_and_rejects_outside_dirs() {
        let root = std::env::temp_dir().join(format!("baryon-portal-test-{}", Uuid::new_v4()));
        let home_dir = root.join("home");
        let portal_doc_dir = root.join("runtime/doc");
        let portal_grant = portal_doc_dir.join("abcd1234/Backups");
        let outside_dir = root.join("outside");
        fs::create_dir_all(&home_dir).unwrap();
        fs::create_dir_all(&portal_grant).unwrap();
        fs::create_dir_all(&outside_dir).unwrap();

        let allowed =
            validate_backup_directory_with_portal(&portal_grant, &home_dir, Some(&portal_doc_dir))
                .expect("Flatpak Documents Portal path should be accepted");
        assert_eq!(allowed, portal_grant.canonicalize().unwrap());

        let rejected =
            validate_backup_directory_with_portal(&outside_dir, &home_dir, Some(&portal_doc_dir));
        assert!(matches!(
            rejected,
            Err(AppError::BackupDirectoryOutsideHome)
        ));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn write_private_file_atomically_sets_owner_only_permissions_and_replaces_existing_file() {
        let root = std::env::temp_dir().join(format!("baryon-private-file-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let target = root.join("export.json");

        write_private_file_atomically(&target, b"first-secret").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"first-secret");

        write_private_file_atomically(&target, b"second-secret").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"second-secret");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&target).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn private_file_fallback_is_portal_only_and_fails_closed_without_truncating() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let root = std::env::temp_dir().join(format!("baryon-portal-fallback-{}", Uuid::new_v4()));
        let portal_root = root.join("runtime/doc");
        let portal_grant = portal_root.join("abcd1234");
        let outside_dir = root.join("outside");
        fs::create_dir_all(&portal_grant).unwrap();
        fs::create_dir_all(&outside_dir).unwrap();

        let outside_target = outside_dir.join("export.json");
        fs::write(&outside_target, b"original-outside").unwrap();
        fs::set_permissions(&outside_dir, fs::Permissions::from_mode(0o500)).unwrap();
        let outside_err = write_private_file_atomically_with_portal(
            &outside_target,
            b"secret-outside",
            Some(&portal_root),
        );
        fs::set_permissions(&outside_dir, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            outside_err.is_err(),
            "non-portal read-only parent must reject instead of falling back"
        );
        assert_eq!(fs::read(&outside_target).unwrap(), b"original-outside");

        let portal_target = portal_grant.join("export.json");
        fs::write(&portal_target, b"initial").unwrap();
        fs::set_permissions(&portal_target, fs::Permissions::from_mode(0o644)).unwrap();
        fs::set_permissions(&portal_grant, fs::Permissions::from_mode(0o500)).unwrap();
        write_private_file_atomically_with_portal(
            &portal_target,
            b"portal-secret",
            Some(&portal_root),
        )
        .expect("portal fallback should tighten permissions and write");
        fs::set_permissions(&portal_grant, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(fs::read(&portal_target).unwrap(), b"portal-secret");
        assert_eq!(
            fs::metadata(&portal_target).unwrap().permissions().mode() & 0o777,
            0o600
        );

        let symlink_target_real = root.join("real-target.txt");
        fs::write(&symlink_target_real, b"untouched").unwrap();
        let portal_link = portal_grant.join("link.json");
        symlink(&symlink_target_real, &portal_link).unwrap();
        fs::set_permissions(&portal_grant, fs::Permissions::from_mode(0o500)).unwrap();
        let link_err = write_private_file_atomically_with_portal(
            &portal_link,
            b"should-not-write",
            Some(&portal_root),
        );
        fs::set_permissions(&portal_grant, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(link_err.is_err(), "portal fallback must reject symlinks");
        assert_eq!(fs::read(&symlink_target_real).unwrap(), b"untouched");

        let broad_target = root.join("broad.json");
        fs::write(&broad_target, b"keep-me").unwrap();
        fs::set_permissions(&broad_target, fs::Permissions::from_mode(0o644)).unwrap();
        let mut opened = open_private_portal_file(&broad_target).unwrap();
        let chmod_err = write_private_to_opened_file_with_chmod(&mut opened, b"secret", |_| {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "chmod unsupported",
            ))
        });
        assert!(
            chmod_err.is_err(),
            "broadly readable destination must fail closed if chmod fails"
        );
        assert_eq!(
            fs::read(&broad_target).unwrap(),
            b"keep-me",
            "destination must remain untouched when permission tightening fails"
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn existing_vault_upgrade_preserves_legacy_account_binding_without_restoring_session() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let service = LocalAuthenticatorService::open(repo.clone(), store.clone(), false)
            .await
            .unwrap();
        // Simulate a pre-vaultId database that already has a storage_key_ref and legacy account
        // binding in Secret Service, but no `vaultId` setting yet.
        repo.delete_setting(VAULT_ID_KEY).await.unwrap();
        let legacy_session_service = authenticator_sync::ProtonSessionService::new(store.clone());
        legacy_session_service
            .store()
            .save_account_binding("legacy-user-42")
            .unwrap();

        let upgraded = LocalAuthenticatorService::open(repo, store.clone(), false)
            .await
            .unwrap();
        assert_ne!(upgraded.vault_id(), service.vault_id());

        let scoped =
            authenticator_sync::ProtonSessionService::for_vault(store, upgraded.vault_id());
        assert_eq!(
            scoped.store().load_account_binding().unwrap().as_deref(),
            Some("legacy-user-42")
        );
        assert!(scoped.restore_saved_session().unwrap().is_none());
    }

    #[derive(Clone, Copy, Debug)]
    struct FailingStore;

    impl SecretStore for FailingStore {
        fn set_secret(&self, _key_id: &str, _secret: &[u8]) -> Result<(), SecretStoreError> {
            Err(SecretStoreError::Keyring("unavailable".to_string()))
        }

        fn get_secret(&self, _key_id: &str) -> Result<Vec<u8>, SecretStoreError> {
            Err(SecretStoreError::NotFound)
        }

        fn delete_secret(&self, _key_id: &str) -> Result<(), SecretStoreError> {
            Ok(())
        }
    }
}
