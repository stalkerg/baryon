// SPDX-License-Identifier: GPL-3.0-only

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use proton_auth_native::auth::TokenRefreshError;
use proton_auth_native::http::{ProtonHttpError, ensure_successful_response};
use proton_auth_native::session::ProtonAPISession;
use reqwest::{Method, StatusCode, Url};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::HashSet;
use thiserror::Error;

const DEFAULT_AUTHENTICATOR_API_BASE: &str = "https://authenticator.proton.me/api/";
const PROTON_SUCCESS_CODE: u16 = 1000;

#[derive(Debug, Error)]
pub enum AuthenticatorApiError {
    #[error("invalid authenticator API URL: {0}")]
    InvalidApiUrl(String),
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Proton HTTP error: {0}")]
    ProtonHttp(#[from] ProtonHttpError),
    #[error("Proton token refresh error: {0}")]
    TokenRefresh(#[from] TokenRefreshError),
    #[error("base64 error: {0}")]
    Base64(#[from] base64::DecodeError),
    #[error("unexpected Proton response code: {0}")]
    UnexpectedResponseCode(u16),
    #[error(
        "Authenticator entry total changed during pagination: expected {expected}, received {actual}"
    )]
    PaginationTotalChanged { expected: usize, actual: usize },
    #[error("incomplete Authenticator entry pagination: expected {expected}, received {actual}")]
    IncompletePagination { expected: usize, actual: usize },
    #[error("Authenticator entry pagination repeated its continuation cursor")]
    RepeatedPaginationCursor,
    #[error("Authenticator entry pagination returned duplicate entry ID: {0}")]
    DuplicateEntryId(String),
}

impl AuthenticatorApiError {
    pub fn requires_proton_reauthentication(&self) -> bool {
        matches!(
            self,
            Self::TokenRefresh(error) if error.requires_reauthentication()
        ) || matches!(self, Self::ProtonHttp(error) if error.requires_reauthentication())
    }
}

#[derive(Clone)]
pub struct AuthenticatorApiClient {
    base_url: Url,
}

impl Default for AuthenticatorApiClient {
    fn default() -> Self {
        Self::new(DEFAULT_AUTHENTICATOR_API_BASE).expect("default Authenticator API URL is valid")
    }
}

impl AuthenticatorApiClient {
    pub fn new(base_url: &str) -> Result<Self, AuthenticatorApiError> {
        Ok(Self {
            base_url: Url::parse(base_url)
                .map_err(|err| AuthenticatorApiError::InvalidApiUrl(err.to_string()))?,
        })
    }

    pub async fn get_keys(
        &self,
        session: &ProtonAPISession,
    ) -> Result<Vec<RemoteAuthenticatorKey>, AuthenticatorApiError> {
        let response: GetKeysResponse = self
            .send_json(
                session,
                Method::GET,
                "authenticator/v1/key",
                Option::<&()>::None,
                None,
            )
            .await?;
        ensure_success(response.code)?;
        Ok(response.keys.keys)
    }

    pub async fn store_key(
        &self,
        session: &ProtonAPISession,
        encrypted_key: String,
    ) -> Result<RemoteAuthenticatorKey, AuthenticatorApiError> {
        let body = StoreKeyRequest { key: encrypted_key };
        let response: StoreKeyResponse = self
            .send_json(
                session,
                Method::POST,
                "authenticator/v1/key",
                Some(&body),
                None,
            )
            .await?;
        ensure_success(response.code)?;
        Ok(response.key)
    }

    pub async fn get_entries_page(
        &self,
        session: &ProtonAPISession,
        since: Option<&str>,
    ) -> Result<RemoteEntriesPage, AuthenticatorApiError> {
        let query = since.map(|value| vec![("Since", value.to_string())]);
        let response: GetEntriesResponse = self
            .send_json(
                session,
                Method::GET,
                "authenticator/v1/entry",
                Option::<&()>::None,
                query,
            )
            .await?;
        ensure_success(response.code)?;
        Ok(response.entries)
    }

    pub async fn get_all_entries(
        &self,
        session: &ProtonAPISession,
    ) -> Result<Vec<RemoteAuthenticatorEntry>, AuthenticatorApiError> {
        let mut pagination = EntryPagination::default();
        let mut cursor = None;
        loop {
            let page = self.get_entries_page(session, cursor.as_deref()).await?;
            match pagination.add_page(page)? {
                Some(next_cursor) => cursor = Some(next_cursor),
                None => return Ok(pagination.entries),
            }
        }
    }

