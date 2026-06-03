// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for Baryon.

use crate::secret::SessionSecretCache;
use crate::session::ProtonAPISession;
use crate::users::{DefaultUsersApiClient, UserKeyDto, UserResponse, UsersApiClient};
use proton_rpgp::{AccessKeyInfo, DataEncoding, LockedPrivateKey, PrivateKey};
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
    let mut active_key_count = 0_usize;

    for key in response
        .user
        .ok_or_else(|| anyhow::anyhow!("unable to get keys from user"))?
        .keys
    {
        if !key.is_active {
            continue;
        }

        active_key_found = true;
        active_key_count += 1;

        let locked_key = LockedPrivateKey::import(key.private_key.as_bytes(), DataEncoding::Auto)?;
        if !locked_key.is_locked() {
            unlocked.push(locked_key.unlock(&[])?);
            continue;
        }

        let lookup_ids = user_key_passphrase_lookup_ids(&key, &locked_key);
        let mut candidate_passphrases = Vec::new();
        for lookup_id in &lookup_ids {
            if let Some(passphrase) = session_secrets
                .try_get_account_key_passphrase(lookup_id)
                .await?
            {
                push_unique_passphrase(&mut candidate_passphrases, passphrase);
            }
        }
        for passphrase in session_secrets
            .try_get_all_account_key_passphrases()
            .await?
        {
            push_unique_passphrase(&mut candidate_passphrases, passphrase);
        }
        if let Some(passphrase) = session_secrets
            .try_get_fallback_account_key_passphrase()
            .await?
        {
            push_unique_passphrase(&mut candidate_passphrases, passphrase);
        }

        if candidate_passphrases.is_empty() {
            log::debug!("unable to locate passphrase for an active Proton user key");
            continue;
        }

        let mut key_unlocked = false;
        for passphrase in candidate_passphrases {
            match locked_key.unlock(&passphrase) {
                Ok(unlocked_user_key) => {
                    for lookup_id in &lookup_ids {
                        session_secrets
                            .set_account_key_passphrase(lookup_id, &passphrase)
                            .await?;
                    }
                    unlocked.push(unlocked_user_key);
                    key_unlocked = true;
                    break;
                }
                Err(error) => {
                    log::debug!(
                        "candidate passphrase did not unlock an active Proton user key: {error}"
                    );
                }
            }
        }

        if !key_unlocked {
            log::warn!("unable to unlock an active Proton user key with provided password");
        }
    }

    log::info!(
        "unlocked {}/{} active Proton user key(s)",
        unlocked.len(),
        active_key_count
    );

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

fn user_key_passphrase_lookup_ids(key: &UserKeyDto, locked_key: &LockedPrivateKey) -> Vec<String> {
    let mut ids = Vec::new();
    push_unique_id(&mut ids, key.id.clone());
    push_unique_id(&mut ids, locked_key.key_id().to_string());
    push_unique_id(&mut ids, locked_key.fingerprint().to_string());
    for key_id in locked_key.key_ids() {
        push_unique_id(&mut ids, key_id.to_string());
    }
    for fingerprint in locked_key.fingerprints() {
        push_unique_id(&mut ids, fingerprint.to_string());
    }
    for fingerprint in locked_key.fingerprints_sha256() {
        push_unique_id(&mut ids, fingerprint.to_string());
    }
    ids
}

fn push_unique_id(ids: &mut Vec<String>, id: String) {
    if !ids.contains(&id) {
        ids.push(id);
    }
}

fn push_unique_passphrase(passphrases: &mut Vec<Vec<u8>>, passphrase: Vec<u8>) {
    if !passphrases.iter().any(|candidate| candidate == &passphrase) {
        passphrases.push(passphrase);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secret::InMemorySessionSecretCache;
    use proton_rpgp::{KeyGenerationType, KeyGenerator, Profile};

    fn unlocked_private_key_armored() -> String {
        let key = KeyGenerator::default()
            .with_user_id("Test", "test@example.test")
            .with_key_type(KeyGenerationType::ECC)
            .generate()
            .unwrap();
        String::from_utf8(key.export_unlocked(DataEncoding::Armored).unwrap()).unwrap()
    }

    fn locked_private_key_armored(passphrase: &[u8]) -> String {
        let key = KeyGenerator::default()
            .with_user_id("Test", "test@example.test")
            .with_key_type(KeyGenerationType::ECC)
            .generate()
            .unwrap();
        String::from_utf8(
            key.export(&Profile::default(), passphrase, DataEncoding::Armored)
                .unwrap(),
        )
        .unwrap()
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

    #[tokio::test]
    async fn user_keys_unlock_with_unsalted_fallback_passphrase() {
        let cache = InMemorySessionSecretCache::new();
        cache
            .set_fallback_account_key_passphrase(b"raw-passphrase")
            .await
            .unwrap();
        let response: UserResponse = serde_json::from_value(serde_json::json!({
            "Code": 1000,
            "User": {
                "Keys": [
                    {
                        "ID": "active",
                        "PrivateKey": locked_private_key_armored(b"raw-passphrase"),
                        "Active": 1
                    }
                ]
            }
        }))
        .unwrap();

        let keys = unlock_user_keys_from_response(response, &cache)
            .await
            .unwrap();

        assert_eq!(keys.len(), 1);
        assert_eq!(
            cache
                .try_get_account_key_passphrase("active")
                .await
                .unwrap(),
            Some(b"raw-passphrase".to_vec())
        );
    }

    #[tokio::test]
    async fn user_keys_unlock_with_unmatched_salt_id_passphrase() {
        let cache = InMemorySessionSecretCache::new();
        cache
            .set_account_key_passphrase("salt-id-that-does-not-match-user-key", b"derived")
            .await
            .unwrap();
        let response: UserResponse = serde_json::from_value(serde_json::json!({
            "Code": 1000,
            "User": {
                "Keys": [
                    {
                        "ID": "active",
                        "PrivateKey": locked_private_key_armored(b"derived"),
                        "Active": 1
                    }
                ]
            }
        }))
        .unwrap();

        let keys = unlock_user_keys_from_response(response, &cache)
            .await
            .unwrap();

        assert_eq!(keys.len(), 1);
        assert_eq!(
            cache
                .try_get_account_key_passphrase("active")
                .await
                .unwrap(),
            Some(b"derived".to_vec())
        );
    }
}
