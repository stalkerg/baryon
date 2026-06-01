// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for proton-authenticator-gpui.

use crate::secret::SessionSecretCache;
use crate::session::ProtonAPISession;
use crate::users::{DefaultUsersApiClient, UserResponse, UsersApiClient};
use proton_rpgp::{DataEncoding, PrivateKey};
use std::sync::Arc;
use tokio::sync::RwLock;

pub struct ProtonAccountClient {
    users: Arc<dyn UsersApiClient>,
    session_secrets: Arc<dyn SessionSecretCache>,
    unlocked_user_keys: RwLock<Option<Vec<PrivateKey>>>,
}

impl ProtonAccountClient {
    pub fn new(session: &ProtonAPISession) -> Self {
        Self {
            users: Arc::new(DefaultUsersApiClient::new_with_token_credential(
                session.http_client.clone(),
                session.client_config.base_url.clone(),
                session.token_credential.clone(),
            )),
            session_secrets: session.session_secret_cache.clone(),
            unlocked_user_keys: RwLock::new(None),
        }
    }

    pub async fn get_user_keys(&self) -> anyhow::Result<Vec<PrivateKey>> {
        if let Some(keys) = self.unlocked_user_keys.read().await.clone() {
            return Ok(keys);
        }

        let response = self.users.get_user().await?;
        let unlocked =
            unlock_user_keys_from_response(response, self.session_secrets.as_ref()).await?;
        *self.unlocked_user_keys.write().await = Some(unlocked.clone());
        Ok(unlocked)
    }

    #[allow(dead_code)]
    pub async fn get_user_storage_info(&self) -> anyhow::Result<(i64, i64)> {
        let response = self.users.get_user().await?;
        let user = response
            .user
            .ok_or_else(|| anyhow::anyhow!("unable to get user info"))?;
        Ok((user.used_space, user.max_space))
    }
}

async fn unlock_user_keys_from_response(
    response: UserResponse,
    session_secrets: &dyn SessionSecretCache,
) -> anyhow::Result<Vec<PrivateKey>> {
    let mut unlocked = Vec::new();
    let mut active_key_found = false;

    for key in response
        .user
        .ok_or_else(|| anyhow::anyhow!("unable to get keys from user"))?
        .keys
    {
        if !key.is_active {
            continue;
        }

        active_key_found = true;

        if let Ok(unlocked_user_key) =
            PrivateKey::import_unlocked(key.private_key.as_bytes(), DataEncoding::Auto)
        {
            unlocked.push(unlocked_user_key);
            continue;
        }

        let Some(passphrase) = session_secrets
            .try_get_account_key_passphrase(&key.id)
            .await?
        else {
            log::warn!("unable to locate passphrase for user key {}", key.id);
            continue;
        };

        let unlocked_user_key =
            PrivateKey::import(key.private_key.as_bytes(), &passphrase, DataEncoding::Auto)?;
        unlocked.push(unlocked_user_key);
    }

    if unlocked.is_empty() {
        anyhow::bail!(
            "{}",
            if active_key_found {
                "At least one active user key exists, but none could be unlocked"
            } else {
                "No active user key found"
            }
        );
    }

    Ok(unlocked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secret::InMemorySessionSecretCache;
    use proton_rpgp::{KeyGenerationType, KeyGenerator};

    fn unlocked_private_key_armored() -> String {
        let key = KeyGenerator::default()
            .with_user_id("Test", "test@example.test")
            .with_key_type(KeyGenerationType::ECC)
            .generate()
            .unwrap();
        String::from_utf8(key.export_unlocked(DataEncoding::Armored).unwrap()).unwrap()
    }

    #[tokio::test]
    async fn user_keys_fetch_mapping_ignores_inactive_keys_and_imports_unlocked_keys() {
        let response: UserResponse = serde_json::from_value(serde_json::json!({
            "Code": 1000,
            "User": {
                "Keys": [
                    { "ID": "inactive", "PrivateKey": "not-a-key", "Active": 0 },
                    { "ID": "active", "PrivateKey": unlocked_private_key_armored(), "Active": 1 }
                ]
            }
        }))
        .unwrap();

        let keys = unlock_user_keys_from_response(response, &InMemorySessionSecretCache::new())
            .await
            .unwrap();

        assert_eq!(keys.len(), 1);
    }
}
