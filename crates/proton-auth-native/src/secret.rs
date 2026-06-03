// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for Baryon.

use dashmap::DashMap;
use std::sync::Mutex;

#[async_trait::async_trait]
pub trait SessionSecretCache: Send + Sync {
    async fn set_account_key_passphrase(
        &self,
        key_id: &str,
        passphrase: &[u8],
    ) -> anyhow::Result<()>;

    async fn try_get_account_key_passphrase(&self, key_id: &str)
    -> anyhow::Result<Option<Vec<u8>>>;

    async fn try_get_all_account_key_passphrases(&self) -> anyhow::Result<Vec<Vec<u8>>>;

    async fn set_fallback_account_key_passphrase(&self, passphrase: &[u8]) -> anyhow::Result<()>;

    async fn try_get_fallback_account_key_passphrase(&self) -> anyhow::Result<Option<Vec<u8>>>;

    async fn clear_fallback_account_key_passphrase(&self) -> anyhow::Result<()>;
}

/// Process-local cache for key passphrases derived from the user's Proton data password.
#[derive(Default)]
pub struct InMemorySessionSecretCache {
    account_key_passphrases: DashMap<String, Vec<u8>>,
    fallback_account_key_passphrase: Mutex<Option<Vec<u8>>>,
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

    async fn try_get_all_account_key_passphrases(&self) -> anyhow::Result<Vec<Vec<u8>>> {
        let mut passphrases = Vec::new();
        for value in self.account_key_passphrases.iter() {
            let passphrase = value.value().clone();
            if !passphrases
                .iter()
                .any(|candidate: &Vec<u8>| candidate == &passphrase)
            {
                passphrases.push(passphrase);
            }
        }
        Ok(passphrases)
    }

    async fn set_fallback_account_key_passphrase(&self, passphrase: &[u8]) -> anyhow::Result<()> {
        *self
            .fallback_account_key_passphrase
            .lock()
            .expect("fallback passphrase lock poisoned") = Some(passphrase.to_vec());
        Ok(())
    }

    async fn try_get_fallback_account_key_passphrase(&self) -> anyhow::Result<Option<Vec<u8>>> {
        Ok(self
            .fallback_account_key_passphrase
            .lock()
            .expect("fallback passphrase lock poisoned")
            .clone())
    }

    async fn clear_fallback_account_key_passphrase(&self) -> anyhow::Result<()> {
        *self
            .fallback_account_key_passphrase
            .lock()
            .expect("fallback passphrase lock poisoned") = None;
        Ok(())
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
        assert_eq!(
            cache.try_get_all_account_key_passphrases().await.unwrap(),
            vec![vec![1, 2, 3]]
        );
        assert!(
            cache
                .try_get_fallback_account_key_passphrase()
                .await
                .unwrap()
                .is_none()
        );
        cache
            .set_fallback_account_key_passphrase(b"raw-passphrase")
            .await
            .unwrap();
        assert_eq!(
            cache
                .try_get_fallback_account_key_passphrase()
                .await
                .unwrap(),
            Some(b"raw-passphrase".to_vec())
        );
        cache.clear_fallback_account_key_passphrase().await.unwrap();
        assert!(
            cache
                .try_get_fallback_account_key_passphrase()
                .await
                .unwrap()
                .is_none()
        );
    }
}
