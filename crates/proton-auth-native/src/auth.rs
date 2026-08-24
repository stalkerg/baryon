// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for Baryon.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock, Weak},
};

use http::Uri;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use serde::Serialize;
use tokio::sync::{OnceCell, RwLock, broadcast};

use crate::{
    SessionId,
    api::{
        ApiResponse,
        response::{
            AuthenticationResponse, ModulusResponse, RefreshSessionResponse, ScopesResponse,
            SessionInitiationResponse, SrpUnlockResponse,
        },
    },
    utils::endpoint,
};

#[derive(Clone)]
pub struct TokenCredential {
    session_id: SessionId,
    access_token: String,
    state: Arc<TokenCredentialState>,
}

struct TokenCredentialState {
    client: Arc<dyn AuthenticationApiClient>,
    tokens_task: RwLock<Arc<OnceCell<(String, String)>>>,
    tokens_refreshed_tx: broadcast::Sender<(String, String)>,
    refresh_token_expired_tx: broadcast::Sender<()>,
}

static TOKEN_STATES: OnceLock<Mutex<HashMap<String, Weak<TokenCredentialState>>>> = OnceLock::new();

impl TokenCredential {
    pub fn new(
        client: Arc<dyn AuthenticationApiClient>,
        session_id: SessionId,
        access_token: String,
        refresh_token: String,
    ) -> Self {
        let registry = TOKEN_STATES.get_or_init(|| Mutex::new(HashMap::new()));
        let state = {
            let mut registry = registry.lock().unwrap();
            if let Some(state) = registry
                .get(session_id.raw())
                .and_then(|state| state.upgrade())
            {
                state
            } else {
                let tokens_task = OnceCell::new();
                let _ = tokens_task.set((access_token.clone(), refresh_token.clone()));

                let (tokens_refreshed_tx, _) = broadcast::channel(16);
                let (refresh_token_expired_tx, _) = broadcast::channel(16);
                let state = Arc::new(TokenCredentialState {
                    client,
                    tokens_task: RwLock::new(Arc::new(tokens_task)),
                    tokens_refreshed_tx,
                    refresh_token_expired_tx,
                });
                registry.insert(session_id.raw().clone(), Arc::downgrade(&state));
                state
            }
        };

        Self {
            session_id,
            state,
            access_token,
        }
    }

    pub async fn get_tokens(&self) -> anyhow::Result<(String, String)> {
        let task = self.state.tokens_task.read().await.clone();
        let tokens = task
            .get()
            .ok_or_else(|| anyhow::anyhow!("tokens not initialized"))?;
        Ok((tokens.0.clone(), tokens.1.clone()))
    }

    #[allow(dead_code)]
    pub async fn get_access_token(&self) -> anyhow::Result<(String, String)> {
        self.get_tokens().await
    }

    pub fn subscribe_tokens_refreshed(&self) -> broadcast::Receiver<(String, String)> {
        self.state.tokens_refreshed_tx.subscribe()
    }

    #[allow(dead_code)]
    pub fn subscribe_refresh_token_expired(&self) -> broadcast::Receiver<()> {
        self.state.refresh_token_expired_tx.subscribe()
    }

    pub fn session_id(&self) -> SessionId {
        self.session_id.clone()
    }

    pub(crate) fn initial_access_token(&self) -> &str {
        &self.access_token
    }

    fn trigger_tokens_refreshed(&self, access_token: String, refresh_token: String) {
        let _ = self
            .state
            .tokens_refreshed_tx
            .send((access_token, refresh_token));
    }

    #[allow(dead_code)]
    fn trigger_refresh_token_expired(&self) {
        let _ = self.state.refresh_token_expired_tx.send(());
    }

