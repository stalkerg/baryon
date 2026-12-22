// SPDX-License-Identifier: GPL-3.0-only

use authenticator_security::{SecretStore, SecretStoreError};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use proton_auth_native::{
    AppVersionConfiguration, PasswordMode, SessionId, UserId,
    client::ProtonClientOptions,
    secret::{InMemorySessionSecretCache, SessionSecretCache},
    ser::StoredCredentials,
    session::{ProtonAPISession, ProtonKeyFailureKind, proton_key_failure_kind},
};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use thiserror::Error;

const PROTON_SESSION_KEY_ID: &str = "adapter::proton-session::current";
const PROTON_ACCOUNT_BINDING_KEY_ID: &str = "adapter::proton-session::account-binding";
const PROTON_ACCOUNT_KEY_PASSPHRASES_PREFIX: &str =
    "adapter::proton-session::account-key-passphrases::";

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
struct StoredAccountKeyPassphrases {
    version: u8,
    user_id: String,
    passphrases: Vec<Vec<u8>>,
}

impl StoredAccountKeyPassphrases {
    fn new(user_id: &str) -> Self {
        Self {
            version: 1,
            user_id: user_id.to_string(),
            passphrases: Vec::new(),
        }
    }

    fn add_passphrase(&mut self, passphrase: &[u8]) {
        if !self
            .passphrases
            .iter()
            .any(|candidate| candidate.as_slice() == passphrase)
        {
            self.passphrases.push(passphrase.to_vec());
        }
    }
}

struct PersistentSessionSecretCache<S>
where
    S: SecretStore,
{
    secret_store: S,
    user_id: String,
    storage_key_id: String,
    memory: InMemorySessionSecretCache,
}

impl<S> PersistentSessionSecretCache<S>
where
    S: SecretStore,
{
    fn new(secret_store: S, user_id: impl Into<String>, storage_key_id: String) -> Self {
        let user_id = user_id.into();
        Self {
            secret_store,
            user_id,
            storage_key_id,
            memory: InMemorySessionSecretCache::new(),
        }
    }

    fn load_persisted(&self) -> Result<StoredAccountKeyPassphrases, ProtonSessionError> {
        match self.secret_store.get_secret(&self.storage_key_id) {
            Ok(bytes) => {
                let persisted: StoredAccountKeyPassphrases = serde_json::from_slice(&bytes)?;
                if persisted.version == 1 && persisted.user_id == self.user_id {
                    Ok(persisted)
                } else {
                    Ok(StoredAccountKeyPassphrases::new(&self.user_id))
                }
            }
            Err(SecretStoreError::NotFound) => Ok(StoredAccountKeyPassphrases::new(&self.user_id)),
            Err(err) => Err(ProtonSessionError::SecretStore(err)),
        }
    }

    fn save_persisted(
        &self,
        persisted: &StoredAccountKeyPassphrases,
    ) -> Result<(), ProtonSessionError> {
        let bytes = serde_json::to_vec(persisted)?;
        self.secret_store
            .set_secret(&self.storage_key_id, &bytes)
            .map_err(ProtonSessionError::from)
    }

    fn persist_passphrase(&self, passphrase: &[u8]) -> Result<(), ProtonSessionError> {
        let mut persisted = self.load_persisted()?;
        persisted.add_passphrase(passphrase);
        self.save_persisted(&persisted)
    }
}

