// SPDX-License-Identifier: GPL-3.0-only

use authenticator_security::{SecretStore, keyring_store::SecretStoreError};
use proton_auth_native::{
    AppVersionConfiguration, PasswordMode, client::ProtonClientOptions, ser::StoredCredentials,
    session::ProtonAPISession,
};
use thiserror::Error;

const PROTON_SESSION_KEY_ID: &str = "adapter::proton-session::current";

#[derive(Debug, Error)]
pub enum ProtonSessionError {
    #[error("secret store error: {0}")]
    SecretStore(#[from] SecretStoreError),
    #[error("session serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("proton session error: {0}")]
    Proton(#[from] anyhow::Error),
}

#[derive(Clone)]
pub struct ProtonSessionStore<S>
where
    S: SecretStore,
{
    secret_store: S,
}

impl<S> ProtonSessionStore<S>
where
    S: SecretStore,
{
    pub fn new(secret_store: S) -> Self {
        Self { secret_store }
    }

    pub fn save_credentials(
        &self,
        credentials: &StoredCredentials,
    ) -> Result<(), ProtonSessionError> {
        let bytes = serde_json::to_vec(credentials)?;
        self.secret_store
            .set_secret(PROTON_SESSION_KEY_ID, &bytes)
            .map_err(ProtonSessionError::from)
    }

    pub fn load_credentials(&self) -> Result<Option<StoredCredentials>, ProtonSessionError> {
        match self.secret_store.get_secret(PROTON_SESSION_KEY_ID) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(SecretStoreError::NotFound) => Ok(None),
            Err(err) => Err(ProtonSessionError::SecretStore(err)),
        }
    }

    pub fn delete_credentials(&self) -> Result<(), ProtonSessionError> {
        match self.secret_store.delete_secret(PROTON_SESSION_KEY_ID) {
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

    pub fn store(&self) -> &ProtonSessionStore<S> {
        &self.store
    }

    pub fn restore_saved_session(&self) -> Result<Option<ProtonAPISession>, ProtonSessionError> {
        let Some(credentials) = self.store.load_credentials()? else {
            return Ok(None);
        };
        let session = ProtonAPISession::from_stored_credentials(
            credentials,
            self.app_version.clone(),
            ProtonClientOptions::default(),
        );
        self.persist_session_tokens_on_refresh(&session);
        Ok(Some(session))
    }

    pub async fn begin_login(
        &self,
        username: String,
        password: &str,
    ) -> Result<ProtonLoginOutcome, ProtonSessionError> {
        let session = ProtonAPISession::begin(
            username,
            password,
            self.app_version.clone(),
            ProtonClientOptions::default(),
        )
        .await?;

        if session.is_waiting_for_second_factor_code {
            Ok(ProtonLoginOutcome::NeedsSecondFactor {
                pending: PendingSecondFactorSession {
                    session,
                    password: password.to_string(),
                },
            })
        } else {
            self.save_authenticated_session(&session)?;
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
        self.save_authenticated_session(&pending.session)?;
        Ok(pending.session.clone())
    }

    pub async fn unlock_account_keys(
        &self,
        session: &mut ProtonAPISession,
        password: &str,
    ) -> Result<(), ProtonSessionError> {
        session.unlock_user_keys_with_password(password).await?;
        self.save_authenticated_session(session)?;
        Ok(())
    }

    pub fn save_authenticated_session(
        &self,
        session: &ProtonAPISession,
    ) -> Result<(), ProtonSessionError> {
        self.store
            .save_credentials(&session.to_stored_credentials())?;
        self.persist_session_tokens_on_refresh(session);
        Ok(())
    }

    pub fn sign_out(&self) -> Result<(), ProtonSessionError> {
        self.store.delete_credentials()
    }

    fn persist_session_tokens_on_refresh(&self, session: &ProtonAPISession) {
        let mut refreshed = session.token_credential.subscribe_tokens_refreshed();
        let store = self.store.clone();
        let session_id = session.session_id.raw().clone();
        let username = session.username.clone();
        let user_id = session.user_id.raw().clone();
        let scopes = session.scopes.clone();
        let is_waiting_for_second_factor_code = session.is_waiting_for_second_factor_code;
        let password_mode = session.password_mode;

        tokio::spawn(async move {
            while let Ok((access_token, refresh_token)) = refreshed.recv().await {
                let current = store.load_credentials().ok().flatten();
                let credentials = refreshed_stored_credentials(
                    current,
                    StoredCredentialSnapshot {
                        session_id: &session_id,
                        username: &username,
                        user_id: &user_id,
                        scopes: &scopes,
                        is_waiting_for_second_factor_code,
                        password_mode,
                    },
                    access_token,
                    refresh_token,
                );
                let _ = store.save_credentials(&credentials);
            }
        });
    }
}

struct StoredCredentialSnapshot<'a> {
    session_id: &'a str,
    username: &'a str,
    user_id: &'a str,
    scopes: &'a [String],
    is_waiting_for_second_factor_code: bool,
    password_mode: PasswordMode,
}

fn refreshed_stored_credentials(
    current: Option<StoredCredentials>,
    fallback: StoredCredentialSnapshot<'_>,
    access_token: String,
    refresh_token: String,
) -> StoredCredentials {
    if let Some(current) = current
        && current.session_id() == fallback.session_id
    {
        return StoredCredentials::new(
            current.session_id().to_string(),
            current.username().to_string(),
            current.user_id().to_string(),
            access_token,
            refresh_token,
            current.scopes().to_vec(),
            current.is_waiting_for_second_factor_code(),
            current.password_mode(),
        );
    }

    StoredCredentials::new(
        fallback.session_id.to_string(),
        fallback.username.to_string(),
        fallback.user_id.to_string(),
        access_token,
        refresh_token,
        fallback.scopes.to_vec(),
        fallback.is_waiting_for_second_factor_code,
        fallback.password_mode,
    )
}

pub enum ProtonLoginOutcome {
    Ready { session: ProtonAPISession },
    NeedsSecondFactor { pending: PendingSecondFactorSession },
}

pub struct PendingSecondFactorSession {
    session: ProtonAPISession,
    password: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use authenticator_security::MemorySecretStore;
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

    fn snapshot<'a>(scopes: &'a [String]) -> StoredCredentialSnapshot<'a> {
        StoredCredentialSnapshot {
            session_id: "session-id",
            username: "alice@example.test",
            user_id: "user-id",
            scopes,
            is_waiting_for_second_factor_code: false,
            password_mode: PasswordMode::Single,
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
    fn session_store_missing_and_delete_are_safe() {
        let store = ProtonSessionStore::new(MemorySecretStore::default());

        assert!(store.load_credentials().unwrap().is_none());
        store.delete_credentials().unwrap();
        store.save_credentials(&credentials()).unwrap();
        assert!(store.load_credentials().unwrap().is_some());
        store.delete_credentials().unwrap();
        assert!(store.load_credentials().unwrap().is_none());
    }

    #[test]
    fn refreshed_credentials_preserve_latest_saved_scope_state() {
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
        let stale_scopes = vec!["full".to_string()];

        let refreshed = refreshed_stored_credentials(
            Some(latest),
            snapshot(&stale_scopes),
            "new-access".to_string(),
            "new-refresh".to_string(),
        );

        assert_eq!(refreshed.access_token(), "new-access");
        assert_eq!(refreshed.refresh_token(), "new-refresh");
        assert_eq!(
            refreshed.scopes(),
            &["full".to_string(), "locked".to_string()]
        );
    }

    #[test]
    fn refreshed_credentials_ignore_different_saved_session() {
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
        let fallback_scopes = vec!["full".to_string()];

        let refreshed = refreshed_stored_credentials(
            Some(different),
            snapshot(&fallback_scopes),
            "new-access".to_string(),
            "new-refresh".to_string(),
        );

        assert_eq!(refreshed.session_id(), "session-id");
        assert_eq!(refreshed.scopes(), &["full".to_string()]);
    }
}