    pub async fn get_refreshed_access_token(
        &self,
        rejected_access_token: String,
    ) -> anyhow::Result<String> {
        let current_tokens_task = self.state.tokens_task.read().await.clone();

        let (current_access_token, current_refresh_token) = {
            let tokens = current_tokens_task
                .get()
                .ok_or_else(|| anyhow::anyhow!("tokens not initialized"))?;
            (tokens.0.clone(), tokens.1.clone())
        };

        if current_access_token != rejected_access_token {
            return Ok(current_access_token);
        }

        let refreshed_tokens_task = Arc::new(OnceCell::new());
        let mut tokens_task_guard = self.state.tokens_task.write().await;
        let should_refresh = Arc::ptr_eq(&*tokens_task_guard, &current_tokens_task);

        let selected_tokens_task = if should_refresh {
            *tokens_task_guard = refreshed_tokens_task.clone();
            refreshed_tokens_task
        } else {
            tokens_task_guard.clone()
        };
        drop(tokens_task_guard);

        let client = self.state.client.clone();
        let session_id = self.session_id.clone();
        let current_access = current_access_token.clone();
        let current_refresh = current_refresh_token.clone();

        let (access_token, refresh_token) = selected_tokens_task
            .get_or_init(|| async move {
                match client
                    .refresh_session(session_id, current_access.clone(), current_refresh.clone())
                    .await
                {
                    Ok(response) => (response.access_token, response.refresh_token),
                    Err(error) => {
                        log::warn!("failed to refresh Proton session tokens: {error}");
                        (current_access, current_refresh)
                    }
                }
            })
            .await
            .clone();

        if should_refresh {
            self.trigger_tokens_refreshed(access_token.clone(), refresh_token);
        }

        Ok(access_token)
    }
}

#[async_trait::async_trait]
pub trait AuthenticationApiClient: Send + Sync {
    async fn initiate_session(&self, username: String)
    -> anyhow::Result<SessionInitiationResponse>;

    async fn authenticate(
        &self,
        initiation_response: SessionInitiationResponse,
        srp_client_handshake: proton_crypto::srp::ClientProof,
        username: String,
    ) -> anyhow::Result<AuthenticationResponse>;

    async fn validate_second_factor(
        &self,
        second_factor_code: String,
    ) -> anyhow::Result<ScopesResponse>;

    async fn end_session(&self) -> anyhow::Result<ApiResponse>;

    async fn end_session_with_token(
        &self,
        session_id: SessionId,
        access_token: String,
    ) -> anyhow::Result<ApiResponse>;

    async fn refresh_session(
        &self,
        session_id: SessionId,
        access_token: String,
        refresh_token: String,
    ) -> anyhow::Result<RefreshSessionResponse>;

    async fn get_scopes(&self) -> anyhow::Result<ScopesResponse>;

    async fn initiate_reauthentication(
        &self,
        session_id: SessionId,
        access_token: String,
        scope: &str,
    ) -> anyhow::Result<SessionInitiationResponse> {
        let _ = (session_id, access_token, scope);
        anyhow::bail!("authenticated SRP info is not implemented for this client")
    }

    async fn unlock_user_with_srp(
        &self,
        session_id: SessionId,
        access_token: String,
        srp_session_id: String,
        client_proof: proton_crypto::srp::ClientProof,
    ) -> anyhow::Result<SrpUnlockResponse> {
        let _ = (session_id, access_token, srp_session_id, client_proof);
        anyhow::bail!("authenticated SRP unlock is not implemented for this client")
    }

    #[allow(dead_code)]
    async fn get_random_srp_modulus(&self) -> anyhow::Result<ModulusResponse>;
}

pub struct DefaultAuthenticationApiClient {
    http_client: reqwest::Client,
    base_url: Uri,
    refresh_redirect_uri: Uri,
}

impl DefaultAuthenticationApiClient {
    pub fn new(http_client: reqwest::Client, base_url: Uri, refresh_redirect_uri: Uri) -> Self {
        Self {
            http_client,
            base_url,
            refresh_redirect_uri,
        }
    }

    fn endpoint(&self, path: &str) -> anyhow::Result<reqwest::Url> {
        endpoint(&self.base_url, path)
    }

    fn auth_headers(session_id: &SessionId, access_token: &str) -> anyhow::Result<HeaderMap> {
        let mut headers = HeaderMap::new();
        let bearer = format!("Bearer {}", access_token);
        headers.insert(AUTHORIZATION, HeaderValue::from_str(&bearer)?);
        headers.insert("x-pm-uid", HeaderValue::from_str(session_id.raw())?);
        Ok(headers)
    }

    async fn error_for_status_with_body(
        response: reqwest::Response,
    ) -> anyhow::Result<reqwest::Response> {
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }

        let url = response.url().clone();
        let body = response
            .text()
            .await
            .unwrap_or_else(|error| format!("<failed to read response body: {error}>"));
        let body = truncate_error_body(&redact_error_body(&body));

        if status.is_client_error() {
            anyhow::bail!("HTTP status client error ({status}) for url ({url}): {body}");
        } else if status.is_server_error() {
            anyhow::bail!("HTTP status server error ({status}) for url ({url}): {body}");
        } else {
            anyhow::bail!("HTTP status error ({status}) for url ({url}): {body}");
        }
    }
}