#[async_trait::async_trait]
impl<S> SessionSecretCache for PersistentSessionSecretCache<S>
where
    S: SecretStore + 'static,
{
    async fn set_account_key_passphrase(
        &self,
        key_id: &str,
        passphrase: &[u8],
    ) -> anyhow::Result<()> {
        self.memory
            .set_account_key_passphrase(key_id, passphrase)
            .await?;
        self.persist_passphrase(passphrase)?;
        Ok(())
    }

    async fn try_get_account_key_passphrase(
        &self,
        key_id: &str,
    ) -> anyhow::Result<Option<Vec<u8>>> {
        self.memory.try_get_account_key_passphrase(key_id).await
    }

    async fn try_get_all_account_key_passphrases(&self) -> anyhow::Result<Vec<Vec<u8>>> {
        let mut passphrases = self.memory.try_get_all_account_key_passphrases().await?;
        for passphrase in self.load_persisted()?.passphrases {
            if !passphrases.iter().any(|candidate| candidate == &passphrase) {
                passphrases.push(passphrase);
            }
        }
        Ok(passphrases)
    }

    async fn set_fallback_account_key_passphrase(&self, passphrase: &[u8]) -> anyhow::Result<()> {
        self.memory
            .set_fallback_account_key_passphrase(passphrase)
            .await
    }

    async fn try_get_fallback_account_key_passphrase(&self) -> anyhow::Result<Option<Vec<u8>>> {
        self.memory.try_get_fallback_account_key_passphrase().await
    }

    async fn clear_fallback_account_key_passphrase(&self) -> anyhow::Result<()> {
        self.memory.clear_fallback_account_key_passphrase().await
    }
}

fn account_key_passphrases_key_id(vault_id: Option<&str>, user_id: &str) -> String {
    let encoded_user = URL_SAFE_NO_PAD.encode(user_id);
    match vault_id {
        Some(vault_id) => format!(
            "adapter::proton-session::vault::{vault_id}::account-key-passphrases::{encoded_user}"
        ),
        None => format!("{PROTON_ACCOUNT_KEY_PASSPHRASES_PREFIX}{encoded_user}"),
    }
}

#[derive(Debug, Error)]
pub enum ProtonSessionError {
    #[error("secret store error: {0}")]
    SecretStore(#[from] SecretStoreError),
    #[error("session serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error(
        "signed in to a different Proton account; use the account previously connected to sync"
    )]
    UnexpectedUserId { expected: String, actual: String },
    #[error("proton session error: {0}")]
    Proton(#[from] anyhow::Error),
}

impl ProtonSessionError {
    pub fn proton_key_failure_kind(&self) -> Option<ProtonKeyFailureKind> {
        match self {
            Self::Proton(error) => proton_key_failure_kind(error),
            _ => None,
        }
    }
}

fn ensure_expected_user_id(
    actual_user_id: &str,
    expected_user_id: Option<&str>,
) -> Result<(), ProtonSessionError> {
    let Some(expected) = expected_user_id else {
        return Ok(());
    };
    if actual_user_id == expected {
        return Ok(());
    }

    Err(ProtonSessionError::UnexpectedUserId {
        expected: expected.to_string(),
        actual: actual_user_id.to_string(),
    })
}

#[derive(Clone)]
pub struct ProtonSessionStore<S>
where
    S: SecretStore,
{
    secret_store: S,
    vault_id: Option<String>,
    credential_lock: Arc<Mutex<()>>,
}

impl<S> ProtonSessionStore<S>
where
    S: SecretStore,
{
    /// Copies a legacy unscoped account binding into a vault-scoped binding when an existing
    /// pre-`vaultId` database upgrades, without migrating session credentials.
    pub fn migrate_legacy_account_binding(
        secret_store: &S,
        vault_id: &str,
    ) -> Result<bool, ProtonSessionError> {
        let bytes = match secret_store.get_secret(PROTON_ACCOUNT_BINDING_KEY_ID) {
            Ok(bytes) => bytes,
            Err(SecretStoreError::NotFound) => return Ok(false),
            Err(err) => return Err(ProtonSessionError::SecretStore(err)),
        };
        let scoped_key_id = format!("adapter::proton-session::vault::{vault_id}::account-binding");
        secret_store
            .set_secret(&scoped_key_id, &bytes)
            .map_err(ProtonSessionError::from)?;
        Ok(true)
    }
}

