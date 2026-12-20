// SPDX-License-Identifier: GPL-3.0-only

use crate::api::{AuthenticatorApiError, RemoteAuthenticatorEntry, RemoteAuthenticatorKey};
use crate::operations::RemoteSyncEntry;
use authenticator_domain::{AuthenticatorItem, DomainError, ItemSyncMetadata, LocalEntryState};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use proton_authenticator::{AuthenticatorError, decrypt_entries, encrypt_entries};
use proton_rpgp::{AsPublicKeyRef, DataEncoding, Decryptor, Encryptor, PrivateKey};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AuthenticatorCryptoSyncError {
    #[error("authenticator API mapping error: {0}")]
    Api(#[from] AuthenticatorApiError),
    #[error("authenticator core error: {0:?}")]
    AuthenticatorCore(AuthenticatorError),
    #[error("domain conversion failed: {0}")]
    Domain(#[from] DomainError),
    #[error("PGP operation failed: {0}")]
    Pgp(String),
    #[error("remote entry has no decrypted content")]
    MissingDecryptedEntry,
}

impl AuthenticatorCryptoSyncError {
    pub fn requires_proton_reauthentication(&self) -> bool {
        matches!(
            self,
            Self::Api(error) if error.requires_proton_reauthentication()
        )
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct RemoteEncryptionKey {
    pub id: String,
    pub user_key_id: String,
    pub key_bytes: Vec<u8>,
}

impl std::fmt::Debug for RemoteEncryptionKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteEncryptionKey")
            .field("id", &self.id)
            .field("user_key_id", &self.user_key_id)
            .field("key_bytes", &"<redacted>")
            .finish()
    }
}

#[derive(Clone, Debug)]
pub struct ParsedRemoteEntries {
    pub entries: Vec<RemoteSyncEntry>,
    pub skipped: usize,
    pub duplicates: usize,
    pub duplicate_remote_ids_by_item_id: HashMap<String, Vec<String>>,
}

pub fn generate_remote_encryption_key() -> Vec<u8> {
    proton_authenticator::crypto::generate_encryption_key()
}

pub fn encrypt_remote_key_for_user_key(
    key_bytes: &[u8],
    user_key: &PrivateKey,
) -> Result<String, AuthenticatorCryptoSyncError> {
    let encrypted = Encryptor::default()
        .with_encryption_key(user_key.as_public_key())
        .with_signing_key(user_key)
        .encrypt(key_bytes)
        .map_err(|err| AuthenticatorCryptoSyncError::Pgp(err.to_string()))?;
    Ok(BASE64.encode(encrypted.encrypted_data))
}

pub fn decrypt_remote_key_with_user_keys(
    remote_key: &RemoteAuthenticatorKey,
    user_keys: &[PrivateKey],
) -> Result<Option<RemoteEncryptionKey>, AuthenticatorCryptoSyncError> {
    let Ok(encrypted_key) = BASE64.decode(remote_key.key.as_bytes()) else {
        return Ok(None);
    };
    let decrypted = Decryptor::default()
        .with_decryption_keys(user_keys.iter())
        .with_verification_keys(user_keys.iter().map(|key| key.as_public_key()))
        .decrypt(&encrypted_key, DataEncoding::Auto);

    let Ok(decrypted) = decrypted else {
        return Ok(None);
    };
    let Ok(key_bytes) = decrypted.into_verified_data() else {
        return Ok(None);
    };

    Ok(Some(RemoteEncryptionKey {
        id: remote_key.key_id.clone(),
        user_key_id: remote_key.user_key_id.clone(),
        key_bytes,
    }))
}

pub fn decrypt_remote_keys(
    remote_keys: &[RemoteAuthenticatorKey],
    user_keys: &[PrivateKey],
) -> Result<Vec<RemoteEncryptionKey>, AuthenticatorCryptoSyncError> {
    let mut keys = Vec::new();
    for remote_key in remote_keys {
        if let Some(key) = decrypt_remote_key_with_user_keys(remote_key, user_keys)? {
            keys.push(key);
        }
    }
    Ok(keys)
}

pub fn encrypt_items_for_remote_key(
    items: &[AuthenticatorItem],
    key: &RemoteEncryptionKey,
) -> Result<Vec<Vec<u8>>, AuthenticatorCryptoSyncError> {
    let entries = items
        .iter()
        .map(AuthenticatorItem::to_entry)
        .collect::<Result<Vec<_>, _>>()?;
    encrypt_entries(entries, key.key_bytes.clone())
        .map_err(AuthenticatorCryptoSyncError::AuthenticatorCore)
}

pub fn parse_remote_entries(
    remote_entries: &[RemoteAuthenticatorEntry],
    keys: &[RemoteEncryptionKey],
) -> Result<ParsedRemoteEntries, AuthenticatorCryptoSyncError> {
    let keys_by_id = keys
        .iter()
        .map(|key| (key.id.as_str(), key))
        .collect::<HashMap<_, _>>();
    let mut entries = Vec::new();
    let mut skipped = 0;

    for (order, remote_entry) in remote_entries.iter().enumerate() {
        let Some(key) = keys_by_id.get(remote_entry.authenticator_key_id.as_str()) else {
            skipped += 1;
            continue;
        };
        let encrypted_content = match remote_entry.encrypted_content() {
            Ok(content) => content,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        let decrypted = match decrypt_entries(vec![encrypted_content], key.key_bytes.clone()) {
            Ok(mut entries) => entries.pop(),
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        let Some(entry) = decrypted else {
            skipped += 1;
            continue;
        };
        let sync_metadata = ItemSyncMetadata {
            entry_id: remote_entry.entry_id.clone(),
            revision: remote_entry.revision,
            key_id: remote_entry.authenticator_key_id.clone(),
            modify_time: remote_entry.modify_time,
            state: LocalEntryState::Synced,
            local_modify_time: None,
        };
        let item = AuthenticatorItem::from_entry(entry, order as f64, Some(sync_metadata))?;
        entries.push(RemoteSyncEntry {
            remote_id: remote_entry.entry_id.clone(),
            revision: remote_entry.revision,
            item,
            modify_time: remote_entry.modify_time,
        });
    }

    let (entries, duplicate_remote_ids_by_item_id) = deduplicate_remote_entries(entries);
    let duplicates = duplicate_remote_ids_by_item_id.values().map(Vec::len).sum();
    Ok(ParsedRemoteEntries {
        entries,
        skipped,
        duplicates,
        duplicate_remote_ids_by_item_id,
    })
}

fn deduplicate_remote_entries(
    entries: Vec<RemoteSyncEntry>,
) -> (Vec<RemoteSyncEntry>, HashMap<String, Vec<String>>) {
    let mut index_by_item_id: HashMap<String, usize> = HashMap::new();
    let mut deduplicated: Vec<RemoteSyncEntry> = Vec::new();
    let mut duplicate_remote_ids_by_item_id: HashMap<String, Vec<String>> = HashMap::new();

    for mut entry in entries {
        let item_id = entry.item.id.clone();
        if let Some(&existing_index) = index_by_item_id.get(&item_id) {
            if entry.modify_time > deduplicated[existing_index].modify_time {
                let previous_remote_id = deduplicated[existing_index].remote_id.clone();
                entry.item.order = deduplicated[existing_index].item.order;
                deduplicated[existing_index] = entry;
                duplicate_remote_ids_by_item_id
                    .entry(item_id)
                    .or_default()
                    .push(previous_remote_id);
            } else {
                duplicate_remote_ids_by_item_id
                    .entry(item_id)
                    .or_default()
                    .push(entry.remote_id);
            }
        } else {
            index_by_item_id.insert(item_id, deduplicated.len());
            deduplicated.push(entry);
        }
    }

    (deduplicated, duplicate_remote_ids_by_item_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use authenticator_domain::{EntryType, ItemDraft, OtpAlgorithm};
    use proton_rpgp::{KeyGenerationType, KeyGenerator};

    fn pgp_key() -> PrivateKey {
        KeyGenerator::default()
            .with_user_id("Test", "test@example.test")
            .with_key_type(KeyGenerationType::ECC)
            .generate()
            .unwrap()
    }

    fn item() -> AuthenticatorItem {
        ItemDraft {
            entry_type: EntryType::Totp,
            issuer: "Example".to_string(),
            name: "alice@example.test".to_string(),
            note: "note".to_string(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            secret: "JBSWY3DPEHPK3PXP".to_string(),
        }
        .into_item(0.0)
        .unwrap()
    }

    #[test]
    fn remote_key_encrypts_and_decrypts_with_user_key() {
        let user_key = pgp_key();
        let key_bytes = generate_remote_encryption_key();
        let encrypted = encrypt_remote_key_for_user_key(&key_bytes, &user_key).unwrap();
        let remote_key = RemoteAuthenticatorKey {
            key: encrypted,
            key_id: "remote-key-id".to_string(),
            user_key_id: "user-key-id".to_string(),
        };

        let decrypted = decrypt_remote_key_with_user_keys(&remote_key, &[user_key])
            .unwrap()
            .unwrap();

        assert_eq!(decrypted.id, "remote-key-id");
        assert_eq!(decrypted.user_key_id, "user-key-id");
        assert_eq!(decrypted.key_bytes, key_bytes);
    }

    #[test]
    fn local_items_encrypt_and_parse_from_remote_entries() {
        let key = RemoteEncryptionKey {
            id: "remote-key-id".to_string(),
            user_key_id: "user-key-id".to_string(),
            key_bytes: generate_remote_encryption_key(),
        };
        let item = item();
        let encrypted = encrypt_items_for_remote_key(std::slice::from_ref(&item), &key).unwrap();
        let remote_entry = RemoteAuthenticatorEntry {
            entry_id: "remote-entry-id".to_string(),
            authenticator_key_id: key.id.clone(),
            revision: 3,
            content_format_version: 1,
            content: BASE64.encode(&encrypted[0]),
            flags: 0,
            create_time: 10,
            modify_time: 20,
        };

        let parsed = parse_remote_entries(&[remote_entry], &[key]).unwrap();

        assert_eq!(parsed.skipped, 0);
        assert_eq!(parsed.duplicates, 0);
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.entries[0].remote_id, "remote-entry-id");
        assert_eq!(parsed.entries[0].revision, 3);
        assert_eq!(parsed.entries[0].item.id, item.id);
        assert_eq!(parsed.entries[0].item.secret, item.secret);
        assert_eq!(
            parsed.entries[0].item.sync_metadata.as_ref().unwrap().state,
            LocalEntryState::Synced
        );
    }

    #[test]
    fn duplicate_logical_entries_keep_the_newest_remote_version() {
        let key = RemoteEncryptionKey {
            id: "remote-key-id".to_string(),
            user_key_id: "user-key-id".to_string(),
            key_bytes: generate_remote_encryption_key(),
        };
        let older_item = item();
        let mut newer_item = older_item.clone();
        newer_item.note = "newest note".to_string();
        let encrypted =
            encrypt_items_for_remote_key(&[older_item, newer_item.clone()], &key).unwrap();
        let remote_entries = vec![
            RemoteAuthenticatorEntry {
                entry_id: "older-remote-id".to_string(),
                authenticator_key_id: key.id.clone(),
                revision: 1,
                content_format_version: 1,
                content: BASE64.encode(&encrypted[0]),
                flags: 0,
                create_time: 10,
                modify_time: 20,
            },
            RemoteAuthenticatorEntry {
                entry_id: "newer-remote-id".to_string(),
                authenticator_key_id: key.id.clone(),
                revision: 2,
                content_format_version: 1,
                content: BASE64.encode(&encrypted[1]),
                flags: 0,
                create_time: 10,
                modify_time: 30,
            },
        ];

        let parsed = parse_remote_entries(&remote_entries, &[key]).unwrap();

        assert_eq!(parsed.skipped, 0);
        assert_eq!(parsed.duplicates, 1);
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.entries[0].remote_id, "newer-remote-id");
        assert_eq!(parsed.entries[0].item.note, newer_item.note);
        assert_eq!(parsed.entries[0].item.order, 0.0);
        assert_eq!(
            parsed
                .duplicate_remote_ids_by_item_id
                .get(&newer_item.id)
                .unwrap(),
            &["older-remote-id".to_string()]
        );
    }

    #[test]
    fn parse_remote_entries_skips_missing_key() {
        let remote_entry = RemoteAuthenticatorEntry {
            entry_id: "remote-entry-id".to_string(),
            authenticator_key_id: "missing-key".to_string(),
            revision: 1,
            content_format_version: 1,
            content: BASE64.encode([1_u8, 2, 3]),
            flags: 0,
            create_time: 10,
            modify_time: 20,
        };

        let parsed = parse_remote_entries(&[remote_entry], &[]).unwrap();

        assert!(parsed.entries.is_empty());
        assert_eq!(parsed.skipped, 1);
    }

    #[test]
    fn remote_encryption_key_debug_redacts_key_bytes() {
        let key = RemoteEncryptionKey {
            id: "key-1".to_string(),
            user_key_id: "user-key-1".to_string(),
            key_bytes: vec![0xde, 0xad, 0xbe, 0xef],
        };
        let debug = format!("{key:?}");
        assert!(debug.contains("key-1"));
        assert!(debug.contains("<redacted>"));
        assert!(!debug.contains("222"));
    }
}