pub(crate) fn truncate_error_body(body: &str) -> String {
    const MAX_ERROR_BODY_LEN: usize = 2048;
    if body.len() <= MAX_ERROR_BODY_LEN {
        return body.to_string();
    }

    let truncate_at = body
        .char_indices()
        .map(|(index, _)| index)
        .take_while(|index| *index <= MAX_ERROR_BODY_LEN)
        .last()
        .unwrap_or(0);
    let mut truncated = body[..truncate_at].to_string();
    truncated.push_str("…<truncated>");
    truncated
}

pub(crate) fn redact_error_body(body: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(body) {
        Ok(mut value) => {
            redact_json_value(&mut value);
            serde_json::to_string(&value)
                .unwrap_or_else(|_| "<redacted unparsable error body>".to_string())
        }
        Err(_) => {
            if may_contain_secret(body) {
                "<redacted potentially sensitive error body>".to_string()
            } else {
                body.to_string()
            }
        }
    }
}

fn redact_json_value(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, value) in map.iter_mut() {
                if is_sensitive_json_key(key) {
                    *value = serde_json::Value::String("<redacted>".to_string());
                } else {
                    redact_json_value(value);
                }
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                redact_json_value(item);
            }
        }
        _ => {}
    }
}

fn is_sensitive_json_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key.contains("token")
        || key.contains("secret")
        || key.contains("key")
        || key.contains("proof")
        || key.contains("password")
        || key.contains("passphrase")
        || key == "authorization"
        || key == "uid"
}

fn may_contain_secret(body: &str) -> bool {
    let body = body.to_ascii_lowercase();
    body.contains("token")
        || body.contains("secret")
        || body.contains("key")
        || body.contains("proof")
        || body.contains("password")
        || body.contains("passphrase")
        || body.contains("authorization")
}

#[derive(Serialize)]
struct SessionInitiationRequest {
    #[serde(rename = "Username")]
    username: String,
}

#[derive(Serialize)]
struct AuthenticationRequest {
    #[serde(rename = "ClientEphemeral")]
    client_ephemeral: String,
    #[serde(rename = "ClientProof")]
    client_proof: String,
    #[serde(rename = "SRPSession")]
    srp_session_id: String,
    #[serde(rename = "Username")]
    username: String,
}

#[derive(Serialize)]
struct ReauthenticationInfoRequest {
    #[serde(rename = "Intent")]
    intent: String,
    #[serde(rename = "ReauthScope")]
    reauth_scope: String,
}

#[derive(Serialize)]
struct SrpUnlockRequest {
    #[serde(rename = "ClientEphemeral")]
    client_ephemeral: String,
    #[serde(rename = "ClientProof")]
    client_proof: String,
    #[serde(rename = "SRPSession")]
    srp_session_id: String,
}

#[derive(Serialize)]
struct SecondFactorValidationRequest {
    #[serde(rename = "TwoFactorCode")]
    second_factor_code: String,
}

#[derive(Serialize)]
struct SessionRefreshRequest {
    #[serde(rename = "RefreshToken")]
    refresh_token: String,
    #[serde(rename = "ResponseType")]
    response_type: String,
    #[serde(rename = "GrantType")]
    grant_type: String,
    #[serde(rename = "RedirectURI")]
    redirect_uri: String,
}

#[async_trait::async_trait]
impl AuthenticationApiClient for DefaultAuthenticationApiClient {
    async fn initiate_session(
        &self,
        username: String,
    ) -> anyhow::Result<SessionInitiationResponse> {
        let response = self
            .http_client
            .post(self.endpoint("auth/v4/info")?)
            .header("content-type", "application/json")
            .body(serde_json::to_vec(&SessionInitiationRequest { username })?)
            .send()
            .await?;
        let response = Self::error_for_status_with_body(response).await?;
        crate::utils::decode_json::<SessionInitiationResponse>(response).await
    }

