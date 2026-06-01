// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for proton-authenticator-gpui.

use serde::Deserialize;
use serde::de::Error as _;

use crate::api::ApiResponse;
use crate::auth::TokenCredential;
use crate::client::send_get_with_token_refresh;
use crate::utils::endpoint;

#[async_trait::async_trait]
pub trait UsersApiClient: Send + Sync {
    async fn get_user(&self) -> anyhow::Result<UserResponse>;
}

pub struct DefaultUsersApiClient {
    http_client: reqwest::Client,
    base_url: http::Uri,
    token_credential: TokenCredential,
}

impl DefaultUsersApiClient {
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
impl UsersApiClient for DefaultUsersApiClient {
    async fn get_user(&self) -> anyhow::Result<UserResponse> {
        let url = endpoint(&self.base_url, "core/v4/users")?;
        let response =
            send_get_with_token_refresh(&self.http_client, &self.token_credential, url).await?;
        let body = response.bytes().await?;
        log::debug!("received Proton user response ({} bytes)", body.len());
        Ok(serde_json::from_slice::<UserResponse>(&body)?)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct UserResponse {
    #[serde(rename = "User", alias = "user")]
    pub user: Option<UserDto>,
    #[serde(flatten)]
    pub response: ApiResponse,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UserDto {
    #[serde(rename = "Keys", alias = "keys")]
    pub keys: Vec<UserKeyDto>,

    #[serde(rename = "MaxSpace", alias = "max_space", default)]
    pub max_space: i64,

    #[serde(rename = "UsedSpace", alias = "used_space", default)]
    pub used_space: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UserKeyDto {
    #[serde(rename = "ID", alias = "id")]
    pub id: String,
    #[serde(rename = "PrivateKey", alias = "private_key")]
    pub private_key: String,
    #[serde(
        rename = "Active",
        alias = "active",
        default,
        deserialize_with = "deserialize_boolish"
    )]
    pub is_active: bool,
}

fn deserialize_boolish<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    match value {
        serde_json::Value::Bool(v) => Ok(v),
        serde_json::Value::Number(n) => Ok(n.as_i64().unwrap_or(0) != 0),
        serde_json::Value::String(s) => {
            let lower = s.to_ascii_lowercase();
            if lower == "true" || lower == "yes" {
                return Ok(true);
            }
            if lower == "false" || lower == "no" {
                return Ok(false);
            }
            if let Ok(parsed) = lower.parse::<i64>() {
                return Ok(parsed != 0);
            }
            Err(D::Error::custom("cannot parse boolean-like string"))
        }
        serde_json::Value::Null => Ok(false),
        _ => Err(D::Error::custom(
            "expected bool/int/string for boolean field",
        )),
    }
}
