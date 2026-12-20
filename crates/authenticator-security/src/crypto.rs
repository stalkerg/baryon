// SPDX-License-Identifier: GPL-3.0-only

use crate::storage_key::StorageKey;
use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use rand::{TryRng, rngs::SysRng};
use thiserror::Error;

pub type Result<T> = std::result::Result<T, CryptoError>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CipherTag {
    Item,
    RemoteKey,
    BackupPassword,
    OfflineVerifier,
}

impl CipherTag {
    pub fn aad(self) -> &'static [u8] {
        match self {
            Self::Item => b"authenticator;item",
            Self::RemoteKey => b"authenticator;remote-key",
            Self::BackupPassword => b"authenticator;backup-password",
            Self::OfflineVerifier => b"authenticator;offline-verifier",
        }
    }
}

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("encryption failed")]
    Encrypt,
    #[error("decryption failed")]
    Decrypt,
    #[error("ciphertext is too short")]
    CiphertextTooShort,
}

pub fn encrypt(plaintext: &[u8], key: &StorageKey, tag: CipherTag) -> Result<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(key.as_bytes()).map_err(|_| CryptoError::Encrypt)?;
    let mut nonce_bytes = [0_u8; 12];
    SysRng
        .try_fill_bytes(&mut nonce_bytes)
        .map_err(|_| CryptoError::Encrypt)?;
    let nonce = Nonce::from(nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: tag.aad(),
            },
        )
        .map_err(|_| CryptoError::Encrypt)?;
    let mut output = nonce_bytes.to_vec();
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

pub fn decrypt(ciphertext: &[u8], key: &StorageKey, tag: CipherTag) -> Result<Vec<u8>> {
    if ciphertext.len() < 12 {
        return Err(CryptoError::CiphertextTooShort);
    }
    let (nonce_bytes, encrypted) = ciphertext.split_at(12);
    let cipher = Aes256Gcm::new_from_slice(key.as_bytes()).map_err(|_| CryptoError::Decrypt)?;
    let nonce = Nonce::try_from(nonce_bytes).map_err(|_| CryptoError::CiphertextTooShort)?;
    cipher
        .decrypt(
            &nonce,
            Payload {
                msg: encrypted,
                aad: tag.aad(),
            },
        )
        .map_err(|_| CryptoError::Decrypt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_decrypt_round_trip() {
        let key = StorageKey::generate();
        let ciphertext = encrypt(b"secret", &key, CipherTag::Item).unwrap();
        assert_ne!(ciphertext, b"secret");
        assert_eq!(
            decrypt(&ciphertext, &key, CipherTag::Item).unwrap(),
            b"secret"
        );
    }

    #[test]
    fn wrong_key_fails() {
        let key = StorageKey::generate();
        let wrong = StorageKey::generate();
        let ciphertext = encrypt(b"secret", &key, CipherTag::Item).unwrap();
        assert!(decrypt(&ciphertext, &wrong, CipherTag::Item).is_err());
    }

    #[test]
    fn wrong_domain_tag_fails() {
        let key = StorageKey::generate();
        let ciphertext = encrypt(b"secret", &key, CipherTag::Item).unwrap();
        assert!(decrypt(&ciphertext, &key, CipherTag::RemoteKey).is_err());
    }

    #[test]
    fn tampering_fails() {
        let key = StorageKey::generate();
        let mut ciphertext = encrypt(b"secret", &key, CipherTag::Item).unwrap();
        let last = ciphertext.len() - 1;
        ciphertext[last] ^= 0xff;
        assert!(decrypt(&ciphertext, &key, CipherTag::Item).is_err());
    }
}
