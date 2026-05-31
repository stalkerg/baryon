// SPDX-License-Identifier: GPL-3.0-only

use keyring_core::Entry;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SecretStoreError {
    #[error("keyring error: {0}")]
    Keyring(String),
    #[error("secret not found")]
    NotFound,
}

pub trait SecretStore: Send + Sync {
    fn set_secret(&self, key_id: &str, secret: &[u8]) -> Result<(), SecretStoreError>;
    fn get_secret(&self, key_id: &str) -> Result<Vec<u8>, SecretStoreError>;
    fn delete_secret(&self, key_id: &str) -> Result<(), SecretStoreError>;
}

#[derive(Clone, Debug)]
pub struct KeyringSecretStore {
    service_name: String,
}

impl KeyringSecretStore {
    pub const DEV_SERVICE_NAME: &'static str = "com.proton.authenticator.gpui.dev";
    pub const SERVICE_NAME: &'static str = "com.proton.authenticator.gpui";

    pub fn new(service_name: impl Into<String>) -> Self {
        #[cfg(target_os = "linux")]
        {
            // Prefer Secret Service on Linux as required by the plan. If this fails, calls below
            // will return a real keyring error and the caller can offer explicit fallback mode.
            let _ = keyring::use_named_store("secret-service");
        }
        Self {
            service_name: service_name.into(),
        }
    }

    fn entry(&self, key_id: &str) -> Result<Entry, SecretStoreError> {
        Entry::new(&self.service_name, key_id).map_err(map_keyring_error)
    }
}

impl SecretStore for KeyringSecretStore {
    fn set_secret(&self, key_id: &str, secret: &[u8]) -> Result<(), SecretStoreError> {
        self.entry(key_id)?
            .set_secret(secret)
            .map_err(map_keyring_error)
    }

    fn get_secret(&self, key_id: &str) -> Result<Vec<u8>, SecretStoreError> {
        self.entry(key_id)?.get_secret().map_err(map_keyring_error)
    }

    fn delete_secret(&self, key_id: &str) -> Result<(), SecretStoreError> {
        self.entry(key_id)?
            .delete_credential()
            .map_err(map_keyring_error)
    }
}

#[derive(Clone, Default, Debug)]
pub struct MemorySecretStore {
    values: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl SecretStore for MemorySecretStore {
    fn set_secret(&self, key_id: &str, secret: &[u8]) -> Result<(), SecretStoreError> {
        self.values
            .lock()
            .expect("memory secret store lock poisoned")
            .insert(key_id.to_string(), secret.to_vec());
        Ok(())
    }

    fn get_secret(&self, key_id: &str) -> Result<Vec<u8>, SecretStoreError> {
        self.values
            .lock()
            .expect("memory secret store lock poisoned")
            .get(key_id)
            .cloned()
            .ok_or(SecretStoreError::NotFound)
    }

    fn delete_secret(&self, key_id: &str) -> Result<(), SecretStoreError> {
        self.values
            .lock()
            .expect("memory secret store lock poisoned")
            .remove(key_id);
        Ok(())
    }
}

fn map_keyring_error(err: keyring_core::Error) -> SecretStoreError {
    match err {
        keyring_core::Error::NoEntry => SecretStoreError::NotFound,
        other => SecretStoreError::Keyring(format!("{other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_round_trips_secret() {
        let store = MemorySecretStore::default();
        store.set_secret("id", b"secret").unwrap();
        assert_eq!(store.get_secret("id").unwrap(), b"secret");
        store.delete_secret("id").unwrap();
        assert!(matches!(
            store.get_secret("id"),
            Err(SecretStoreError::NotFound)
        ));
    }
}
