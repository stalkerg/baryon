// SPDX-License-Identifier: GPL-3.0-only

use keyring_core::{Entry, set_default_store};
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
    fallback_service_names: Vec<String>,
}

impl KeyringSecretStore {
    pub const DEV_SERVICE_NAME: &'static str = "app.baryon.baryon.dev";
    pub const SERVICE_NAME: &'static str = "app.baryon.baryon";

    pub fn new(service_name: impl Into<String>) -> Self {
        #[cfg(target_os = "linux")]
        {
            // Prefer Secret Service on Linux as required by the plan. If this fails, calls below
            // will return a real keyring error and the caller can offer explicit fallback mode.
            match zbus_secret_service_keyring_store::Store::new() {
                Ok(store) => set_default_store(store),
                Err(error) => tracing::warn!(
                    ?error,
                    "failed to initialize the Linux Secret Service keyring backend"
                ),
            }
        }
        Self {
            service_name: service_name.into(),
            fallback_service_names: Vec::new(),
        }
    }

    pub fn with_fallback_service_names(
        service_name: impl Into<String>,
        fallback_service_names: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let mut store = Self::new(service_name);
        store.fallback_service_names = fallback_service_names
            .into_iter()
            .map(Into::into)
            .filter(|fallback| fallback != &store.service_name)
            .fold(Vec::new(), |mut names, fallback| {
                if !names.contains(&fallback) {
                    names.push(fallback);
                }
                names
            });
        store
    }

    fn service_name_candidates(&self) -> Vec<&str> {
        std::iter::once(self.service_name.as_str())
            .chain(
                self.fallback_service_names
                    .iter()
                    .map(std::string::String::as_str),
            )
            .collect()
    }

    fn entry_for_service(service_name: &str, key_id: &str) -> Result<Entry, SecretStoreError> {
        Entry::new(service_name, key_id).map_err(map_keyring_error)
    }

    fn get_secret_from_service(
        service_name: &str,
        key_id: &str,
    ) -> Result<Vec<u8>, SecretStoreError> {
        Self::entry_for_service(service_name, key_id)?
            .get_secret()
            .map_err(map_keyring_error)
    }

    fn set_secret_in_service(
        service_name: &str,
        key_id: &str,
        secret: &[u8],
    ) -> Result<(), SecretStoreError> {
        Self::entry_for_service(service_name, key_id)?
            .set_secret(secret)
            .map_err(map_keyring_error)
    }

    fn delete_secret_from_service(
        service_name: &str,
        key_id: &str,
    ) -> Result<(), SecretStoreError> {
        Self::entry_for_service(service_name, key_id)?
            .delete_credential()
            .map_err(map_keyring_error)
    }
}

impl SecretStore for KeyringSecretStore {
    fn set_secret(&self, key_id: &str, secret: &[u8]) -> Result<(), SecretStoreError> {
        Self::set_secret_in_service(&self.service_name, key_id, secret)
    }

    fn get_secret(&self, key_id: &str) -> Result<Vec<u8>, SecretStoreError> {
        match Self::get_secret_from_service(&self.service_name, key_id) {
            Ok(secret) => Ok(secret),
            Err(SecretStoreError::NotFound) => {
                for fallback_service_name in &self.fallback_service_names {
                    match Self::get_secret_from_service(fallback_service_name, key_id) {
                        Ok(secret) => {
                            Self::set_secret_in_service(&self.service_name, key_id, &secret)
                                .map_err(|err| {
                                    SecretStoreError::Keyring(format!(
                                        "found secret in legacy keyring service `{fallback_service_name}`, but failed to migrate it to `{}`: {err}",
                                        self.service_name
                                    ))
                                })?;
                            return Ok(secret);
                        }
                        Err(SecretStoreError::NotFound) => {}
                        Err(err) => return Err(err),
                    }
                }
                Err(SecretStoreError::NotFound)
            }
            Err(err) => Err(err),
        }
    }

    fn delete_secret(&self, key_id: &str) -> Result<(), SecretStoreError> {
        let mut first_error = None;

        for service_name in self.service_name_candidates() {
            match Self::delete_secret_from_service(service_name, key_id) {
                Ok(()) | Err(SecretStoreError::NotFound) => {}
                Err(err) if first_error.is_none() => first_error = Some(err),
                Err(_) => {}
            }
        }

        match first_error {
            Some(err) => Err(err),
            None => Ok(()),
        }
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

    #[test]
    fn keyring_store_tries_current_service_before_legacy_fallbacks() {
        let store = KeyringSecretStore::with_fallback_service_names(
            "current",
            ["legacy-one", "legacy-two"],
        );

        assert_eq!(
            store.service_name_candidates(),
            vec!["current", "legacy-one", "legacy-two"]
        );
    }

    #[test]
    fn keyring_store_ignores_duplicate_and_current_fallback_names() {
        let store = KeyringSecretStore::with_fallback_service_names(
            "current",
            ["legacy", "current", "legacy"],
        );

        assert_eq!(store.service_name_candidates(), vec!["current", "legacy"]);
    }
}
