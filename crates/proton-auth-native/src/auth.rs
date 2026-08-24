// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for Baryon.

use std::sync::Arc;

use http::Uri;
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use serde::Serialize;
use thiserror::Error;
use tokio::sync::{Mutex, RwLock, broadcast};

use crate::{
    SessionId,
    api::{
        ApiResponse, ResponseCode,
        response::{
            AuthenticationResponse, RefreshSessionResponse, ScopesResponse,
            SessionInitiationResponse, SrpUnlockResponse,
        },
    },
    utils::endpoint,
};

#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum TokenRefreshError {
    #[error("Proton refresh token is no longer valid: {details}")]
    ReauthenticationRequired { details: String },
    #[error("failed to send Proton token refresh request: {details}")]
    Network { details: String },
    #[error("Proton token refresh returned server error {status}: {details}")]
    Server { status: StatusCode, details: String },
    #[error("Proton token refresh was rejected with HTTP {status}: {details}")]
    Rejected {
        status: StatusCode,
        response_code: Option<ResponseCode>,
        details: String,
    },
    #[error("invalid Proton token refresh response: {details}")]
    InvalidResponse { details: String },
    #[error("failed to build Proton token refresh request: {details}")]
    InvalidRequest { details: String },
}

impl TokenRefreshError {
    pub fn requires_reauthentication(&self) -> bool {
        matches!(self, Self::ReauthenticationRequired { .. })
    }

    fn from_http_failure(
        status: StatusCode,
        response_code: Option<ResponseCode>,
        details: String,
    ) -> Self {
        if status == StatusCode::UNAUTHORIZED
            || response_code == Some(ResponseCode::InvalidRefreshToken)
        {
            Self::ReauthenticationRequired { details }
        } else if status.is_server_error() {
            Self::Server { status, details }
        } else {
            Self::Rejected {
                status,
                response_code,
                details,
            }
        }
    }
}

#[derive(Clone)]
pub struct TokenCredential {
    session_id: SessionId,
    access_token: String,
    state: Arc<TokenCredentialState>,
}

struct TokenCredentialState {
    client: Arc<dyn AuthenticationApiClient>,
    tokens: RwLock<(String, String)>,
    refresh_lock: Mutex<()>,
    tokens_refreshed_tx: broadcast::Sender<(String, String)>,
}

impl TokenCredential {
    pub fn new(
        client: Arc<dyn AuthenticationApiClient>,
        session_id: SessionId,
        access_token: String,
        refresh_token: String,
    ) -> Self {
        let (tokens_refreshed_tx, _) = broadcast::channel(16);
        let state = Arc::new(TokenCredentialState {
            client,
            tokens: RwLock::new((access_token.clone(), refresh_token)),
            refresh_lock: Mutex::new(()),
            tokens_refreshed_tx,
        });

        Self {
            session_id,
            state,
            access_token,
        }
    }

    pub async fn get_tokens(&self) -> (String, String) {
        self.state.tokens.read().await.clone()
    }

