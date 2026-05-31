// SPDX-License-Identifier: GPL-3.0-only

use authenticator_domain::{AuthenticatorItem, GeneratedCode, ItemUpdate, NewItem, generate_codes};
use authenticator_import::{
    ImportProvider, ImportSummary, export_items, export_items_with_password, import_items,
};
use authenticator_security::{
    OfflineVerifier, PasswordKdf, PasswordVerifier, SecretStore, StorageKey, StorageKeyRef,
    StorageKeySource,
};
use authenticator_storage::{ItemRepository, LibsqlItemRepository, StorageError};
use thiserror::Error;
use uuid::Uuid;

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
    SecretStore(#[from] authenticator_security::keyring_store::SecretStoreError),
    #[error("domain error: {0}")]
    Domain(#[from] authenticator_domain::DomainError),
    #[error("storage key has invalid length: {0}")]
    InvalidStorageKey(#[from] authenticator_security::storage_key::StorageKeyError),
    #[error("storage key ref is missing adapter key id")]
    MissingAdapterKeyId,
    #[error("fallback storage key ref is missing unsafe key bytes")]
    MissingUnsafeKey,
    #[error("service is not unlocked")]
    NotUnlocked,
    #[error("service is not waiting for fallback consent")]
    NotWaitingForFallbackConsent,
    #[error("password error: {0}")]
    Password(#[from] authenticator_security::password::PasswordError),
    #[error("storage key ref does not contain a password verifier")]
    MissingPasswordVerifier,
    #[error("import/export error: {0}")]
    ImportExport(#[from] authenticator_import::ImportError),
    #[error("maximum unlock attempts reached; local app data was reset")]
    TooManyFailedUnlockAttempts,
}

pub struct LocalAuthenticatorService<S>
where
    S: SecretStore,
{
    repository: LibsqlItemRepository,
    secret_store: S,
    storage_key: Option<StorageKey>,
    startup_status: StartupStatus,
    password_verifier: PasswordVerifier,
    failed_unlock_attempts: u8,
    max_failed_unlock_attempts: u8,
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
        let mut service = Self {
            repository,
            secret_store,
            storage_key: None,
            startup_status: StartupStatus::Ready,
            password_verifier: PasswordVerifier::new(password_kdf),
            failed_unlock_attempts: 0,
            max_failed_unlock_attempts: 5,
        };
        service.resolve_storage_key(allow_fallback_creation).await?;
        Ok(service)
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

    pub fn repository(&self) -> &LibsqlItemRepository {
        &self.repository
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
        let old_key = self.storage_key()?.clone();
        let (new_key, verifier) = self.password_verifier.create(password)?;
        let key_ref = StorageKeyRef::new_password(verifier.salt, verifier.encrypted_payload);
        self.repository
            .rotate_storage_key(&old_key, &new_key, &key_ref)
            .await?;
        self.storage_key = Some(new_key);
        self.startup_status = StartupStatus::Ready;
        self.failed_unlock_attempts = 0;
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
                self.failed_unlock_attempts = 0;
                Ok(())
            }
            Err(err) => {
                self.failed_unlock_attempts = self.failed_unlock_attempts.saturating_add(1);
                if self.failed_unlock_attempts >= self.max_failed_unlock_attempts {
                    self.reset_local_data().await?;
                    Err(AppError::TooManyFailedUnlockAttempts)
                } else {
                    Err(AppError::Password(err))
                }
            }
        }
    }

    pub async fn reset_local_data(&mut self) -> Result<(), AppError> {
        if let Ok(key_ref) = self.repository.get_storage_key_ref().await {
            self.delete_keyring_secret_if_needed(&key_ref)?;
        }
        self.repository.reset_local_data().await?;
        self.storage_key = None;
        self.startup_status = StartupStatus::Ready;
        self.failed_unlock_attempts = 0;
        self.create_first_run_key(false).await?;
        Ok(())
    }

    pub async fn add_item(&self, item: NewItem) -> Result<AuthenticatorItem, AppError> {
        let key = self.storage_key()?;
        let order = self
            .repository
            .max_order()
            .await?
            .map_or(0.0, |max| max + 1.0);
        let item = item.into_item(order)?;
        self.repository.upsert_item(&item, key).await?;
        Ok(item)
    }

    pub async fn update_item(
        &self,
        id: &str,
        update: ItemUpdate,
    ) -> Result<AuthenticatorItem, AppError> {
        let key = self.storage_key()?;
        let mut item = self.repository.get_item(id, key).await?;
        update.apply_to(&mut item)?;
        self.repository.upsert_item(&item, key).await?;
        Ok(item)
    }

    pub async fn delete_item(&self, id: &str) -> Result<(), AppError> {
        self.storage_key()?;
        self.repository.delete_item(id).await?;
        Ok(())
    }

    pub async fn reorder_items(&self, ordered_ids: &[String]) -> Result<(), AppError> {
        self.storage_key()?;
        self.repository.reorder_items(ordered_ids).await?;
        Ok(())
    }

    pub async fn list_items(&self) -> Result<Vec<AuthenticatorItem>, AppError> {
        let key = self.storage_key()?;
        Ok(self.repository.list_items(key).await?)
    }

    pub async fn search_items(&self, query: &str) -> Result<Vec<AuthenticatorItem>, AppError> {
        let key = self.storage_key()?;
        Ok(self.repository.search_items(query, key).await?)
    }

    pub async fn import_from_bytes(
        &self,
        provider: ImportProvider,
        bytes: &[u8],
        password: Option<&str>,
    ) -> Result<ImportSummary, AppError> {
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
            self.repository.upsert_item(item, key).await?;
        }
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

    pub fn generate_codes_for_items(
        &self,
        items: &[AuthenticatorItem],
        unix_time: u64,
    ) -> Result<Vec<GeneratedCode>, AppError> {
        self.storage_key()?;
        Ok(generate_codes(items, unix_time)?)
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
                self.repository
                    .put_storage_key_ref(&StorageKeyRef::new_keyring(key_id))
                    .await?;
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

    fn delete_keyring_secret_if_needed(&self, key_ref: &StorageKeyRef) -> Result<(), AppError> {
        if key_ref.source != StorageKeySource::Keyring {
            return Ok(());
        }
        let key_id = key_ref
            .adapter_key_id
            .as_ref()
            .ok_or(AppError::MissingAdapterKeyId)?;
        match self.secret_store.delete_secret(key_id) {
            Ok(()) | Err(authenticator_security::keyring_store::SecretStoreError::NotFound) => {
                Ok(())
            }
            Err(err) => Err(AppError::SecretStore(err)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use authenticator_domain::{EntryType, OtpAlgorithm};
    use authenticator_security::MemorySecretStore;
    use authenticator_security::keyring_store::{SecretStore, SecretStoreError};

    fn new_item(name: &str) -> NewItem {
        NewItem {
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