    pub async fn create_entries(
        &self,
        session: &ProtonAPISession,
        encrypted_entries: Vec<Vec<u8>>,
        key_id: String,
    ) -> Result<Vec<RemoteAuthenticatorEntry>, AuthenticatorApiError> {
        let body = CreateEntriesRequest {
            entries: encrypted_entries
                .into_iter()
                .map(|content| CreateEntryRequest {
                    authenticator_key_id: key_id.clone(),
                    content: BASE64.encode(content),
                    content_format_version: 1,
                })
                .collect(),
        };
        let response: BulkEntriesResponse = self
            .send_json(
                session,
                Method::POST,
                "authenticator/v1/entry/bulk",
                Some(&body),
                None,
            )
            .await?;
        ensure_success(response.code)?;
        Ok(response.entries)
    }

    pub async fn update_entries(
        &self,
        session: &ProtonAPISession,
        updates: Vec<RemoteEntryUpdate>,
    ) -> Result<Vec<RemoteAuthenticatorEntry>, AuthenticatorApiError> {
        let body = UpdateEntriesRequest { entries: updates };
        let response: BulkEntriesResponse = self
            .send_json(
                session,
                Method::PUT,
                "authenticator/v1/entry/bulk",
                Some(&body),
                None,
            )
            .await?;
        ensure_success(response.code)?;
        Ok(response.entries)
    }

    pub async fn delete_entries(
        &self,
        session: &ProtonAPISession,
        entry_ids: Vec<String>,
    ) -> Result<(), AuthenticatorApiError> {
        let body = DeleteEntriesRequest { entry_ids };
        let response: ProtonSuccessResponse = self
            .send_json(
                session,
                Method::DELETE,
                "authenticator/v1/entry/bulk",
                Some(&body),
                None,
            )
            .await?;
        ensure_success(response.code)
    }

    pub async fn reorder_entry(
        &self,
        session: &ProtonAPISession,
        entry_id: &str,
        after_id: Option<String>,
    ) -> Result<(), AuthenticatorApiError> {
        let body = ReorderEntryRequest { after_id };
        let path = format!("authenticator/v1/entry/{entry_id}/order");
        let response: ProtonSuccessResponse = self
            .send_json(session, Method::PUT, &path, Some(&body), None)
            .await?;
        ensure_success(response.code)
    }

    async fn send_json<T, B>(
        &self,
        session: &ProtonAPISession,
        method: Method,
        path: &str,
        body: Option<&B>,
        query: Option<Vec<(&str, String)>>,
    ) -> Result<T, AuthenticatorApiError>
    where
        T: DeserializeOwned,
        B: Serialize + ?Sized,
    {
        let (access_token, _) = session.token_credential.get_tokens().await;
        let first = self
            .build_request(
                session,
                method.clone(),
                path,
                &access_token,
                body,
                query.as_ref(),
            )?
            .send()
            .await?;

        let response = if first.status() == StatusCode::UNAUTHORIZED {
            let refreshed = session
                .token_credential
                .get_refreshed_access_token(access_token)
                .await?;
            self.build_request(session, method, path, &refreshed, body, query.as_ref())?
                .send()
                .await?
        } else {
            first
        };
        let response = ensure_successful_response(response).await?;

        Ok(response.json::<T>().await?)
    }

