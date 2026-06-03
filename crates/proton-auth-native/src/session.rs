// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for Baryon.

use std::{fmt::Display, sync::Arc, time::Duration};

use proton_srp::{RPGPVerifier, SRPAuth, SrpHashVersion};
use reqwest::StatusCode;
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue};

use crate::account::ProtonAccountClient;
use crate::api::response::SessionInitiationResponse;
use crate::keys::{DefaultKeysApiClient, KeysApiClient};
use crate::secret::{InMemorySessionSecretCache, SessionSecretCache};
use crate::ser::StoredCredentials;
use crate::utils::{AppVersionConfiguration, endpoint};
use crate::{
    PasswordMode, SessionId, UserId,
    auth::{AuthenticationApiClient, DefaultAuthenticationApiClient, TokenCredential},
    client::{ProtonClientConfiguration, ProtonClientOptions},
};

/// Stored tokens and session information for Proton API calls.
#[derive(Clone)]
pub struct ProtonAPISession {
    pub session_id: SessionId,
    pub username: String,
    pub user_id: UserId,
    pub token_credential: TokenCredential,
    pub scopes: Vec<String>,
    pub is_waiting_for_second_factor_code: bool,
    pub password_mode: PasswordMode,
    pub client_config: ProtonClientConfiguration,
    pub is_ended: bool,

    pub(crate) session_secret_cache: Arc<dyn SessionSecretCache>,

    keys_api: Option<Arc<dyn KeysApiClient>>,
    authentication_api: Option<Arc<dyn AuthenticationApiClient>>,

    pub http_client: reqwest::Client,
}

impl Display for ProtonAPISession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ProtonAPISession {{ session_id: {}, username: {}, user_id: {}, scopes: {:?}, is_waiting_for_second_factor_code: {}, password_mode: {:?}, is_ended: {} }}",
            self.session_id.raw(),
            self.username,
            self.user_id.raw(),
            self.scopes,
            self.is_waiting_for_second_factor_code,
            self.password_mode,
            self.is_ended,
        )
    }
}

