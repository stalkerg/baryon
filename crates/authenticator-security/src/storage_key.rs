// SPDX-License-Identifier: GPL-3.0-only

use rand::{TryRng, rngs::SysRng};
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;
use zeroize::{Zeroize, ZeroizeOnDrop};

pub const STORAGE_KEY_LEN: usize = 32;

#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct StorageKey([u8; STORAGE_KEY_LEN]);

impl StorageKey {
    pub fn generate() -> Self {
        let mut bytes = [0_u8; STORAGE_KEY_LEN];
        SysRng.try_fill_bytes(&mut bytes).expect("OS CSPRNG failed");
        Self(bytes)
    }

    pub fn from_bytes(bytes: [u8; STORAGE_KEY_LEN]) -> Self {
        Self(bytes)
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self, StorageKeyError> {
        let bytes: [u8; STORAGE_KEY_LEN] = bytes
            .try_into()
            .map_err(|_| StorageKeyError::InvalidLength(bytes.len()))?;
        Ok(Self(bytes))
    }

    pub fn as_bytes(&self) -> &[u8; STORAGE_KEY_LEN] {
        &self.0
    }

    pub fn to_vec(&self) -> Vec<u8> {
        self.0.to_vec()
    }
}

impl PartialEq for StorageKey {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for StorageKey {}

impl fmt::Debug for StorageKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StorageKey(<redacted>)")
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StorageKeyError {
    #[error("storage key must be 32 bytes, got {0}")]
    InvalidLength(usize),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum StorageKeySource {
    Keyring,
    Password,
    Fallback,
}

impl StorageKeySource {
    pub fn as_i64(self) -> i64 {
        match self {
            Self::Keyring => 1,
            Self::Password => 2,
            Self::Fallback => 3,
        }
    }

    pub fn from_i64(value: i64) -> Option<Self> {
        match value {
            1 => Some(Self::Keyring),
            2 => Some(Self::Password),
            3 => Some(Self::Fallback),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct StorageKeyRef {
    pub id: String,
    pub source: StorageKeySource,
    pub adapter_key_id: Option<String>,
    pub salt: Vec<u8>,
    pub unsafe_key: Option<Vec<u8>>,
    pub offline_verifier: Option<Vec<u8>>,
}

impl StorageKeyRef {
    pub fn new_keyring(adapter_key_id: String) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            source: StorageKeySource::Keyring,
            adapter_key_id: Some(adapter_key_id),
            salt: random_salt(),
            unsafe_key: None,
            offline_verifier: None,
        }
    }

    pub fn new_fallback(storage_key: &StorageKey) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            source: StorageKeySource::Fallback,
            adapter_key_id: None,
            salt: random_salt(),
            unsafe_key: Some(storage_key.to_vec()),
            offline_verifier: None,
        }
    }

    pub fn new_password(salt: Vec<u8>, offline_verifier: Vec<u8>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            source: StorageKeySource::Password,
            adapter_key_id: None,
            salt,
            unsafe_key: None,
            offline_verifier: Some(offline_verifier),
        }
    }
}

fn random_salt() -> Vec<u8> {
    let mut salt = vec![0_u8; 16];
    SysRng.try_fill_bytes(&mut salt).expect("OS CSPRNG failed");
    salt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_storage_key_has_expected_length() {
        let key = StorageKey::generate();
        assert_eq!(key.as_bytes().len(), STORAGE_KEY_LEN);
    }

    #[test]
    fn storage_key_debug_is_redacted() {
        let key = StorageKey::from_bytes([7; STORAGE_KEY_LEN]);
        assert_eq!(format!("{key:?}"), "StorageKey(<redacted>)");
    }

    #[test]
    fn storage_key_source_round_trip() {
        for source in [
            StorageKeySource::Keyring,
            StorageKeySource::Password,
            StorageKeySource::Fallback,
        ] {
            assert_eq!(StorageKeySource::from_i64(source.as_i64()), Some(source));
        }
        assert_eq!(StorageKeySource::from_i64(99), None);
    }
}