    fn build_request<B>(
        &self,
        session: &ProtonAPISession,
        method: Method,
        path: &str,
        access_token: &str,
        body: Option<&B>,
        query: Option<&Vec<(&str, String)>>,
    ) -> Result<reqwest::RequestBuilder, AuthenticatorApiError>
    where
        B: Serialize + ?Sized,
    {
        let mut url = self
            .base_url
            .join(path)
            .map_err(|err| AuthenticatorApiError::InvalidApiUrl(err.to_string()))?;
        if let Some(query) = query {
            for (key, value) in query {
                url.query_pairs_mut().append_pair(key, value);
            }
        }

        let mut request = session
            .http_client
            .request(method, url)
            .bearer_auth(access_token)
            .header("x-pm-uid", session.session_id.raw());
        if let Some(body) = body {
            request = request.json(body);
        }
        Ok(request)
    }
}

#[derive(Default)]
struct EntryPagination {
    entries: Vec<RemoteAuthenticatorEntry>,
    expected_total: Option<usize>,
    seen_cursors: HashSet<String>,
    seen_entry_ids: HashSet<String>,
}

impl EntryPagination {
    fn add_page(
        &mut self,
        page: RemoteEntriesPage,
    ) -> Result<Option<String>, AuthenticatorApiError> {
        let total = page.total as usize;
        if let Some(expected) = self.expected_total {
            if expected != total {
                return Err(AuthenticatorApiError::PaginationTotalChanged {
                    expected,
                    actual: total,
                });
            }
        } else {
            self.expected_total = Some(total);
        }

        let page_is_empty = page.entries.is_empty();
        for entry in &page.entries {
            if !self.seen_entry_ids.insert(entry.entry_id.clone()) {
                return Err(AuthenticatorApiError::DuplicateEntryId(
                    entry.entry_id.clone(),
                ));
            }
        }
        self.entries.extend(page.entries);

        let actual = self.entries.len();
        if actual > total {
            return Err(AuthenticatorApiError::IncompletePagination {
                expected: total,
                actual,
            });
        }
        if actual == total {
            return Ok(None);
        }

        let Some(cursor) = page.last_id.filter(|value| !value.is_empty()) else {
            return Err(AuthenticatorApiError::IncompletePagination {
                expected: total,
                actual,
            });
        };
        if page_is_empty || !self.seen_cursors.insert(cursor.clone()) {
            return if page_is_empty {
                Err(AuthenticatorApiError::IncompletePagination {
                    expected: total,
                    actual,
                })
            } else {
                Err(AuthenticatorApiError::RepeatedPaginationCursor)
            };
        }

        Ok(Some(cursor))
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct RemoteAuthenticatorKey {
    #[serde(rename = "Key")]
    pub key: String,
    #[serde(rename = "KeyID")]
    pub key_id: String,
    #[serde(rename = "UserKeyID")]
    pub user_key_id: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct RemoteAuthenticatorEntry {
    #[serde(rename = "EntryID")]
    pub entry_id: String,
    #[serde(rename = "AuthenticatorKeyID")]
    pub authenticator_key_id: String,
    #[serde(rename = "Revision")]
    pub revision: u32,
    #[serde(rename = "ContentFormatVersion")]
    pub content_format_version: u32,
    #[serde(rename = "Content")]
    pub content: String,
    #[serde(rename = "Flags")]
    pub flags: u32,
    #[serde(rename = "CreateTime")]
    pub create_time: i64,
    #[serde(rename = "ModifyTime")]
    pub modify_time: i64,
}

impl RemoteAuthenticatorEntry {
    pub fn encrypted_content(&self) -> Result<Vec<u8>, AuthenticatorApiError> {
        Ok(BASE64.decode(self.content.as_bytes())?)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct RemoteEntriesPage {
    #[serde(rename = "Entries")]
    pub entries: Vec<RemoteAuthenticatorEntry>,
    #[serde(rename = "Total")]
    pub total: u32,
    #[serde(rename = "LastID")]
    pub last_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Eq, PartialEq)]
pub struct RemoteEntryUpdate {
    #[serde(rename = "EntryID")]
    pub entry_id: String,
    #[serde(rename = "AuthenticatorKeyID")]
    pub authenticator_key_id: String,
    #[serde(rename = "Content")]
    pub content: String,
    #[serde(rename = "ContentFormatVersion")]
    pub content_format_version: u32,
    #[serde(rename = "LastRevision")]
    pub last_revision: u32,
}

impl RemoteEntryUpdate {
    pub fn new(
        entry_id: String,
        authenticator_key_id: String,
        encrypted_content: Vec<u8>,
        last_revision: u32,
    ) -> Self {
        Self {
            entry_id,
            authenticator_key_id,
            content: BASE64.encode(encrypted_content),
            content_format_version: 1,
            last_revision,
        }
    }
}

#[derive(Debug, Deserialize)]
struct ProtonSuccessResponse {
    #[serde(rename = "Code")]
    code: u16,
}

#[derive(Debug, Deserialize)]
struct GetKeysResponse {
    #[serde(rename = "Code")]
    code: u16,
    #[serde(rename = "Keys")]
    keys: AuthenticatorKeysResponse,
}

#[derive(Debug, Deserialize)]
struct AuthenticatorKeysResponse {
    #[serde(rename = "Keys")]
    keys: Vec<RemoteAuthenticatorKey>,
}

#[derive(Debug, Deserialize)]
struct StoreKeyResponse {
    #[serde(rename = "Code")]
    code: u16,
    #[serde(rename = "Key")]
    key: RemoteAuthenticatorKey,
}

#[derive(Debug, Deserialize)]
struct GetEntriesResponse {
    #[serde(rename = "Code")]
    code: u16,
    #[serde(rename = "Entries")]
    entries: RemoteEntriesPage,
}

#[derive(Debug, Deserialize)]
struct BulkEntriesResponse {
    #[serde(rename = "Code")]
    code: u16,
    #[serde(rename = "Entries")]
    entries: Vec<RemoteAuthenticatorEntry>,
}

#[derive(Debug, Serialize)]
struct StoreKeyRequest {
    #[serde(rename = "Key")]
    key: String,
}

#[derive(Debug, Serialize)]
struct CreateEntriesRequest {
    #[serde(rename = "Entries")]
    entries: Vec<CreateEntryRequest>,
}

#[derive(Debug, Serialize)]
struct CreateEntryRequest {
    #[serde(rename = "AuthenticatorKeyID")]
    authenticator_key_id: String,
    #[serde(rename = "Content")]
    content: String,
    #[serde(rename = "ContentFormatVersion")]
    content_format_version: u32,
}

#[derive(Debug, Serialize)]
struct UpdateEntriesRequest {
    #[serde(rename = "Entries")]
    entries: Vec<RemoteEntryUpdate>,
}

#[derive(Debug, Serialize)]
struct DeleteEntriesRequest {
    #[serde(rename = "EntryIDs")]
    entry_ids: Vec<String>,
}

#[derive(Debug, Serialize)]
struct ReorderEntryRequest {
    #[serde(rename = "AfterID")]
    after_id: Option<String>,
}

fn ensure_success(code: u16) -> Result<(), AuthenticatorApiError> {
    if code == PROTON_SUCCESS_CODE {
        Ok(())
    } else {
        Err(AuthenticatorApiError::UnexpectedResponseCode(code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proton_auth_native::{
        AppVersionConfiguration, PasswordMode, client::ProtonClientOptions, ser::StoredCredentials,
        session::ProtonAPISession,
    };
    use serde_json::json;

    fn remote_entry(entry_id: &str) -> RemoteAuthenticatorEntry {
        RemoteAuthenticatorEntry {
            entry_id: entry_id.to_string(),
            authenticator_key_id: "key-id".to_string(),
            revision: 1,
            content_format_version: 1,
            content: "AQID".to_string(),
            flags: 0,
            create_time: 10,
            modify_time: 20,
        }
    }

    #[test]
    fn create_entries_request_uses_proton_shape_and_base64_content() {
        let request = CreateEntriesRequest {
            entries: vec![CreateEntryRequest {
                authenticator_key_id: "key-id".to_string(),
                content: BASE64.encode([1_u8, 2, 3]),
                content_format_version: 1,
            }],
        };

        assert_eq!(
            serde_json::to_value(request).unwrap(),
            json!({
                "Entries": [{
                    "AuthenticatorKeyID": "key-id",
                    "Content": "AQID",
                    "ContentFormatVersion": 1
                }]
            })
        );
    }

    #[test]
    fn bulk_response_requires_entry_metadata() {
        assert!(serde_json::from_value::<BulkEntriesResponse>(json!({ "Code": 1000 })).is_err());
    }

    #[test]
    fn update_entry_constructor_encodes_content_and_revision() {
        let update = RemoteEntryUpdate::new(
            "entry-id".to_string(),
            "key-id".to_string(),
            vec![4_u8, 5, 6],
            7,
        );

        assert_eq!(
            serde_json::to_value(update).unwrap(),
            json!({
                "EntryID": "entry-id",
                "AuthenticatorKeyID": "key-id",
                "Content": "BAUG",
                "ContentFormatVersion": 1,
                "LastRevision": 7
            })
        );
    }

    #[test]
    fn reorder_entry_request_uses_nullable_after_id() {
        assert_eq!(
            serde_json::to_value(ReorderEntryRequest {
                after_id: Some("previous-entry-id".to_string()),
            })
            .unwrap(),
            json!({ "AfterID": "previous-entry-id" })
        );
        assert_eq!(
            serde_json::to_value(ReorderEntryRequest { after_id: None }).unwrap(),
            json!({ "AfterID": null })
        );
    }

    #[test]
    fn remote_entry_decodes_base64_content() {
        let entry = remote_entry("entry-id");

        assert_eq!(entry.encrypted_content().unwrap(), vec![1, 2, 3]);
    }

    #[test]
    fn entry_pagination_collects_all_pages_using_total() {
        let mut pagination = EntryPagination::default();

        assert_eq!(
            pagination
                .add_page(RemoteEntriesPage {
                    entries: vec![remote_entry("entry-1")],
                    total: 2,
                    last_id: Some("cursor-1".to_string()),
                })
                .unwrap()
                .as_deref(),
            Some("cursor-1")
        );
        assert_eq!(
            pagination
                .add_page(RemoteEntriesPage {
                    entries: vec![remote_entry("entry-2")],
                    total: 2,
                    last_id: Some("cursor-2".to_string()),
                })
                .unwrap(),
            None
        );
        assert_eq!(pagination.entries.len(), 2);
    }

    #[test]
    fn entry_pagination_rejects_missing_page_before_total() {
        let mut pagination = EntryPagination::default();

        let error = pagination
            .add_page(RemoteEntriesPage {
                entries: vec![remote_entry("entry-1")],
                total: 2,
                last_id: None,
            })
            .unwrap_err();

        assert!(matches!(
            error,
            AuthenticatorApiError::IncompletePagination {
                expected: 2,
                actual: 1
            }
        ));
    }

    #[test]
    fn entry_pagination_rejects_changed_total_and_repeated_cursor() {
        let mut changed_total = EntryPagination::default();
        changed_total
            .add_page(RemoteEntriesPage {
                entries: vec![remote_entry("entry-1")],
                total: 3,
                last_id: Some("cursor".to_string()),
            })
            .unwrap();
        let error = changed_total
            .add_page(RemoteEntriesPage {
                entries: vec![remote_entry("entry-2")],
                total: 4,
                last_id: Some("cursor-2".to_string()),
            })
            .unwrap_err();
        assert!(matches!(
            error,
            AuthenticatorApiError::PaginationTotalChanged {
                expected: 3,
                actual: 4
            }
        ));

        let mut repeated_cursor = EntryPagination::default();
        repeated_cursor
            .add_page(RemoteEntriesPage {
                entries: vec![remote_entry("entry-1")],
                total: 3,
                last_id: Some("cursor".to_string()),
            })
            .unwrap();
        let error = repeated_cursor
            .add_page(RemoteEntriesPage {
                entries: vec![remote_entry("entry-2")],
                total: 3,
                last_id: Some("cursor".to_string()),
            })
            .unwrap_err();
        assert!(matches!(
            error,
            AuthenticatorApiError::RepeatedPaginationCursor
        ));
    }

    #[test]
    fn entry_pagination_rejects_duplicate_remote_ids() {
        let mut pagination = EntryPagination::default();
        pagination
            .add_page(RemoteEntriesPage {
                entries: vec![remote_entry("entry-1")],
                total: 2,
                last_id: Some("cursor".to_string()),
            })
            .unwrap();

        let error = pagination
            .add_page(RemoteEntriesPage {
                entries: vec![remote_entry("entry-1")],
                total: 2,
                last_id: None,
            })
            .unwrap_err();

        assert!(matches!(
            error,
            AuthenticatorApiError::DuplicateEntryId(id) if id == "entry-1"
        ));
    }

    #[test]
    fn non_success_code_is_rejected() {
        assert!(ensure_success(1000).is_ok());
        assert!(matches!(
            ensure_success(2500),
            Err(AuthenticatorApiError::UnexpectedResponseCode(2500))
        ));
    }

    #[test]
    fn request_builder_sets_authorization_and_uid_headers() {
        let client = AuthenticatorApiClient::default();
        let session = ProtonAPISession::from_stored_credentials(
            StoredCredentials::new(
                "session-id".to_string(),
                "alice@example.test".to_string(),
                "user-id".to_string(),
                "stored-access".to_string(),
                "stored-refresh".to_string(),
                vec!["full".to_string()],
                false,
                PasswordMode::Single,
            ),
            AppVersionConfiguration::new("baryon", 0, 1, 0),
            ProtonClientOptions::default(),
        );

        let request = client
            .build_request(
                &session,
                Method::GET,
                "authenticator/v1/key",
                "access-token",
                Option::<&()>::None,
                None,
            )
            .unwrap()
            .build()
            .unwrap();

        assert_eq!(
            request
                .headers()
                .get(reqwest::header::AUTHORIZATION)
                .unwrap(),
            "Bearer access-token"
        );
        assert_eq!(request.headers().get("x-pm-uid").unwrap(), "session-id");
    }
}