impl ProtonAPISession {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        session_id: SessionId,
        username: String,
        user_id: UserId,
        token_credential: TokenCredential,
        scopes: Vec<String>,
        is_waiting_for_second_factor_code: bool,
        password_mode: PasswordMode,
        client_config: ProtonClientConfiguration,
        session_secret_cache: Arc<dyn SessionSecretCache>,
    ) -> Self {
        let http_client = Self::create_http_client(
            &client_config,
            Some((&session_id, token_credential.current_access_token())),
        )
        .expect("failed to create session HTTP client");

        Self {
            session_id,
            username,
            user_id,
            token_credential,
            scopes,
            is_waiting_for_second_factor_code,
            password_mode,
            client_config,
            session_secret_cache,
            keys_api: None,
            is_ended: false,
            authentication_api: None,
            http_client,
        }
    }

    fn create_http_client(
        config: &ProtonClientConfiguration,
        auth: Option<(&SessionId, &str)>,
    ) -> anyhow::Result<reqwest::Client> {
        let mut default_headers = HeaderMap::new();
        default_headers.insert(
            "x-pm-appversion",
            HeaderValue::from_str(config.app_version.to_string().as_str())?,
        );
        default_headers.insert(
            "Language",
            HeaderValue::from_str(config.bindings_language.as_deref().unwrap_or("en"))?,
        );
        default_headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/vnd.protonmail.v1+json"),
        );

        if let Some((session_id, access_token)) = auth {
            default_headers.insert(
                AUTHORIZATION,
                HeaderValue::from_str(format!("Bearer {access_token}").as_str())?,
            );
            default_headers.insert("x-pm-uid", HeaderValue::from_str(session_id.raw())?);
        }

        let mut builder = reqwest::Client::builder().default_headers(default_headers);
        if !config.user_agent.is_empty() {
            builder = builder.user_agent(config.user_agent.clone());
        } else {
            builder = builder.user_agent(crate::client::ProtonApiDefaults::user_agent());
        }
        if !matches!(
            config.tls_policy,
            crate::client::ProtonClientTlsPolicy::Strict
        ) {
            builder = builder.danger_accept_invalid_certs(true);
        }

        Ok(builder.build()?)
    }

    fn create_authentication_api_client(
        config: &ProtonClientConfiguration,
    ) -> anyhow::Result<Arc<dyn AuthenticationApiClient>> {
        let http_client = Self::create_http_client(config, None)?;
        Ok(Arc::new(DefaultAuthenticationApiClient::new(
            http_client,
            config.base_url.clone(),
            config.refresh_redirect_uri.clone(),
        )))
    }

    fn build_srp_client_proof(
        username: Option<&str>,
        password: &str,
        srp_info: &SessionInitiationResponse,
    ) -> anyhow::Result<proton_crypto::srp::ClientProof> {
        let srp_version = u8::try_from(srp_info.version)
            .ok()
            .and_then(|version| SrpHashVersion::try_from(version).ok())
            .ok_or_else(|| anyhow::anyhow!("unsupported SRP version {}", srp_info.version))?;

        let client = SRPAuth::new(
            &RPGPVerifier::default(),
            username,
            password,
            srp_version,
            &srp_info.salt,
            &srp_info.modulus,
            &srp_info.server_ephemeral,
        )?;

        Ok(client.generate_proofs()?.into())
    }

    pub fn from_stored_credentials(
        cred: StoredCredentials,
        app_version: AppVersionConfiguration,
        options: ProtonClientOptions,
    ) -> Self {
        ProtonAPISession::resume_with_options(
            SessionId::new(cred.session_id().to_string()),
            cred.username(),
            UserId::new(cred.user_id().to_string()),
            cred.access_token().to_string(),
            cred.refresh_token().to_string(),
            cred.scopes().to_vec(),
            cred.is_waiting_for_second_factor_code(),
            cred.password_mode(),
            app_version,
            Arc::new(InMemorySessionSecretCache::new()),
            options,
        )
    }

    pub fn to_stored_credentials(&self) -> StoredCredentials {
        StoredCredentials::new(
            self.session_id.raw().clone(),
            self.username.clone(),
            self.user_id.raw().clone(),
            self.token_credential.current_access_token().to_string(),
            self.token_credential.current_refresh_token().to_string(),
            self.scopes.clone(),
            self.is_waiting_for_second_factor_code,
            self.password_mode,
        )
    }

    #[allow(dead_code)]
    pub async fn to_stored_credentials_with_latest_tokens(
        &self,
    ) -> anyhow::Result<StoredCredentials> {
        let (access_token, refresh_token) = self.token_credential.get_tokens().await?;
        Ok(StoredCredentials::new(
            self.session_id.raw().clone(),
            self.username.clone(),
            self.user_id.raw().clone(),
            access_token,
            refresh_token,
            self.scopes.clone(),
            self.is_waiting_for_second_factor_code,
            self.password_mode,
        ))
    }

    pub async fn account_key_passphrases(&self) -> anyhow::Result<Vec<Vec<u8>>> {
        self.session_secret_cache
            .try_get_all_account_key_passphrases()
            .await
    }

    pub async fn begin(
        username: impl Into<String>,
        password: &str,
        app_version: AppVersionConfiguration,
        options: ProtonClientOptions,
    ) -> anyhow::Result<ProtonAPISession> {
        let username: String = username.into();
        let configuration = ProtonClientConfiguration::new(app_version, options)?;
        let auth_api_client = Self::create_authentication_api_client(&configuration)?;
        let session_init_resp = auth_api_client.initiate_session(username.clone()).await?;

        log::debug!(
            "SRP session {} initialised",
            session_init_resp.srp_session_id
        );

        let client_proof =
            Self::build_srp_client_proof(Some(&username), password, &session_init_resp)?;

        let auth_resp = auth_api_client
            .authenticate(session_init_resp, client_proof, username.clone())
            .await?;

        let access_token = auth_resp.access_token.clone().ok_or_else(|| {
            anyhow::anyhow!("authentication response did not include AccessToken")
        })?;
        let refresh_token = auth_resp.refresh_token.clone().ok_or_else(|| {
            anyhow::anyhow!("authentication response did not include RefreshToken")
        })?;

        let token_credential = TokenCredential::new(
            auth_api_client,
            auth_resp.session_id.clone(),
            access_token,
            refresh_token,
        );

        let password_mode = auth_resp.password_mode.unwrap_or(PasswordMode::Single);
        let mut session = ProtonAPISession::new(
            auth_resp.session_id,
            username,
            auth_resp.user_id,
            token_credential,
            auth_resp.scopes,
            auth_resp
                .second_factor_parameters
                .as_ref()
                .map(|p| p.is_enabled)
                .unwrap_or(false),
            password_mode,
            configuration,
            Arc::new(InMemorySessionSecretCache::new()),
        );

        if matches!(session.password_mode, PasswordMode::Single)
            && !session.is_waiting_for_second_factor_code
            && let Err(error) = session
                .apply_data_password_with_locked_scope(password)
                .await
        {
            log::warn!("failed to apply data password: {error}");
        }

        Ok(session)
    }

    #[allow(dead_code)]
    #[allow(clippy::too_many_arguments)]
    pub fn resume(
        session_id: SessionId,
        username: impl Into<String>,
        user_id: UserId,
        access_token: String,
        refresh_token: String,
        scopes: Vec<String>,
        is_waiting_for_second_factor_code: bool,
        password_mode: PasswordMode,
        app_version: AppVersionConfiguration,
        session_secret_cache: Arc<dyn SessionSecretCache>,
    ) -> ProtonAPISession {
        ProtonAPISession::resume_with_options(
            session_id,
            username,
            user_id,
            access_token,
            refresh_token,
            scopes,
            is_waiting_for_second_factor_code,
            password_mode,
            app_version,
            session_secret_cache,
            ProtonClientOptions::default(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn resume_with_options(
        session_id: SessionId,
        username: impl Into<String>,
        user_id: UserId,
        access_token: String,
        refresh_token: String,
        scopes: Vec<String>,
        is_waiting_for_second_factor_code: bool,
        password_mode: PasswordMode,
        app_version: AppVersionConfiguration,
        session_secret_cache: Arc<dyn SessionSecretCache>,
        options: ProtonClientOptions,
    ) -> ProtonAPISession {
        let configuration = ProtonClientConfiguration::new(app_version, options)
            .expect("failed to create ProtonClientConfiguration");
        let auth_api_client = Self::create_authentication_api_client(&configuration)
            .expect("failed to create authentication API client");

        let token_credential = TokenCredential::new(
            auth_api_client,
            session_id.clone(),
            access_token,
            refresh_token,
        );

        let session = ProtonAPISession::new(
            session_id,
            username.into(),
            user_id,
            token_credential,
            scopes,
            is_waiting_for_second_factor_code,
            password_mode,
            configuration,
            session_secret_cache,
        );

        log::debug!("session {} was resumed", session.session_id.raw());
        session
    }

    #[allow(dead_code)]
    #[allow(clippy::too_many_arguments)]
    pub fn renew(
        expired_session: ProtonAPISession,
        session_id: SessionId,
        access_token: String,
        refresh_token: String,
        scopes: Vec<String>,
        is_waiting_for_second_factor_code: bool,
        password_mode: PasswordMode,
    ) -> ProtonAPISession {
        let username = expired_session.username;
        let user_id = expired_session.user_id;
        let configuration = expired_session.client_config;
        let session_secret_cache = expired_session.session_secret_cache;
        let auth_api_client = Self::create_authentication_api_client(&configuration)
            .expect("failed to create authentication API client");

        let token_credential = TokenCredential::new(
            auth_api_client,
            session_id.clone(),
            access_token,
            refresh_token,
        );

        ProtonAPISession::new(
            session_id,
            username,
            user_id,
            token_credential,
            scopes,
            is_waiting_for_second_factor_code,
            password_mode,
            configuration,
            session_secret_cache,
        )
    }

    #[allow(dead_code)]
    pub async fn end_from_token(
        id: String,
        access_token: String,
        app_version: AppVersionConfiguration,
        options: Option<ProtonClientOptions>,
    ) -> anyhow::Result<()> {
        let configuration =
            ProtonClientConfiguration::new(app_version, options.unwrap_or_default())?;
        let auth_api_client = Self::create_authentication_api_client(&configuration)?;
        let _ = auth_api_client
            .end_session_with_token(SessionId::new(id), access_token)
            .await?;
        Ok(())
    }

    pub async fn apply_second_factor_code(
        &mut self,
        second_factor_code: String,
    ) -> anyhow::Result<()> {
        let response = self
            .authentication_api()?
            .validate_second_factor(second_factor_code)
            .await?;

        self.is_waiting_for_second_factor_code = false;
        self.scopes = response.scopes;
        Ok(())
    }

    pub async fn apply_data_password(&mut self, password: &str) -> anyhow::Result<()> {
        let response = self.keys_api()?.get_key_salts().await?;

        log::info!(
            "received {} Proton account key salt(s)",
            response.key_salts.len()
        );
        for salt in &response.key_salts {
            if salt.value.is_empty() {
                continue;
            }

            let passphrase = Self::derive_secret_from_password(password, &salt.value)?;
            self.session_secret_cache
                .set_account_key_passphrase(&salt.key_id, &passphrase)
                .await?;
        }
        Ok(())
    }

    pub async fn apply_data_password_with_locked_scope(
        &mut self,
        password: &str,
    ) -> anyhow::Result<()> {
        if matches!(self.password_mode, PasswordMode::Single) {
            self.unlock_locked_scope_with_password(password).await?;
        }
        self.apply_data_password(password).await
    }

    async fn unlock_locked_scope_with_password(&mut self, password: &str) -> anyhow::Result<()> {
        log::info!("unlocking Proton session locked scope");
        let (access_token, _) = self.token_credential.get_tokens().await?;
        let authentication_api = self.authentication_api()?;
        let srp_info = authentication_api
            .initiate_reauthentication(self.session_id.clone(), access_token.clone(), "locked")
            .await?;
        let client_proof = Self::build_srp_client_proof(None, password, &srp_info)?;
        let response = authentication_api
            .unlock_user_with_srp(
                self.session_id.clone(),
                access_token,
                srp_info.srp_session_id,
                client_proof,
            )
            .await?;
        if !response.scopes.is_empty() {
            self.scopes = response.scopes;
        }
        Ok(())
    }

    pub async fn unlock_user_keys_with_password(&mut self, password: &str) -> anyhow::Result<()> {
        log::info!(
            "unlocking Proton account keys with provided data password; password_mode={:?}",
            self.password_mode
        );
        self.apply_data_password_with_locked_scope(password).await?;
        self.session_secret_cache
            .set_fallback_account_key_passphrase(password.as_bytes())
            .await?;

        let result = ProtonAccountClient::new(self).get_user_keys().await;
        let clear_result = self
            .session_secret_cache
            .clear_fallback_account_key_passphrase()
            .await;
        match (result, clear_result) {
            (Ok(_), Ok(())) => Ok(()),
            (Ok(_), Err(error)) => {
                log::warn!("failed to clear temporary Proton key passphrase: {error}");
                Err(error)
            }
            (Err(error), Ok(())) => Err(error),
            (Err(error), Err(clear_error)) => {
                log::warn!("failed to clear temporary Proton key passphrase: {clear_error}");
                Err(error)
            }
        }
    }

    #[allow(dead_code)]
    pub async fn refresh_scopes(&mut self) -> anyhow::Result<()> {
        let auth_api_client = Self::create_authentication_api_client(&self.client_config)?;
        let scopes_response = auth_api_client.get_scopes().await?;
        self.scopes = scopes_response.scopes;
        Ok(())
    }

    pub async fn ensure_authenticated(&mut self) -> anyhow::Result<()> {
        let (probe_access_token, _) = self.token_credential.get_tokens().await?;
        let probe = Self::create_http_client(
            &self.client_config,
            Some((&self.session_id, probe_access_token.as_str())),
        )?;

        let probe_response = probe
            .get(endpoint(&self.client_config.base_url, "auth/v4/scopes")?)
            .send()
            .await?;

        let probe_status = probe_response.status();
        log::debug!("ensure_authenticated probe status: {}", probe_status);
        let needs_refresh = if probe_status == StatusCode::UNAUTHORIZED {
            true
        } else if probe_status.is_success() {
            let body_text = probe_response.text().await.unwrap_or_default();
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body_text) {
                json.get("Code")
                    .and_then(|code| code.as_u64())
                    .unwrap_or(1000)
                    == 401
            } else {
                false
            }
        } else {
            return probe_response
                .error_for_status()
                .map(|_| ())
                .map_err(Into::into);
        };

        if !needs_refresh {
            return Ok(());
        }

        let (access_token, _) = self.token_credential.get_tokens().await?;
        let refreshed_access_token = self
            .token_credential
            .get_refreshed_access_token(access_token.clone())
            .await?;

        if refreshed_access_token == access_token {
            anyhow::bail!(
                "Session expired: access token could not be refreshed. Please re-authenticate."
            );
        }

        self.http_client = Self::create_http_client(
            &self.client_config,
            Some((&self.session_id, refreshed_access_token.as_str())),
        )?;
        self.keys_api = None;
        self.authentication_api = None;

        Ok(())
    }

    pub async fn end_from_session(&mut self) -> anyhow::Result<bool> {
        if self.is_ended {
            return Ok(true);
        }

        let auth_api_client = Self::create_authentication_api_client(&self.client_config)?;
        let (access_token, _) = self.token_credential.get_tokens().await?;
        let _ = auth_api_client
            .end_session_with_token(self.session_id.clone(), access_token)
            .await?;
        self.is_ended = true;
        Ok(true)
    }

    pub fn get_http_client(
        &self,
        base_route_path: Option<String>,
        attempt_timeout: Option<Duration>,
        total_timeout: Option<Duration>,
    ) -> anyhow::Result<reqwest::Client> {
        if base_route_path.is_none() && attempt_timeout.is_none() && total_timeout.is_none() {
            Ok(self.http_client.clone())
        } else {
            self.client_config
                .get_http_client(base_route_path, attempt_timeout, total_timeout)
        }
    }

    pub fn derive_secret_from_password(password: &str, salt: &[u8]) -> anyhow::Result<Vec<u8>> {
        let hash = proton_srp::mailbox_password_hash(password, salt)?;
        Ok(hash.as_bytes()[29..].to_vec())
    }

    #[allow(dead_code)]
    fn on_refresh_token_expired(&mut self) {
        self.is_ended = true;
    }

    pub fn keys_api(&mut self) -> anyhow::Result<Arc<dyn KeysApiClient>> {
        if let Some(api) = self.keys_api.as_ref() {
            Ok(api.clone())
        } else {
            let client = self.get_http_client(None, None, None)?;
            let api: Arc<dyn KeysApiClient> =
                Arc::new(DefaultKeysApiClient::new_with_token_credential(
                    client,
                    self.client_config.base_url.clone(),
                    self.token_credential.clone(),
                ));
            self.keys_api = Some(Arc::clone(&api));
            Ok(api)
        }
    }

    pub fn authentication_api(&mut self) -> anyhow::Result<Arc<dyn AuthenticationApiClient>> {
        if let Some(api) = self.authentication_api.as_ref() {
            Ok(api.clone())
        } else {
            let client = self.get_http_client(None, None, None)?;
            let api = Arc::new(DefaultAuthenticationApiClient::new(
                client,
                self.client_config.base_url.clone(),
                self.client_config.refresh_redirect_uri.clone(),
            ));
            self.authentication_api = Some(api.clone());
            Ok(api)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn credentials() -> StoredCredentials {
        StoredCredentials::new(
            "session-restore-test".to_string(),
            "alice@example.test".to_string(),
            "user-id".to_string(),
            "access-token".to_string(),
            "refresh-token".to_string(),
            vec!["full".to_string()],
            false,
            PasswordMode::Single,
        )
    }

    #[test]
    fn session_restores_from_stored_credentials() {
        let session = ProtonAPISession::from_stored_credentials(
            credentials(),
            AppVersionConfiguration::new("baryon", 0, 1, 0),
            ProtonClientOptions::default(),
        );

        assert_eq!(session.session_id.raw(), "session-restore-test");
        assert_eq!(session.username, "alice@example.test");
        assert_eq!(session.user_id.raw(), "user-id");
        assert_eq!(session.scopes, vec!["full".to_string()]);
        assert_eq!(session.password_mode, PasswordMode::Single);
    }
}
