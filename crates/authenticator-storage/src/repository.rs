// SPDX-License-Identifier: GPL-3.0-only

use crate::migrations::{MigrationError, run_migrations};
use authenticator_domain::AuthenticatorItem;
use authenticator_security::{
    CipherTag, CryptoError, StorageKey, StorageKeyRef, StorageKeySource, decrypt, encrypt,
};
use libsql::{Builder, Connection, params};
use std::path::Path;
use thiserror::Error;

const PENDING_ORDER_STATE_ID: &str = "current";

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("libSQL error: {0}")]
    Libsql(#[from] libsql::Error),
    #[error("migration error: {0}")]
    Migration(#[from] MigrationError),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("invalid storage key source: {0}")]
    InvalidStorageKeySource(i64),
    #[error("item not found: {0}")]
    ItemNotFound(String),
    #[error("storage key ref not found")]
    StorageKeyRefNotFound,
}

#[derive(Clone)]
pub struct LibsqlItemRepository {
    conn: Connection,
}

impl LibsqlItemRepository {
    pub async fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let db = Builder::new_local(path).build().await?;
        let conn = db.connect()?;
        run_migrations(&conn).await?;
        Ok(Self { conn })
    }

    pub async fn open_in_memory() -> Result<Self, StorageError> {
        let db = Builder::new_local(":memory:").build().await?;
        let conn = db.connect()?;
        run_migrations(&conn).await?;
        Ok(Self { conn })
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub async fn put_storage_key_ref(&self, key_ref: &StorageKeyRef) -> Result<(), StorageError> {
        let tx = self.conn.transaction().await?;
        tx.execute("DELETE FROM storage_key_ref", ()).await?;
        tx
            .execute(
                "INSERT INTO storage_key_ref (id, source, adapter_key_id, salt, unsafe_key, offline_verifier) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    key_ref.id.clone(),
                    key_ref.source.as_i64(),
                    key_ref.adapter_key_id.clone(),
                    key_ref.salt.clone(),
                    key_ref.unsafe_key.clone(),
                    key_ref.offline_verifier.clone(),
                ],
            )
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn get_storage_key_ref(&self) -> Result<StorageKeyRef, StorageError> {
        let mut rows = self
            .conn
            .query(
                "SELECT id, source, adapter_key_id, salt, unsafe_key, offline_verifier FROM storage_key_ref ORDER BY created_at DESC LIMIT 1",
                (),
            )
            .await?;
        let row = rows
            .next()
            .await?
            .ok_or(StorageError::StorageKeyRefNotFound)?;
        let source_value: i64 = row.get(1)?;
        let source = StorageKeySource::from_i64(source_value)
            .ok_or(StorageError::InvalidStorageKeySource(source_value))?;
        Ok(StorageKeyRef {
            id: row.get(0)?,
            source,
            adapter_key_id: row.get(2)?,
            salt: row.get(3)?,
            unsafe_key: row.get(4)?,
            offline_verifier: row.get(5)?,
        })
    }

    pub async fn put_backup_state(&self, key: &str, value: &str) -> Result<(), StorageError> {
        self.conn
            .execute(
                "INSERT INTO backup_state (key, value) VALUES (?1, ?2) \
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key.to_string(), value.to_string()],
            )
            .await?;
        Ok(())
    }

    pub async fn get_backup_state(&self, key: &str) -> Result<Option<String>, StorageError> {
        let mut rows = self
            .conn
            .query(
                "SELECT value FROM backup_state WHERE key = ?1",
                params![key.to_string()],
            )
            .await?;
        Ok(match rows.next().await? {
            Some(row) => Some(row.get(0)?),
            None => None,
        })
    }

    pub async fn delete_backup_state(&self, key: &str) -> Result<(), StorageError> {
        self.conn
            .execute(
                "DELETE FROM backup_state WHERE key = ?1",
                params![key.to_string()],
            )
            .await?;
        Ok(())
    }

    pub async fn put_setting(&self, key: &str, value: &str) -> Result<(), StorageError> {
        self.conn
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2) \
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key.to_string(), value.to_string()],
            )
            .await?;
        Ok(())
    }

    pub async fn get_setting(&self, key: &str) -> Result<Option<String>, StorageError> {
        let mut rows = self
            .conn
            .query(
                "SELECT value FROM settings WHERE key = ?1",
                params![key.to_string()],
            )
            .await?;
        Ok(match rows.next().await? {
            Some(row) => Some(row.get(0)?),
            None => None,
        })
    }

    pub async fn delete_setting(&self, key: &str) -> Result<(), StorageError> {
        self.conn
            .execute(
                "DELETE FROM settings WHERE key = ?1",
                params![key.to_string()],
            )
            .await?;
        Ok(())
    }

    pub async fn put_pending_order(&self, ordered_ids: &[String]) -> Result<(), StorageError> {
        let ordered_ids = serde_json::to_string(ordered_ids)?;
        self.conn
            .execute(
                "INSERT INTO pending_order_state (id, ordered_item_ids, updated_at) VALUES (?1, ?2, unixepoch()) \
                 ON CONFLICT(id) DO UPDATE SET ordered_item_ids = excluded.ordered_item_ids, updated_at = excluded.updated_at",
                params![PENDING_ORDER_STATE_ID.to_string(), ordered_ids],
            )
            .await?;
        Ok(())
    }

    pub async fn get_pending_order(&self) -> Result<Option<Vec<String>>, StorageError> {
        let mut rows = self
            .conn
            .query(
                "SELECT ordered_item_ids FROM pending_order_state WHERE id = ?1",
                params![PENDING_ORDER_STATE_ID.to_string()],
            )
            .await?;
        Ok(match rows.next().await? {
            Some(row) => {
                let value: String = row.get(0)?;
                Some(serde_json::from_str(&value)?)
            }
            None => None,
        })
    }

    pub async fn has_pending_order(&self) -> Result<bool, StorageError> {
        let mut rows = self
            .conn
            .query(
                "SELECT 1 FROM pending_order_state WHERE id = ?1 LIMIT 1",
                params![PENDING_ORDER_STATE_ID.to_string()],
            )
            .await?;
        Ok(rows.next().await?.is_some())
    }

    pub async fn clear_pending_order(&self) -> Result<(), StorageError> {
        self.conn
            .execute(
                "DELETE FROM pending_order_state WHERE id = ?1",
                params![PENDING_ORDER_STATE_ID.to_string()],
            )
            .await?;
        Ok(())
    }

    pub async fn clear_remote_keys(&self) -> Result<(), StorageError> {
        self.conn.execute("DELETE FROM remote_keys", ()).await?;
        Ok(())
    }

    pub async fn rotate_storage_key(
        &self,
        old_key: &StorageKey,
        new_key: &StorageKey,
        new_key_ref: &StorageKeyRef,
        backup_state_update: Option<(&str, &str)>,
    ) -> Result<(), StorageError> {
        let tx = self
            .conn
            .transaction_with_behavior(libsql::TransactionBehavior::Immediate)
            .await?;
        let mut rows = tx
            .query(
                "SELECT id, issuer, name, order_index, encrypted_data FROM items ORDER BY order_index ASC, issuer ASC, name ASC",
                (),
            )
            .await?;
        let mut decrypted = Vec::new();
        while let Some(row) = rows.next().await? {
            let id: String = row.get(0)?;
            let issuer: String = row.get(1)?;
            let name: String = row.get(2)?;
            let order: f64 = row.get(3)?;
            let encrypted_data: Vec<u8> = row.get(4)?;
            decrypted.push((
                id,
                issuer,
                name,
                order,
                decrypt_item(&encrypted_data, old_key)?,
            ));
        }
        drop(rows);

        tx.execute("DELETE FROM items", ()).await?;
        tx.execute("DELETE FROM storage_key_ref", ()).await?;
        tx.execute(
            "INSERT INTO storage_key_ref (id, source, adapter_key_id, salt, unsafe_key, offline_verifier) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                new_key_ref.id.clone(),
                new_key_ref.source.as_i64(),
                new_key_ref.adapter_key_id.clone(),
                new_key_ref.salt.clone(),
                new_key_ref.unsafe_key.clone(),
                new_key_ref.offline_verifier.clone(),
            ],
        )
        .await?;
        for (id, issuer, name, order, item) in decrypted {
            let encrypted = encrypt_item(&item, new_key)?;
            tx.execute(
                "INSERT INTO items (id, issuer, name, order_index, encrypted_data) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, issuer, name, order, encrypted],
            )
            .await?;
        }
        if let Some((backup_key, backup_value)) = backup_state_update {
            tx.execute(
                "INSERT OR REPLACE INTO backup_state (key, value) VALUES (?1, ?2)",
                params![backup_key.to_string(), backup_value.to_string()],
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    #[cfg(test)]
    async fn raw_encrypted_item_for_test(&self, id: &str) -> Result<Vec<u8>, StorageError> {
        let mut rows = self
            .conn
            .query(
                "SELECT encrypted_data FROM items WHERE id = ?1",
                params![id.to_string()],
            )
            .await?;
        let row = rows
            .next()
            .await?
            .ok_or_else(|| StorageError::ItemNotFound(id.to_string()))?;
        Ok(row.get(0)?)
    }

    async fn read_encrypted_item_rows(
        &self,
        search_query: Option<&str>,
    ) -> Result<Vec<ItemRow>, StorageError> {
        let mut rows = match search_query {
            Some(query) if !query.trim().is_empty() => {
                let lowered = query.trim().to_lowercase();
                let like = format!("%{}%", escape_like(&lowered));
                self.conn
                    .query(
                        "SELECT id, issuer, name, order_index, encrypted_data FROM items WHERE lower(issuer) LIKE ?1 ESCAPE '\\' OR lower(name) LIKE ?1 ESCAPE '\\' ORDER BY order_index ASC, issuer ASC, name ASC",
                        params![like],
                    )
                    .await?
            }
            _ => {
                self.conn
                    .query(
                        "SELECT id, issuer, name, order_index, encrypted_data FROM items ORDER BY order_index ASC, issuer ASC, name ASC",
                        (),
                    )
                    .await?
            }
        };

        let mut output = Vec::new();
        while let Some(row) = rows.next().await? {
            output.push(ItemRow {
                id: row.get(0)?,
                issuer: row.get(1)?,
                name: row.get(2)?,
                order: row.get(3)?,
                encrypted_data: row.get(4)?,
            });
        }
        Ok(output)
    }
}

impl LibsqlItemRepository {
    pub async fn upsert_item(
        &self,
        item: &AuthenticatorItem,
        key: &StorageKey,
    ) -> Result<(), StorageError> {
        let encrypted = encrypt_item(item, key)?;
        self.conn
            .execute(
                "INSERT INTO items (id, issuer, name, order_index, encrypted_data) VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT(id) DO UPDATE SET issuer = excluded.issuer, name = excluded.name, order_index = excluded.order_index, encrypted_data = excluded.encrypted_data",
                params![item.id.clone(), item.issuer.clone(), item.name.clone(), item.order, encrypted],
            )
            .await?;
        Ok(())
    }

    pub async fn insert_items_ignoring_conflicts(
        &self,
        items: &[AuthenticatorItem],
        key: &StorageKey,
    ) -> Result<Vec<bool>, StorageError> {
        let tx = self
            .conn
            .transaction_with_behavior(libsql::TransactionBehavior::Immediate)
            .await?;
        let mut inserted = Vec::with_capacity(items.len());
        for item in items {
            let encrypted = encrypt_item(item, key)?;
            let rows = tx
                .execute(
                    "INSERT OR IGNORE INTO items (id, issuer, name, order_index, encrypted_data) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        item.id.clone(),
                        item.issuer.clone(),
                        item.name.clone(),
                        item.order,
                        encrypted
                    ],
                )
                .await?;
            inserted.push(rows > 0);
        }
        tx.commit().await?;
        Ok(inserted)
    }

    pub async fn list_items(
        &self,
        key: &StorageKey,
    ) -> Result<Vec<AuthenticatorItem>, StorageError> {
        let rows = self.read_encrypted_item_rows(None).await?;
        rows.into_iter().map(|row| row.decrypt(key)).collect()
    }

    pub async fn search_items(
        &self,
        query: &str,
        key: &StorageKey,
    ) -> Result<Vec<AuthenticatorItem>, StorageError> {
        let rows = self.read_encrypted_item_rows(Some(query)).await?;
        rows.into_iter().map(|row| row.decrypt(key)).collect()
    }

    pub async fn get_item(
        &self,
        id: &str,
        key: &StorageKey,
    ) -> Result<AuthenticatorItem, StorageError> {
        let mut rows = self
            .conn
            .query(
                "SELECT id, issuer, name, order_index, encrypted_data FROM items WHERE id = ?1",
                params![id.to_string()],
            )
            .await?;
        let row = rows
            .next()
            .await?
            .ok_or_else(|| StorageError::ItemNotFound(id.to_string()))?;
        ItemRow {
            id: row.get(0)?,
            issuer: row.get(1)?,
            name: row.get(2)?,
            order: row.get(3)?,
            encrypted_data: row.get(4)?,
        }
        .decrypt(key)
    }

    pub async fn delete_item(&self, id: &str) -> Result<(), StorageError> {
        self.conn
            .execute("DELETE FROM items WHERE id = ?1", params![id.to_string()])
            .await?;
        Ok(())
    }

    pub async fn reorder_items(&self, ordered_ids: &[String]) -> Result<(), StorageError> {
        let tx = self.conn.transaction().await?;
        for (index, id) in ordered_ids.iter().enumerate() {
            let changed = tx
                .execute(
                    "UPDATE items SET order_index = ?1 WHERE id = ?2",
                    params![index as f64, id.clone()],
                )
                .await?;
            if changed == 0 {
                return Err(StorageError::ItemNotFound(id.clone()));
            }
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn max_order(&self) -> Result<Option<f64>, StorageError> {
        let mut rows = self
            .conn
            .query("SELECT MAX(order_index) FROM items", ())
            .await?;
        let row = rows.next().await?.expect("aggregate query returns a row");
        Ok(row.get(0)?)
    }

    pub async fn reset_local_data(
        &self,
        initial_settings: &[(&str, &str)],
    ) -> Result<(), StorageError> {
        let tx = self
            .conn
            .transaction_with_behavior(libsql::TransactionBehavior::Immediate)
            .await?;
        tx.execute("DELETE FROM items", ()).await?;
        tx.execute("DELETE FROM remote_keys", ()).await?;
        tx.execute("DELETE FROM storage_key_ref", ()).await?;
        tx.execute("DELETE FROM settings", ()).await?;
        tx.execute("DELETE FROM backup_state", ()).await?;
        tx.execute("DELETE FROM pending_order_state", ()).await?;
        for (key, value) in initial_settings {
            tx.execute(
                "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
                params![(*key).to_string(), (*value).to_string()],
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

#[derive(Clone, Debug)]
struct ItemRow {
    id: String,
    issuer: String,
    name: String,
    order: f64,
    encrypted_data: Vec<u8>,
}

impl ItemRow {
    fn decrypt(self, key: &StorageKey) -> Result<AuthenticatorItem, StorageError> {
        let mut item = decrypt_item(&self.encrypted_data, key)?;
        item.id = self.id;
        item.issuer = self.issuer;
        item.name = self.name;
        item.order = self.order;
        Ok(item)
    }
}

fn encrypt_item(item: &AuthenticatorItem, key: &StorageKey) -> Result<Vec<u8>, StorageError> {
    let plaintext = serde_json::to_vec(item)?;
    encrypt(&plaintext, key, CipherTag::Item).map_err(StorageError::from)
}

fn decrypt_item(
    encrypted_data: &[u8],
    key: &StorageKey,
) -> Result<AuthenticatorItem, StorageError> {
    let plaintext = decrypt(encrypted_data, key, CipherTag::Item)?;
    Ok(serde_json::from_slice(&plaintext)?)
}

fn escape_like(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

#[cfg(test)]
mod tests {
    use super::*;
    use authenticator_domain::{EntryType, ItemDraft, OtpAlgorithm};

    fn new_test_item(order: f64) -> AuthenticatorItem {
        ItemDraft {
            entry_type: EntryType::Totp,
            issuer: "Example".to_string(),
            name: "alice".to_string(),
            note: "top note".to_string(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            secret: "JBSWY3DPEHPK3PXP".to_string(),
        }
        .into_item(order)
        .unwrap()
    }

    #[tokio::test]
    async fn item_round_trip_uses_encrypted_payload() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let key = StorageKey::generate();
        let item = new_test_item(1.0);
        repo.upsert_item(&item, &key).await.unwrap();

        let encrypted = repo.raw_encrypted_item_for_test(&item.id).await.unwrap();
        let encrypted_string = String::from_utf8_lossy(&encrypted);
        assert!(!encrypted_string.contains("JBSWY3DPEHPK3PXP"));
        assert!(!encrypted_string.contains("otpauth://"));

        let restored = repo.get_item(&item.id, &key).await.unwrap();
        assert_eq!(restored.secret, item.secret);
        assert_eq!(restored.note, item.note);
    }

    #[tokio::test]
    async fn lists_items_by_order() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let key = StorageKey::generate();
        let mut second = new_test_item(2.0);
        second.name = "second".to_string();
        let mut first = new_test_item(1.0);
        first.name = "first".to_string();
        repo.upsert_item(&second, &key).await.unwrap();
        repo.upsert_item(&first, &key).await.unwrap();

        let items = repo.list_items(&key).await.unwrap();
        assert_eq!(
            items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
            vec!["first", "second"]
        );
    }

    #[tokio::test]
    async fn search_uses_clear_text_metadata() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let key = StorageKey::generate();
        let item = new_test_item(1.0);
        repo.upsert_item(&item, &key).await.unwrap();

        assert_eq!(repo.search_items("exam", &key).await.unwrap().len(), 1);
        assert_eq!(repo.search_items("alice", &key).await.unwrap().len(), 1);
        assert_eq!(repo.search_items("missing", &key).await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn reorder_items_rewrites_order_indexes() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let key = StorageKey::generate();
        let mut first = new_test_item(0.0);
        first.name = "first".to_string();
        let mut second = new_test_item(1.0);
        second.name = "second".to_string();
        repo.upsert_item(&first, &key).await.unwrap();
        repo.upsert_item(&second, &key).await.unwrap();

        repo.reorder_items(&[second.id.clone(), first.id.clone()])
            .await
            .unwrap();
        let items = repo.list_items(&key).await.unwrap();
        assert_eq!(
            items
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            vec![second.id.as_str(), first.id.as_str()]
        );
    }

    #[tokio::test]
    async fn storage_key_ref_round_trip() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let key = StorageKey::generate();
        let key_ref = StorageKeyRef::new_fallback(&key);
        repo.put_storage_key_ref(&key_ref).await.unwrap();
        assert_eq!(repo.get_storage_key_ref().await.unwrap(), key_ref);
    }

    #[tokio::test]
    async fn failed_storage_key_ref_replacement_keeps_previous_reference() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let previous = StorageKeyRef::new_fallback(&StorageKey::generate());
        repo.put_storage_key_ref(&previous).await.unwrap();
        repo.connection()
            .execute(
                "CREATE TRIGGER fail_storage_key_ref_insert \
                 BEFORE INSERT ON storage_key_ref \
                 BEGIN SELECT RAISE(FAIL, 'forced storage key ref failure'); END",
                (),
            )
            .await
            .unwrap();

        let replacement = StorageKeyRef::new_fallback(&StorageKey::generate());
        assert!(repo.put_storage_key_ref(&replacement).await.is_err());

        assert_eq!(repo.get_storage_key_ref().await.unwrap(), previous);
    }

    #[tokio::test]
    async fn key_rotation_reencrypts_items() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let old_key = StorageKey::generate();
        let new_key = StorageKey::generate();
        let item = new_test_item(1.0);
        repo.upsert_item(&item, &old_key).await.unwrap();

        let new_ref = StorageKeyRef::new_fallback(&new_key);
        repo.rotate_storage_key(
            &old_key,
            &new_key,
            &new_ref,
            Some(("automatic_backup_password", "reencrypted-value")),
        )
        .await
        .unwrap();

        assert!(repo.get_item(&item.id, &old_key).await.is_err());
        let restored = repo.get_item(&item.id, &new_key).await.unwrap();
        assert_eq!(restored.secret, item.secret);
        assert_eq!(repo.get_storage_key_ref().await.unwrap(), new_ref);
        assert_eq!(
            repo.get_backup_state("automatic_backup_password")
                .await
                .unwrap()
                .as_deref(),
            Some("reencrypted-value")
        );
    }

    #[tokio::test]
    async fn reset_local_data_removes_items_and_storage_key_ref() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let key = StorageKey::generate();
        let item = new_test_item(1.0);
        repo.upsert_item(&item, &key).await.unwrap();
        repo.put_storage_key_ref(&StorageKeyRef::new_fallback(&key))
            .await
            .unwrap();

        repo.reset_local_data(&[("protonSignoutPending", "1")])
            .await
            .unwrap();

        assert!(repo.list_items(&key).await.unwrap().is_empty());
        assert!(matches!(
            repo.get_storage_key_ref().await,
            Err(StorageError::StorageKeyRefNotFound)
        ));
        assert_eq!(
            repo.get_setting("protonSignoutPending")
                .await
                .unwrap()
                .as_deref(),
            Some("1")
        );
    }

    #[tokio::test]
    async fn insert_items_ignoring_conflicts_preserves_existing_items() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let key = StorageKey::generate();
        let original = new_test_item(1.0);
        repo.upsert_item(&original, &key).await.unwrap();

        let mut conflicting = original.clone();
        conflicting.name = "older-backup-copy".to_string();
        let fresh = new_test_item(2.0);

        let inserted = repo
            .insert_items_ignoring_conflicts(&[conflicting, fresh.clone()], &key)
            .await
            .unwrap();
        assert_eq!(inserted, vec![false, true]);
        assert_eq!(
            repo.get_item(&original.id, &key).await.unwrap().name,
            original.name
        );
        assert_eq!(
            repo.get_item(&fresh.id, &key).await.unwrap().name,
            fresh.name
        );
    }

    #[tokio::test]
    async fn backup_state_round_trip() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();

        assert_eq!(repo.get_backup_state("directory").await.unwrap(), None);
        repo.put_backup_state("directory", "/tmp/baryon-backups")
            .await
            .unwrap();
        assert_eq!(
            repo.get_backup_state("directory").await.unwrap().as_deref(),
            Some("/tmp/baryon-backups")
        );
        repo.delete_backup_state("directory").await.unwrap();
        assert_eq!(repo.get_backup_state("directory").await.unwrap(), None);
    }

    #[tokio::test]
    async fn settings_round_trip() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();

        assert_eq!(repo.get_setting("theme").await.unwrap(), None);
        repo.put_setting("theme", "dark").await.unwrap();
        assert_eq!(
            repo.get_setting("theme").await.unwrap().as_deref(),
            Some("dark")
        );
        repo.put_setting("theme", "light").await.unwrap();
        assert_eq!(
            repo.get_setting("theme").await.unwrap().as_deref(),
            Some("light")
        );
        repo.delete_setting("theme").await.unwrap();
        assert_eq!(repo.get_setting("theme").await.unwrap(), None);
    }

    #[tokio::test]
    async fn pending_order_round_trips_and_clears() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();

        assert!(!repo.has_pending_order().await.unwrap());
        assert_eq!(repo.get_pending_order().await.unwrap(), None);

        repo.put_pending_order(&["first".to_string(), "second".to_string()])
            .await
            .unwrap();

        assert!(repo.has_pending_order().await.unwrap());
        assert_eq!(
            repo.get_pending_order().await.unwrap(),
            Some(vec!["first".to_string(), "second".to_string()])
        );

        repo.clear_pending_order().await.unwrap();

        assert!(!repo.has_pending_order().await.unwrap());
        assert_eq!(repo.get_pending_order().await.unwrap(), None);
    }
}