    async fn authenticate(
        &self,
        initiation_response: SessionInitiationResponse,
        srp_client_handshake: proton_crypto::srp::ClientProof,
        username: String,
    ) -> anyhow::Result<AuthenticationResponse> {
        let request = AuthenticationRequest {
            client_ephemeral: srp_client_handshake.ephemeral.clone(),
            client_proof: srp_client_handshake.proof.clone(),
            srp_session_id: initiation_response.srp_session_id,
            username,
        };

        log::debug!(
            "submitting SRP authentication proof (client_ephemeral_len={}, client_proof_len={}, srp_session_len={})",
            request.client_ephemeral.len(),
            request.client_proof.len(),
            request.srp_session_id.len(),
        );

        let response = self
            .http_client
            .post(self.endpoint("auth/v4")?)
            .header("content-type", "application/json")
            .body(serde_json::to_vec(&request)?)
            .send()
            .await?;
        let response = Self::error_for_status_with_body(response).await?;
        crate::utils::decode_json::<AuthenticationResponse>(response).await
    }

    async fn validate_second_factor(
        &self,
        second_factor_code: String,
    ) -> anyhow::Result<ScopesResponse> {
        log::debug!("submitting Proton two-factor code");
        let response = self
            .http_client
            .post(self.endpoint("auth/v4/2fa")?)
            .header("content-type", "application/json")
            .body(serde_json::to_vec(&SecondFactorValidationRequest {
                second_factor_code,
            })?)
            .send()
            .await?;
        log::debug!(
            "received Proton two-factor validation response status={}",
            response.status()
        );
        let response = Self::error_for_status_with_body(response).await?;
        let response = crate::utils::decode_json::<ScopesResponse>(response).await?;
        response.response.ensure_success()?;
        Ok(response)
    }

    async fn end_session(&self) -> anyhow::Result<ApiResponse> {
        let response = self
            .http_client
            .delete(self.endpoint("auth/v4")?)
            .send()
            .await?;
        let response = Self::error_for_status_with_body(response).await?;
        crate::utils::decode_json::<ApiResponse>(response).await
    }

    async fn end_session_with_token(
        &self,
        session_id: SessionId,
        access_token: String,
    ) -> anyhow::Result<ApiResponse> {
        let response = self
            .http_client
            .delete(self.endpoint("auth/v4")?)
            .headers(Self::auth_headers(&session_id, &access_token)?)
            .send()
            .await?;
        let response = Self::error_for_status_with_body(response).await?;
        crate::utils::decode_json::<ApiResponse>(response).await
    }

    async fn refresh_session(
        &self,
        session_id: SessionId,
        access_token: String,
        refresh_token: String,
    ) -> anyhow::Result<RefreshSessionResponse> {
        let request = SessionRefreshRequest {
            refresh_token,
            response_type: "token".to_string(),
            grant_type: "refresh_token".to_string(),
            redirect_uri: self.refresh_redirect_uri.to_string(),
        };

        let response = self
            .http_client
            .post(self.endpoint("auth/v4/refresh")?)
            .headers(Self::auth_headers(&session_id, &access_token)?)
            .header("content-type", "application/json")
            .body(serde_json::to_vec(&request)?)
            .send()
            .await?;
        let response = Self::error_for_status_with_body(response).await?;

        crate::utils::decode_json::<RefreshSessionResponse>(response).await
    }

    async fn get_scopes(&self) -> anyhow::Result<ScopesResponse> {
        let response = self
            .http_client
            .get(self.endpoint("auth/v4/scopes")?)
            .send()
            .await?;
        let response = Self::error_for_status_with_body(response).await?;
        crate::utils::decode_json::<ScopesResponse>(response).await
    }

    async fn initiate_reauthentication(
        &self,
        session_id: SessionId,
        access_token: String,
        scope: &str,
    ) -> anyhow::Result<SessionInitiationResponse> {
        let request = ReauthenticationInfoRequest {
            intent: "Auto".to_string(),
            reauth_scope: scope.to_string(),
        };

        let response = self
            .http_client
            .post(self.endpoint("core/v4/auth/info")?)
            .headers(Self::auth_headers(&session_id, &access_token)?)
            .header("content-type", "application/json")
            .body(serde_json::to_vec(&request)?)
            .send()
            .await?;
        let response = Self::error_for_status_with_body(response).await?;
        crate::utils::decode_json::<SessionInitiationResponse>(response).await
    }

