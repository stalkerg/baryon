// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for proton-authenticator-gpui.

use dashmap::DashMap;

#[async_trait::async_trait]
pub trait SessionSecretCache: Send + Sync {
    async fn set_account_key_passphrase(
        &self,
        key_id: &str,
        passphrase: &[u8],
    ) -> anyhow::Result<()>;

    async fn try_get_account_key_passphrase(&self, key_id: &str)
    -> anyhow::Result<Option<Vec<u8>>>;
}

/// Process-local cache for key passphrases derived from the user's Proton data password.
#[derive(Default)]
pub struct InMemorySessionSecretCache {
    account_key_passphrases: DashMap<String, Vec<u8>>,
}

impl InMemorySessionSecretCache {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl SessionSecretCache for InMemorySessionSecretCache {
    async fn set_account_key_passphrase(
        &self,
        key_id: &str,
        passphrase: &[u8],
    ) -> anyhow::Result<()> {
        self.account_key_passphrases
            .insert(key_id.to_string(), passphrase.to_vec());
        Ok(())
    }

    async fn try_get_account_key_passphrase(
        &self,
        key_id: &str,
    ) -> anyhow::Result<Option<Vec<u8>>> {
        Ok(self
            .account_key_passphrases
            .get(key_id)
            .map(|value| value.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn session_secret_cache_round_trips_passphrases() {
        let cache = InMemorySessionSecretCache::new();
        assert!(
            cache
                .try_get_account_key_passphrase("key")
                .await
                .unwrap()
                .is_none()
        );
        cache
            .set_account_key_passphrase("key", &[1, 2, 3])
            .await
            .unwrap();
        assert_eq!(
            cache.try_get_account_key_passphrase("key").await.unwrap(),
            Some(vec![1, 2, 3])
        );
    }
}