impl<S> ProtonSessionStore<S>
where
    S: SecretStore + Clone,
{
    pub fn new(secret_store: S) -> Self {
        Self {
            secret_store,
            vault_id: None,
            credential_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn for_vault(secret_store: S, vault_id: impl Into<String>) -> Self {
        Self {
            secret_store,
            vault_id: Some(vault_id.into()),
            credential_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn with_vault_id(&self, vault_id: impl Into<String>) -> Self {
        Self {
            secret_store: self.secret_store.clone(),
            vault_id: Some(vault_id.into()),
            credential_lock: self.credential_lock.clone(),
        }
    }

    fn session_key_id(&self) -> String {
        match self.vault_id.as_deref() {
            Some(vault_id) => format!("adapter::proton-session::vault::{vault_id}::current"),
            None => PROTON_SESSION_KEY_ID.to_string(),
        }
    }

    fn account_binding_key_id(&self) -> String {
        match self.vault_id.as_deref() {
            Some(vault_id) => {
                format!("adapter::proton-session::vault::{vault_id}::account-binding")
            }
            None => PROTON_ACCOUNT_BINDING_KEY_ID.to_string(),
        }
    }

    fn account_key_passphrases_key_id(&self, user_id: &str) -> String {
        account_key_passphrases_key_id(self.vault_id.as_deref(), user_id)
    }

    pub fn save_credentials(
        &self,
        credentials: &StoredCredentials,
    ) -> Result<(), ProtonSessionError> {
        let _guard = self
            .credential_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.save_credentials_unlocked(credentials)
    }

    fn save_credentials_unlocked(
        &self,
        credentials: &StoredCredentials,
    ) -> Result<(), ProtonSessionError> {
        let bytes = serde_json::to_vec(credentials)?;
        let key_id = self.session_key_id();
        self.secret_store
            .set_secret(&key_id, &bytes)
            .map_err(ProtonSessionError::from)
    }

    pub fn load_credentials(&self) -> Result<Option<StoredCredentials>, ProtonSessionError> {
        let _guard = self
            .credential_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.load_credentials_unlocked()
    }

    fn load_credentials_unlocked(&self) -> Result<Option<StoredCredentials>, ProtonSessionError> {
        let key_id = self.session_key_id();
        match self.secret_store.get_secret(&key_id) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(SecretStoreError::NotFound) => Ok(None),
            Err(err) => Err(ProtonSessionError::SecretStore(err)),
        }
    }

    fn save_refreshed_tokens(
        &self,
        expected_session_id: &str,
        access_token: String,
        refresh_token: String,
    ) -> Result<bool, ProtonSessionError> {
        let _guard = self
            .credential_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(current) = self.load_credentials_unlocked()? else {
            return Ok(false);
        };
        if current.session_id() != expected_session_id {
            return Ok(false);
        }

        self.save_credentials_unlocked(&StoredCredentials::new(
            current.session_id().to_string(),
            current.username().to_string(),
            current.user_id().to_string(),
            access_token,
            refresh_token,
            current.scopes().to_vec(),
            current.is_waiting_for_second_factor_code(),
            current.password_mode(),
        ))?;
        Ok(true)
    }

    pub fn save_account_binding(&self, user_id: &str) -> Result<(), ProtonSessionError> {
        let bytes = serde_json::to_vec(user_id)?;
        let key_id = self.account_binding_key_id();
        self.secret_store
            .set_secret(&key_id, &bytes)
            .map_err(ProtonSessionError::from)
    }

    pub fn load_account_binding(&self) -> Result<Option<String>, ProtonSessionError> {
        let key_id = self.account_binding_key_id();
        match self.secret_store.get_secret(&key_id) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(SecretStoreError::NotFound) => Ok(None),
            Err(err) => Err(ProtonSessionError::SecretStore(err)),
        }
    }

    pub fn delete_account_binding(&self) -> Result<(), ProtonSessionError> {
        let key_id = self.account_binding_key_id();
        match self.secret_store.delete_secret(&key_id) {
            Ok(()) | Err(SecretStoreError::NotFound) => Ok(()),
            Err(err) => Err(ProtonSessionError::SecretStore(err)),
        }
    }

    pub fn save_account_key_passphrases(
        &self,
        user_id: &str,
        passphrases: &[Vec<u8>],
    ) -> Result<(), ProtonSessionError> {
        if passphrases.is_empty() {
            return Ok(());
        }

        let cache = PersistentSessionSecretCache::new(
            self.secret_store.clone(),
            user_id,
            self.account_key_passphrases_key_id(user_id),
        );
        let mut persisted = cache.load_persisted()?;
        for passphrase in passphrases {
            persisted.add_passphrase(passphrase);
        }
        cache.save_persisted(&persisted)
    }

    pub fn delete_account_key_passphrases(&self, user_id: &str) -> Result<(), ProtonSessionError> {
        let key_id = self.account_key_passphrases_key_id(user_id);
        match self.secret_store.delete_secret(&key_id) {
            Ok(()) | Err(SecretStoreError::NotFound) => Ok(()),
            Err(err) => Err(ProtonSessionError::SecretStore(err)),
        }
    }

    pub fn delete_credentials(&self) -> Result<(), ProtonSessionError> {
        let _guard = self
            .credential_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let key_id = self.session_key_id();
        match self.secret_store.delete_secret(&key_id) {
            Ok(()) | Err(SecretStoreError::NotFound) => Ok(()),
            Err(err) => Err(ProtonSessionError::SecretStore(err)),
        }
    }
}

#[derive(Clone)]
pub struct ProtonSessionService<S>
where
    S: SecretStore + Clone + 'static,
{
    store: ProtonSessionStore<S>,
    app_version: AppVersionConfiguration,
}

impl<S> ProtonSessionService<S>
where
    S: SecretStore + Clone + 'static,
{
    pub fn new(secret_store: S) -> Self {
        Self {
            store: ProtonSessionStore::new(secret_store),
            app_version: AppVersionConfiguration::new("baryon", 0, 1, 0),
        }
    }

    pub fn for_vault(secret_store: S, vault_id: impl Into<String>) -> Self {
        Self {
            store: ProtonSessionStore::for_vault(secret_store, vault_id),
            app_version: AppVersionConfiguration::new("baryon", 0, 1, 0),
        }
    }

    pub fn with_vault_id(&self, vault_id: impl Into<String>) -> Self {
        Self {
            store: self.store.with_vault_id(vault_id),
            app_version: self.app_version.clone(),
        }
    }

    pub fn store(&self) -> &ProtonSessionStore<S> {
        &self.store
    }

    pub fn restore_saved_session(&self) -> Result<Option<ProtonAPISession>, ProtonSessionError> {
        let Some(credentials) = self.store.load_credentials()? else {
            return Ok(None);
        };
        self.bind_account(credentials.user_id())?;
        let session_secret_cache = Arc::new(PersistentSessionSecretCache::new(
            self.store.secret_store.clone(),
            credentials.user_id().to_string(),
            self.store
                .account_key_passphrases_key_id(credentials.user_id()),
        ));
        let session = ProtonAPISession::resume_with_options(
            SessionId::new(credentials.session_id().to_string()),
            credentials.username(),
            UserId::new(credentials.user_id().to_string()),
            credentials.access_token().to_string(),
            credentials.refresh_token().to_string(),
            credentials.scopes().to_vec(),
            credentials.is_waiting_for_second_factor_code(),
            credentials.password_mode(),
            self.app_version.clone(),
            session_secret_cache,
            ProtonClientOptions::default(),
        );
        self.persist_session_tokens_on_refresh(
            session.session_id.raw().clone(),
            session.token_credential.subscribe_tokens_refreshed(),
        );
        Ok(Some(session))
    }

    pub async fn begin_login(
        &self,
        username: String,
        password: &str,
    ) -> Result<ProtonLoginOutcome, ProtonSessionError> {
        let expected_user_id = self.store.load_account_binding()?;
        let session = ProtonAPISession::begin(
            username,
            password,
            self.app_version.clone(),
            ProtonClientOptions::default(),
        )
        .await?;

        ensure_expected_user_id(session.user_id.raw(), expected_user_id.as_deref())?;

        if session.is_waiting_for_second_factor_code {
            Ok(ProtonLoginOutcome::NeedsSecondFactor {
                pending: PendingSecondFactorSession {
                    session,
                    password: password.to_string(),
                },
            })
        } else {
            self.save_authenticated_session(&session).await?;
            Ok(ProtonLoginOutcome::Ready { session })
        }
    }

    pub async fn complete_second_factor(
        &self,
        pending: &mut PendingSecondFactorSession,
        code: String,
    ) -> Result<ProtonAPISession, ProtonSessionError> {
        pending.session.apply_second_factor_code(code).await?;
        if matches!(pending.session.password_mode, PasswordMode::Single) {
            pending
                .session
                .apply_data_password_with_locked_scope(&pending.password)
                .await?;
        }
        self.save_authenticated_session(&pending.session).await?;
        Ok(pending.session.clone())
    }

    pub async fn unlock_account_keys(
        &self,
        session: &mut ProtonAPISession,
        password: &str,
    ) -> Result<(), ProtonSessionError> {
        session.unlock_user_keys_with_password(password).await?;
        self.save_authenticated_session(session).await?;
        Ok(())
    }

    pub async fn save_authenticated_session(
        &self,
        session: &ProtonAPISession,
    ) -> Result<(), ProtonSessionError> {
        self.bind_account(session.user_id.raw())?;
        self.store.save_account_key_passphrases(
            session.user_id.raw(),
            &session.account_key_passphrases().await?,
        )?;
        let refreshed = session.token_credential.subscribe_tokens_refreshed();
        self.save_latest_session_credentials(session).await?;
        self.persist_session_tokens_on_refresh(session.session_id.raw().clone(), refreshed);
        Ok(())
    }

    /// Removes expired access credentials while retaining the account binding and
    /// key cache needed after signing back in to the same Proton account.
    pub fn forget_expired_session(&self) -> Result<(), ProtonSessionError> {
        if let Some(credentials) = self.store.load_credentials()? {
            self.bind_account(credentials.user_id())?;
        }
        self.store.delete_credentials()
    }

    pub fn sign_out(&self) -> Result<(), ProtonSessionError> {
        let credentials = self.store.load_credentials()?;
        let account_binding = self.store.load_account_binding()?;
        self.store.delete_credentials()?;
        let credential_user_id = credentials
            .as_ref()
            .map(|credentials| credentials.user_id().to_string());
        if let Some(user_id) = credential_user_id.as_deref() {
            self.store.delete_account_key_passphrases(user_id)?;
        }
        if account_binding.as_deref() != credential_user_id.as_deref()
            && let Some(user_id) = account_binding.as_deref()
        {
            self.store.delete_account_key_passphrases(user_id)?;
        }
        self.store.delete_account_binding()?;
        Ok(())
    }

    fn bind_account(&self, user_id: &str) -> Result<(), ProtonSessionError> {
        let expected_user_id = self.store.load_account_binding()?;
        ensure_expected_user_id(user_id, expected_user_id.as_deref())?;
        if expected_user_id.is_none() {
            self.store.save_account_binding(user_id)?;
        }
        Ok(())
    }

    async fn save_latest_session_credentials(
        &self,
        session: &ProtonAPISession,
    ) -> Result<(), ProtonSessionError> {
        loop {
            let credentials = session.to_stored_credentials().await?;
            let saved_tokens = (
                credentials.access_token().to_string(),
                credentials.refresh_token().to_string(),
            );
            self.store.save_credentials(&credentials)?;
            if session.token_credential.get_tokens().await == saved_tokens {
                return Ok(());
            }
        }
    }

    fn persist_session_tokens_on_refresh(
        &self,
        session_id: String,
        mut refreshed: tokio::sync::broadcast::Receiver<(String, String)>,
    ) {
        let store = self.store.clone();

        tokio::spawn(async move {
            loop {
                let (access_token, refresh_token) = match refreshed.recv().await {
                    Ok(tokens) => tokens,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                        tracing::warn!(
                            session_id,
                            skipped,
                            "Proton token persistence listener lagged behind refresh events"
                        );
                        continue;
                    }
                };

                match store.save_refreshed_tokens(&session_id, access_token, refresh_token) {
                    Ok(true) => {}
                    Ok(false) => {
                        tracing::debug!(
                            session_id,
                            "stopping token persistence for a removed or superseded Proton session"
                        );
                        break;
                    }
                    Err(error) => {
                        tracing::error!(
                            session_id,
                            %error,
                            "failed to persist refreshed Proton session tokens"
                        );
                    }
                }
            }
        });
    }
}

pub enum ProtonLoginOutcome {
    Ready { session: ProtonAPISession },
    NeedsSecondFactor { pending: PendingSecondFactorSession },
}

pub struct PendingSecondFactorSession {
    session: ProtonAPISession,
    password: String,
}

impl PendingSecondFactorSession {
    pub fn second_factor_was_accepted(&self) -> bool {
        !self.session.is_waiting_for_second_factor_code
    }

    pub fn into_session(self) -> ProtonAPISession {
        self.session
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use authenticator_security::{MemorySecretStore, SecretStore};
    use proton_auth_native::PasswordMode;

    fn credentials() -> StoredCredentials {
        StoredCredentials::new(
            "session-id".to_string(),
            "alice@example.test".to_string(),
            "user-id".to_string(),
            "access-token".to_string(),
            "refresh-token".to_string(),
            vec!["full".to_string()],
            false,
            PasswordMode::Single,
        )
    }

    fn resumed_session(user_id: &str, waiting: bool) -> ProtonAPISession {
        ProtonAPISession::resume_with_options(
            SessionId::new("pending-session".to_string()),
            "alice@example.test",
            UserId::new(user_id.to_string()),
            "access-token".to_string(),
            "refresh-token".to_string(),
            vec!["full".to_string()],
            waiting,
            PasswordMode::Single,
            AppVersionConfiguration::new("baryon-test", 0, 1, 0),
            Arc::new(InMemorySessionSecretCache::new()),
            ProtonClientOptions::default(),
        )
    }

    fn pending_second_factor(waiting: bool) -> PendingSecondFactorSession {
        PendingSecondFactorSession {
            session: resumed_session("user-id", waiting),
            password: "password".to_string(),
        }
    }

    #[test]
    fn session_store_round_trips_credentials_through_secret_store() {
        let store = ProtonSessionStore::new(MemorySecretStore::default());
        let credentials = credentials();

        store.save_credentials(&credentials).unwrap();
        let loaded = store.load_credentials().unwrap().unwrap();

        assert_eq!(loaded.session_id(), credentials.session_id());
        assert_eq!(loaded.username(), credentials.username());
        assert_eq!(loaded.access_token(), credentials.access_token());
        assert_eq!(loaded.refresh_token(), credentials.refresh_token());
    }

    #[test]
    fn pending_session_tracks_whether_two_factor_was_accepted() {
        assert!(!pending_second_factor(true).second_factor_was_accepted());

        let pending = pending_second_factor(false);
        assert!(pending.second_factor_was_accepted());
        assert!(!pending.into_session().is_waiting_for_second_factor_code);
    }

    #[test]
    fn login_account_guard_accepts_initial_login_and_same_user() {
        ensure_expected_user_id("user-id", None).unwrap();
        ensure_expected_user_id("user-id", Some("user-id")).unwrap();
    }

    #[test]
    fn login_account_guard_rejects_different_user() {
        let error = ensure_expected_user_id("other-user-id", Some("expected-user-id")).unwrap_err();

        assert!(matches!(
            error,
            ProtonSessionError::UnexpectedUserId {
                expected,
                actual
            } if expected == "expected-user-id" && actual == "other-user-id"
        ));
    }

    #[test]
    fn account_binding_survives_reauthentication_and_rejects_account_switch() {
        let service = ProtonSessionService::new(MemorySecretStore::default());

        service.bind_account("user-id").unwrap();
        service.bind_account("user-id").unwrap();
        let error = service.bind_account("other-user-id").unwrap_err();

        assert!(matches!(error, ProtonSessionError::UnexpectedUserId { .. }));
        assert_eq!(
            service.store.load_account_binding().unwrap().as_deref(),
            Some("user-id")
        );
    }

    #[test]
    fn session_store_missing_and_delete_are_safe() {
        let store = ProtonSessionStore::new(MemorySecretStore::default());

        assert!(store.load_credentials().unwrap().is_none());
        store.delete_credentials().unwrap();
        store.save_credentials(&credentials()).unwrap();
        assert!(store.load_credentials().unwrap().is_some());
        store.delete_credentials().unwrap();
        assert!(store.load_credentials().unwrap().is_none());
    }

    #[tokio::test]
    async fn persistent_session_secret_cache_restores_passphrases_from_secret_store() {
        let secret_store = MemorySecretStore::default();
        let cache = PersistentSessionSecretCache::new(
            secret_store.clone(),
            "user-id",
            account_key_passphrases_key_id(None, "user-id"),
        );

        cache
            .set_account_key_passphrase("salt-id", b"derived-key-password")
            .await
            .unwrap();

        let restored = PersistentSessionSecretCache::new(
            secret_store,
            "user-id",
            account_key_passphrases_key_id(None, "user-id"),
        );
        assert_eq!(
            restored
                .try_get_all_account_key_passphrases()
                .await
                .unwrap(),
            vec![b"derived-key-password".to_vec()]
        );
        assert!(
            restored
                .try_get_fallback_account_key_passphrase()
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn restore_saved_session_hydrates_key_passphrase_cache() {
        let secret_store = MemorySecretStore::default();
        let service = ProtonSessionService::new(secret_store);
        service.store.save_credentials(&credentials()).unwrap();
        service
            .store
            .save_account_key_passphrases("user-id", &[b"persisted-passphrase".to_vec()])
            .unwrap();

        let session = service.restore_saved_session().unwrap().unwrap();

        assert_eq!(
            session.account_key_passphrases().await.unwrap(),
            vec![b"persisted-passphrase".to_vec()]
        );
        assert_eq!(
            service.store.load_account_binding().unwrap().as_deref(),
            Some("user-id")
        );
    }

    #[test]
    fn restore_saved_session_rejects_different_bound_account() {
        let service = ProtonSessionService::new(MemorySecretStore::default());
        service.store.save_credentials(&credentials()).unwrap();
        service.store.save_account_binding("other-user-id").unwrap();

        let error = match service.restore_saved_session() {
            Err(error) => error,
            Ok(_) => panic!("session for a different bound account was restored"),
        };

        assert!(matches!(
            error,
            ProtonSessionError::UnexpectedUserId {
                expected,
                actual
            } if expected == "other-user-id" && actual == "user-id"
        ));
    }

    #[test]
    fn proton_sign_out_deletes_session_and_key_passphrases() {
        let secret_store = MemorySecretStore::default();
        let service = ProtonSessionService::new(secret_store.clone());
        service.store.save_credentials(&credentials()).unwrap();
        service.store.save_account_binding("user-id").unwrap();
        service
            .store
            .save_account_key_passphrases("user-id", &[b"persisted-passphrase".to_vec()])
            .unwrap();

        service.sign_out().unwrap();

        assert!(matches!(
            secret_store.get_secret(PROTON_SESSION_KEY_ID),
            Err(SecretStoreError::NotFound)
        ));
        assert!(matches!(
            secret_store.get_secret(&account_key_passphrases_key_id(None, "user-id")),
            Err(SecretStoreError::NotFound)
        ));
        assert!(matches!(
            secret_store.get_secret(PROTON_ACCOUNT_BINDING_KEY_ID),
            Err(SecretStoreError::NotFound)
        ));
    }

    #[test]
    fn forgetting_expired_session_preserves_account_key_passphrases() {
        let secret_store = MemorySecretStore::default();
        let service = ProtonSessionService::new(secret_store.clone());
        service.store.save_credentials(&credentials()).unwrap();
        service
            .store
            .save_account_key_passphrases("user-id", &[b"persisted-passphrase".to_vec()])
            .unwrap();

        service.forget_expired_session().unwrap();

        assert!(matches!(
            secret_store.get_secret(PROTON_SESSION_KEY_ID),
            Err(SecretStoreError::NotFound)
        ));
        assert!(
            secret_store
                .get_secret(&account_key_passphrases_key_id(None, "user-id"))
                .is_ok()
        );
        assert_eq!(
            service.store.load_account_binding().unwrap().as_deref(),
            Some("user-id")
        );
    }

    #[test]
    fn refreshed_credentials_preserve_latest_saved_scope_state() {
        let store = ProtonSessionStore::new(MemorySecretStore::default());
        let latest = StoredCredentials::new(
            "session-id".to_string(),
            "alice@example.test".to_string(),
            "user-id".to_string(),
            "old-access".to_string(),
            "old-refresh".to_string(),
            vec!["full".to_string(), "locked".to_string()],
            false,
            PasswordMode::Single,
        );
        store.save_credentials(&latest).unwrap();

        assert!(
            store
                .save_refreshed_tokens(
                    "session-id",
                    "new-access".to_string(),
                    "new-refresh".to_string(),
                )
                .unwrap()
        );
        let refreshed = store.load_credentials().unwrap().unwrap();

        assert_eq!(refreshed.access_token(), "new-access");
        assert_eq!(refreshed.refresh_token(), "new-refresh");
        assert_eq!(
            refreshed.scopes(),
            &["full".to_string(), "locked".to_string()]
        );
    }

    #[test]
    fn stale_refresh_does_not_overwrite_a_different_saved_session() {
        let store = ProtonSessionStore::new(MemorySecretStore::default());
        let different = StoredCredentials::new(
            "other-session".to_string(),
            "alice@example.test".to_string(),
            "user-id".to_string(),
            "old-access".to_string(),
            "old-refresh".to_string(),
            vec!["locked".to_string()],
            false,
            PasswordMode::Single,
        );
        store.save_credentials(&different).unwrap();

        assert!(
            !store
                .save_refreshed_tokens(
                    "session-id",
                    "new-access".to_string(),
                    "new-refresh".to_string(),
                )
                .unwrap()
        );
        let persisted = store.load_credentials().unwrap().unwrap();

        assert_eq!(persisted.session_id(), "other-session");
        assert_eq!(persisted.access_token(), "old-access");
        assert_eq!(persisted.scopes(), &["locked".to_string()]);
    }

    #[test]
    fn stale_refresh_does_not_restore_deleted_credentials() {
        let store = ProtonSessionStore::new(MemorySecretStore::default());

        assert!(
            !store
                .save_refreshed_tokens(
                    "session-id",
                    "new-access".to_string(),
                    "new-refresh".to_string(),
                )
                .unwrap()
        );
        assert!(store.load_credentials().unwrap().is_none());
    }

    #[test]
    fn vault_scoped_stores_isolate_credentials_and_signout_on_shared_keyring() {
        let shared_keyring = MemorySecretStore::default();
        let vault_a = ProtonSessionService::for_vault(shared_keyring.clone(), "vault-a");
        let vault_b = ProtonSessionService::for_vault(shared_keyring, "vault-b");

        let creds = StoredCredentials::new(
            "session-a".to_string(),
            "alice@example.test".to_string(),
            "user-a".to_string(),
            "access-a".to_string(),
            "refresh-a".to_string(),
            vec!["full".to_string()],
            false,
            PasswordMode::Single,
        );
        vault_a.store().save_credentials(&creds).unwrap();
        vault_a.store().save_account_binding("user-a").unwrap();
        vault_a
            .store()
            .save_account_key_passphrases("user-a", &[b"pass-a".to_vec()])
            .unwrap();

        assert!(vault_b.restore_saved_session().unwrap().is_none());
        assert!(vault_b.store().load_account_binding().unwrap().is_none());

        vault_b.sign_out().unwrap();
        assert_eq!(vault_a.store().load_credentials().unwrap(), Some(creds));
        assert_eq!(
            vault_a.store().load_account_binding().unwrap().as_deref(),
            Some("user-a")
        );
    }

    #[test]
    fn sign_out_propagates_keyring_delete_failure() {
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

        let service =
            ProtonSessionService::for_vault(DeleteFailingStore(MemorySecretStore::default()), "v1");
        let creds = StoredCredentials::new(
            "session-1".to_string(),
            "alice@example.test".to_string(),
            "user-1".to_string(),
            "access".to_string(),
            "refresh".to_string(),
            vec!["full".to_string()],
            false,
            PasswordMode::Single,
        );
        service.store().save_credentials(&creds).unwrap();

        let err = service
            .sign_out()
            .expect_err("keyring deletion error must fail sign-out");
        assert!(matches!(err, ProtonSessionError::SecretStore(_)));
    }
}