    pub fn subscribe_tokens_refreshed(&self) -> broadcast::Receiver<(String, String)> {
        self.state.tokens_refreshed_tx.subscribe()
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

    pub async fn get_refreshed_access_token(
        &self,
        rejected_access_token: String,
    ) -> Result<String, TokenRefreshError> {
        let (current_access_token, _) = self.get_tokens().await;

        if current_access_token != rejected_access_token {
            return Ok(current_access_token);
        }

        let _refresh_guard = self.state.refresh_lock.lock().await;
        let (current_access_token, current_refresh_token) = self.get_tokens().await;
        if current_access_token != rejected_access_token {
            return Ok(current_access_token);
        }

        let response = self
            .state
            .client
            .refresh_session(
                self.session_id.clone(),
                current_access_token.clone(),
                current_refresh_token,
            )
            .await?;
        if response.access_token.trim().is_empty() || response.refresh_token.trim().is_empty() {
            return Err(TokenRefreshError::InvalidResponse {
                details: "response did not contain both access and refresh tokens".to_string(),
            });
        }
        if response.access_token == current_access_token {
            return Err(TokenRefreshError::InvalidResponse {
                details: "response returned the rejected access token".to_string(),
            });
        }

        let access_token = response.access_token;
        let refresh_token = response.refresh_token;
        *self.state.tokens.write().await = (access_token.clone(), refresh_token.clone());
        self.trigger_tokens_refreshed(access_token.clone(), refresh_token);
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
    ) -> Result<RefreshSessionResponse, TokenRefreshError>;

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
    ) -> Result<RefreshSessionResponse, TokenRefreshError> {
        let request = SessionRefreshRequest {
            refresh_token,
            response_type: "token".to_string(),
            grant_type: "refresh_token".to_string(),
            redirect_uri: self.refresh_redirect_uri.to_string(),
        };

        let endpoint = self.endpoint("auth/v4/refresh").map_err(|error| {
            TokenRefreshError::InvalidRequest {
                details: error.to_string(),
            }
        })?;
        let headers = Self::auth_headers(&session_id, &access_token).map_err(|error| {
            TokenRefreshError::InvalidRequest {
                details: error.to_string(),
            }
        })?;
        let body =
            serde_json::to_vec(&request).map_err(|error| TokenRefreshError::InvalidRequest {
                details: error.to_string(),
            })?;
        let response = self
            .http_client
            .post(endpoint)
            .headers(headers)
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .map_err(|error| TokenRefreshError::Network {
                details: error.to_string(),
            })?;

        let status = response.status();
        let url = response.url().clone();
        let response_body = match response.text().await {
            Ok(body) => body,
            Err(error) if status == StatusCode::UNAUTHORIZED => {
                return Err(TokenRefreshError::ReauthenticationRequired {
                    details: format!(
                        "HTTP {status} from {url}; response body could not be read: {error}"
                    ),
                });
            }
            Err(error) => {
                return Err(TokenRefreshError::Network {
                    details: format!("failed to read HTTP {status} response from {url}: {error}"),
                });
            }
        };

        let api_response = serde_json::from_str::<ApiResponse>(&response_body).ok();
        let response_code = api_response.as_ref().map(ApiResponse::code);
        let safe_body = truncate_error_body(&redact_error_body(&response_body));
        let details = format!("response from {url}: {safe_body}");

        if !status.is_success()
            || api_response
                .as_ref()
                .is_some_and(|response| !response.is_success())
        {
            return Err(TokenRefreshError::from_http_failure(
                status,
                response_code,
                details,
            ));
        }

        serde_json::from_str::<RefreshSessionResponse>(&response_body).map_err(|error| {
            TokenRefreshError::InvalidResponse {
                details: format!("{error}; {details}"),
            }
        })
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::response::{RefreshSessionResponse, ScopesResponse};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Clone)]
    enum RefreshOutcome {
        Success,
        Error(TokenRefreshError),
    }

    struct TestAuthClient {
        calls: AtomicUsize,
        outcome: RefreshOutcome,
    }

    #[async_trait::async_trait]
    impl AuthenticationApiClient for TestAuthClient {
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
        ) -> Result<RefreshSessionResponse, TokenRefreshError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match &self.outcome {
                RefreshOutcome::Success => Ok(RefreshSessionResponse {
                    access_token: "new-access".to_string(),
                    refresh_token: "new-refresh".to_string(),
                }),
                RefreshOutcome::Error(error) => Err(error.clone()),
            }
        }
    }

    fn credential(
        session_id: &str,
        outcome: RefreshOutcome,
    ) -> (TokenCredential, Arc<TestAuthClient>) {
        let client = Arc::new(TestAuthClient {
            calls: AtomicUsize::new(0),
            outcome,
        });
        let credential = TokenCredential::new(
            client.clone(),
            SessionId::new(session_id.to_string()),
            "old-access".to_string(),
            "old-refresh".to_string(),
        );
        (credential, client)
    }

    #[tokio::test]
    async fn token_refresh_publishes_new_tokens() {
        let (credential, client) = credential("publishes", RefreshOutcome::Success);
        let credential_clone = credential.clone();
        let mut refreshed = credential.subscribe_tokens_refreshed();

        let access = credential
            .get_refreshed_access_token("old-access".to_string())
            .await
            .unwrap();
        let (published_access, published_refresh) = refreshed.recv().await.unwrap();

        assert_eq!(access, "new-access");
        assert_eq!(published_access, "new-access");
        assert_eq!(published_refresh, "new-refresh");
        assert_eq!(credential.get_tokens().await.0, "new-access");
        assert_eq!(credential_clone.get_tokens().await.1, "new-refresh");
        assert_eq!(client.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn concurrent_token_refresh_is_performed_once() {
        let (credential, client) = credential("concurrent", RefreshOutcome::Success);

        let (first, second) = tokio::join!(
            credential.get_refreshed_access_token("old-access".to_string()),
            credential.get_refreshed_access_token("old-access".to_string()),
        );

        assert_eq!(first.unwrap(), "new-access");
        assert_eq!(second.unwrap(), "new-access");
        assert_eq!(client.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn failed_refresh_preserves_existing_tokens() {
        let expected = TokenRefreshError::Network {
            details: "connection timed out".to_string(),
        };
        let (credential, client) =
            credential("network-failure", RefreshOutcome::Error(expected.clone()));
        let mut refreshed = credential.subscribe_tokens_refreshed();

        let error = credential
            .get_refreshed_access_token("old-access".to_string())
            .await
            .unwrap_err();

        assert_eq!(error, expected);
        assert!(!error.requires_reauthentication());
        assert_eq!(
            credential.get_tokens().await,
            ("old-access".to_string(), "old-refresh".to_string())
        );
        assert!(matches!(
            refreshed.try_recv(),
            Err(tokio::sync::broadcast::error::TryRecvError::Empty)
        ));
        assert_eq!(client.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn credentials_with_the_same_session_id_do_not_share_stale_tokens() {
        let (first, _) = credential("same-session", RefreshOutcome::Success);
        first
            .get_refreshed_access_token("old-access".to_string())
            .await
            .unwrap();

        let second = TokenCredential::new(
            Arc::new(TestAuthClient {
                calls: AtomicUsize::new(0),
                outcome: RefreshOutcome::Success,
            }),
            SessionId::new("same-session".to_string()),
            "persisted-access".to_string(),
            "persisted-refresh".to_string(),
        );

        assert_eq!(
            second.get_tokens().await,
            (
                "persisted-access".to_string(),
                "persisted-refresh".to_string()
            )
        );
    }

    #[test]
    fn refresh_http_failures_have_typed_terminal_and_transient_categories() {
        let invalid_refresh = TokenRefreshError::from_http_failure(
            StatusCode::UNPROCESSABLE_ENTITY,
            Some(ResponseCode::InvalidRefreshToken),
            "invalid refresh token".to_string(),
        );
        assert!(invalid_refresh.requires_reauthentication());

        let unauthorized = TokenRefreshError::from_http_failure(
            StatusCode::UNAUTHORIZED,
            None,
            "unauthorized".to_string(),
        );
        assert!(unauthorized.requires_reauthentication());

        let server = TokenRefreshError::from_http_failure(
            StatusCode::SERVICE_UNAVAILABLE,
            None,
            "temporarily unavailable".to_string(),
        );
        assert!(matches!(server, TokenRefreshError::Server { .. }));
        assert!(!server.requires_reauthentication());

        let rate_limited = TokenRefreshError::from_http_failure(
            StatusCode::TOO_MANY_REQUESTS,
            None,
            "try later".to_string(),
        );
        assert!(matches!(rate_limited, TokenRefreshError::Rejected { .. }));
        assert!(!rate_limited.requires_reauthentication());
    }
}
