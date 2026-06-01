// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for proton-authenticator-gpui.

use crate::api::response::KeySaltListResponse;
use crate::auth::TokenCredential;
use crate::client::send_get_with_token_refresh;
use crate::utils::endpoint;

#[async_trait::async_trait]
pub trait KeysApiClient: Send + Sync {
    async fn get_key_salts(&self) -> anyhow::Result<KeySaltListResponse>;
}

pub struct DefaultKeysApiClient {
    http_client: reqwest::Client,
    base_url: http::Uri,
    token_credential: TokenCredential,
}

impl DefaultKeysApiClient {
    pub fn new_with_token_credential(
        http_client: reqwest::Client,
        base_url: http::Uri,
        token_credential: TokenCredential,
    ) -> Self {
        Self {
            http_client,
            base_url,
            token_credential,
        }
    }
}

#[async_trait::async_trait]
impl KeysApiClient for DefaultKeysApiClient {
    async fn get_key_salts(&self) -> anyhow::Result<KeySaltListResponse> {
        let url = endpoint(&self.base_url, "core/v4/keys/salts")?;
        let response =
            send_get_with_token_refresh(&self.http_client, &self.token_credential, url).await?;
        crate::utils::decode_json::<KeySaltListResponse>(response).await
    }
}
