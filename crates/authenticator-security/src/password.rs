// SPDX-License-Identifier: GPL-3.0-only

use crate::crypto::{CipherTag, decrypt, encrypt};
use crate::storage_key::StorageKey;
use argon2::{Algorithm, Argon2, ParamsBuilder, Version};
use rand::{TryRng, rngs::SysRng};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const VERIFIER_PAYLOAD: &[u8] = b"baryon/offline-verifier/v1";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct OfflineVerifier {
    pub salt: Vec<u8>,
    pub encrypted_payload: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PasswordKdf {
    pub memory_cost_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl Default for PasswordKdf {
    fn default() -> Self {
        Self {
            memory_cost_kib: 19 * 1024,
            iterations: 2,
            parallelism: 1,
        }
    }
}

impl PasswordKdf {
    pub fn fast_for_tests() -> Self {
        Self {
            memory_cost_kib: 512,
            iterations: 1,
            parallelism: 1,
        }
    }

    pub fn derive_key(&self, password: &str, salt: &[u8]) -> Result<StorageKey, PasswordError> {
        let params = ParamsBuilder::new()
            .m_cost(self.memory_cost_kib)
            .t_cost(self.iterations)
            .p_cost(self.parallelism)
            .build()
            .map_err(|e| PasswordError::Derive(e.to_string()))?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut out = [0_u8; 32];
        argon2
            .hash_password_into(password.as_bytes(), salt, &mut out)
            .map_err(|e| PasswordError::Derive(e.to_string()))?;
        Ok(StorageKey::from_bytes(out))
    }
}

#[derive(Clone, Debug)]
pub struct PasswordVerifier {
    kdf: PasswordKdf,
}

impl PasswordVerifier {
    pub fn new(kdf: PasswordKdf) -> Self {
        Self { kdf }
    }

    pub fn create(&self, password: &str) -> Result<(StorageKey, OfflineVerifier), PasswordError> {
        let mut salt = vec![0_u8; 16];
        SysRng
            .try_fill_bytes(&mut salt)
            .map_err(|e| PasswordError::Verifier(e.to_string()))?;
        let key = self.kdf.derive_key(password, &salt)?;
        let encrypted_payload = encrypt(VERIFIER_PAYLOAD, &key, CipherTag::OfflineVerifier)
            .map_err(|e| PasswordError::Verifier(e.to_string()))?;
        Ok((
            key,
            OfflineVerifier {
                salt,
                encrypted_payload,
            },
        ))
    }

    pub fn verify(
        &self,
        password: &str,
        verifier: &OfflineVerifier,
    ) -> Result<StorageKey, PasswordError> {
        let key = self.kdf.derive_key(password, &verifier.salt)?;
        let payload = decrypt(
            &verifier.encrypted_payload,
            &key,
            CipherTag::OfflineVerifier,
        )
        .map_err(|_| PasswordError::InvalidPassword)?;
        if payload == VERIFIER_PAYLOAD {
            Ok(key)
        } else {
            Err(PasswordError::InvalidPassword)
        }
    }
}

#[derive(Debug, Error)]
pub enum PasswordError {
    #[error("password key derivation failed: {0}")]
    Derive(String),
    #[error("password verifier failed: {0}")]
    Verifier(String),
    #[error("invalid password")]
    InvalidPassword,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_verifier_accepts_correct_password() {
        let verifier = PasswordVerifier::new(PasswordKdf::fast_for_tests());
        let (key, offline) = verifier.create("correct horse battery staple").unwrap();
        let verified = verifier
            .verify("correct horse battery staple", &offline)
            .unwrap();
        assert_eq!(key, verified);
    }

    #[test]
    fn password_verifier_rejects_wrong_password() {
        let verifier = PasswordVerifier::new(PasswordKdf::fast_for_tests());
        let (_, offline) = verifier.create("right").unwrap();
        assert!(matches!(
            verifier.verify("wrong", &offline),
            Err(PasswordError::InvalidPassword)
        ));
    }
}