    async fn unlock_user_with_srp(
        &self,
        session_id: SessionId,
        access_token: String,
        srp_session_id: String,
        client_proof: proton_crypto::srp::ClientProof,
    ) -> anyhow::Result<SrpUnlockResponse> {
        let request = SrpUnlockRequest {
            client_ephemeral: client_proof.ephemeral.clone(),
            client_proof: client_proof.proof.clone(),
            srp_session_id,
        };

        let response = self
            .http_client
            .put(self.endpoint("core/v4/users/unlock")?)
            .headers(Self::auth_headers(&session_id, &access_token)?)
            .header("content-type", "application/json")
            .body(serde_json::to_vec(&request)?)
            .send()
            .await?;
        let response = Self::error_for_status_with_body(response).await?;
        let response = crate::utils::decode_json::<SrpUnlockResponse>(response).await?;

        let Some(server_proof) = response.server_proof.as_deref() else {
            anyhow::bail!("Proton SRP unlock response did not include a server proof");
        };
        if !client_proof.compare_server_proof(server_proof) {
            anyhow::bail!("unexpected Proton SRP server proof");
        }

        Ok(response)
    }

    async fn get_random_srp_modulus(&self) -> anyhow::Result<ModulusResponse> {
        let response = self
            .http_client
            .get(self.endpoint("auth/v4/modulus")?)
            .send()
            .await?;
        let response = Self::error_for_status_with_body(response).await?;
        crate::utils::decode_json::<ModulusResponse>(response).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::response::{ModulusResponse, RefreshSessionResponse, ScopesResponse};
    use crate::{
        AppVersionConfiguration, PasswordMode, UserId, secret::InMemorySessionSecretCache,
        session::ProtonAPISession,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct RefreshingAuthClient {
        calls: AtomicUsize,
    }

    #[async_trait::async_trait]
    impl AuthenticationApiClient for RefreshingAuthClient {
        async fn initiate_session(
            &self,
            _username: String,
        ) -> anyhow::Result<SessionInitiationResponse> {
            unimplemented!()
        }

        async fn authenticate(
            &self,
            _initiation_response: SessionInitiationResponse,
            _srp_client_handshake: proton_crypto::srp::ClientProof,
            _username: String,
        ) -> anyhow::Result<AuthenticationResponse> {
            unimplemented!()
        }

        async fn validate_second_factor(
            &self,
            _second_factor_code: String,
        ) -> anyhow::Result<ScopesResponse> {
            unimplemented!()
        }

        async fn end_session(&self) -> anyhow::Result<ApiResponse> {
            unimplemented!()
        }

        async fn end_session_with_token(
            &self,
            _session_id: SessionId,
            _access_token: String,
        ) -> anyhow::Result<ApiResponse> {
            unimplemented!()
        }

        async fn refresh_session(
            &self,
            _session_id: SessionId,
            _access_token: String,
            _refresh_token: String,
        ) -> anyhow::Result<RefreshSessionResponse> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(RefreshSessionResponse {
                access_token: "new-access".to_string(),
                refresh_token: "new-refresh".to_string(),
            })
        }

        async fn get_scopes(&self) -> anyhow::Result<ScopesResponse> {
            unimplemented!()
        }

        async fn get_random_srp_modulus(&self) -> anyhow::Result<ModulusResponse> {
            unimplemented!()
        }
    }

    #[tokio::test]
    async fn token_refresh_publishes_new_tokens() {
        let session_id = "token-refresh-publishes-new-tokens";
        let credential = TokenCredential::new(
            Arc::new(RefreshingAuthClient {
                calls: AtomicUsize::new(0),
            }),
            SessionId::new(session_id.to_string()),
            "old-access".to_string(),
            "old-refresh".to_string(),
        );
        let mut refreshed = credential.subscribe_tokens_refreshed();

        let access = credential
            .get_refreshed_access_token("old-access".to_string())
            .await
            .unwrap();
        let (published_access, published_refresh) = refreshed.recv().await.unwrap();

        assert_eq!(access, "new-access");
        assert_eq!(published_access, "new-access");
        assert_eq!(published_refresh, "new-refresh");
        assert_eq!(credential.get_tokens().await.unwrap().0, "new-access");

        let session = ProtonAPISession::resume(
            SessionId::new(session_id.to_string()),
            "alice@example.test",
            UserId::new("user-id".to_string()),
            "old-access".to_string(),
            "old-refresh".to_string(),
            vec!["full".to_string()],
            false,
            PasswordMode::Single,
            AppVersionConfiguration::new("baryon-test", 0, 1, 0),
            Arc::new(InMemorySessionSecretCache::new()),
        );
        let stored = session.to_stored_credentials().await.unwrap();
        assert_eq!(stored.access_token(), "new-access");
        assert_eq!(stored.refresh_token(), "new-refresh");
    }
}
