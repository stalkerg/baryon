// SPDX-License-Identifier: GPL-3.0-only

use authenticator_domain::{AuthenticatorItem, GeneratedCode, ItemUpdate, NewItem, generate_codes};
use authenticator_security::{SecretStore, StorageKey, StorageKeyRef, StorageKeySource};
use authenticator_storage::{ItemRepository, LibsqlItemRepository, StorageError};
use thiserror::Error;
use uuid::Uuid;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StartupStatus {
    Ready,
    Locked,
    NeedsFallbackConsent { reason: String },
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("secret store error: {0}")]
    SecretStore(#[from] authenticator_security::keyring_store::SecretStoreError),
    #[error("domain error: {0}")]
    Domain(#[from] authenticator_domain::DomainError),
    #[error("storage key has invalid length: {0}")]
    InvalidStorageKey(#[from] authenticator_security::storage_key::StorageKeyError),
    #[error("storage key ref is missing adapter key id")]
    MissingAdapterKeyId,
    #[error("fallback storage key ref is missing unsafe key bytes")]
    MissingUnsafeKey,
    #[error("service is not unlocked")]
    NotUnlocked,
    #[error("service is not waiting for fallback consent")]
    NotWaitingForFallbackConsent,
}

pub struct LocalAuthenticatorService<S>
where
    S: SecretStore,
{
    repository: LibsqlItemRepository,
    secret_store: S,
    storage_key: Option<StorageKey>,
    startup_status: StartupStatus,
}

impl<S> LocalAuthenticatorService<S>
where
    S: SecretStore,
{
    pub async fn open(
        repository: LibsqlItemRepository,
        secret_store: S,
        allow_fallback_creation: bool,
    ) -> Result<Self, AppError> {
        let mut service = Self {
            repository,
            secret_store,
            storage_key: None,
            startup_status: StartupStatus::Ready,
        };
        service.resolve_storage_key(allow_fallback_creation).await?;
        Ok(service)
    }

    pub fn startup_status(&self) -> &StartupStatus {
        &self.startup_status
    }

    pub fn is_ready(&self) -> bool {
        matches!(self.startup_status, StartupStatus::Ready) && self.storage_key.is_some()
    }

    pub fn repository(&self) -> &LibsqlItemRepository {
        &self.repository
    }

    pub async fn accept_fallback_storage(&mut self) -> Result<(), AppError> {
        if !matches!(
            self.startup_status,
            StartupStatus::NeedsFallbackConsent { .. }
        ) {
            return Err(AppError::NotWaitingForFallbackConsent);
        }
        let key = StorageKey::generate();
        let key_ref = StorageKeyRef::new_fallback(&key);
        self.repository.put_storage_key_ref(&key_ref).await?;
        self.storage_key = Some(key);
        self.startup_status = StartupStatus::Ready;
        Ok(())
    }

    pub async fn add_item(&self, item: NewItem) -> Result<AuthenticatorItem, AppError> {
        let key = self.storage_key()?;
        let order = self
            .repository
            .max_order()
            .await?
            .map_or(0.0, |max| max + 1.0);
        let item = item.into_item(order)?;
        self.repository.upsert_item(&item, key).await?;
        Ok(item)
    }

    pub async fn update_item(
        &self,
        id: &str,
        update: ItemUpdate,
    ) -> Result<AuthenticatorItem, AppError> {
        let key = self.storage_key()?;
        let mut item = self.repository.get_item(id, key).await?;
        update.apply_to(&mut item)?;
        self.repository.upsert_item(&item, key).await?;
        Ok(item)
    }

    pub async fn delete_item(&self, id: &str) -> Result<(), AppError> {
        self.storage_key()?;
        self.repository.delete_item(id).await?;
        Ok(())
    }

    pub async fn list_items(&self) -> Result<Vec<AuthenticatorItem>, AppError> {
        let key = self.storage_key()?;
        Ok(self.repository.list_items(key).await?)
    }

    pub async fn search_items(&self, query: &str) -> Result<Vec<AuthenticatorItem>, AppError> {
        let key = self.storage_key()?;
        Ok(self.repository.search_items(query, key).await?)
    }

    pub fn generate_codes_for_items(
        &self,
        items: &[AuthenticatorItem],
        unix_time: u64,
    ) -> Result<Vec<GeneratedCode>, AppError> {
        self.storage_key()?;
        Ok(generate_codes(items, unix_time)?)
    }

    async fn resolve_storage_key(&mut self, allow_fallback_creation: bool) -> Result<(), AppError> {
        match self.repository.get_storage_key_ref().await {
            Ok(key_ref) => self.resolve_existing_key_ref(key_ref).await,
            Err(StorageError::StorageKeyRefNotFound) => {
                self.create_first_run_key(allow_fallback_creation).await
            }
            Err(err) => Err(AppError::Storage(err)),
        }
    }

    async fn resolve_existing_key_ref(&mut self, key_ref: StorageKeyRef) -> Result<(), AppError> {
        match key_ref.source {
            StorageKeySource::Keyring => {
                let key_id = key_ref
                    .adapter_key_id
                    .ok_or(AppError::MissingAdapterKeyId)?;
                let secret = self.secret_store.get_secret(&key_id)?;
                self.storage_key = Some(StorageKey::from_slice(&secret)?);
                self.startup_status = StartupStatus::Ready;
                Ok(())
            }
            StorageKeySource::Fallback => {
                let unsafe_key = key_ref.unsafe_key.ok_or(AppError::MissingUnsafeKey)?;
                self.storage_key = Some(StorageKey::from_slice(&unsafe_key)?);
                self.startup_status = StartupStatus::Ready;
                Ok(())
            }
            StorageKeySource::Password => {
                self.startup_status = StartupStatus::Locked;
                Ok(())
            }
        }
    }

    async fn create_first_run_key(
        &mut self,
        allow_fallback_creation: bool,
    ) -> Result<(), AppError> {
        let key = StorageKey::generate();
        let key_id = format!("adapter::keyring::{}", Uuid::new_v4());
        match self.secret_store.set_secret(&key_id, key.as_bytes()) {
            Ok(()) => {
                self.repository
                    .put_storage_key_ref(&StorageKeyRef::new_keyring(key_id))
                    .await?;
                self.storage_key = Some(key);
                self.startup_status = StartupStatus::Ready;
                Ok(())
            }
            Err(_err) if allow_fallback_creation => {
                self.repository
                    .put_storage_key_ref(&StorageKeyRef::new_fallback(&key))
                    .await?;
                self.storage_key = Some(key);
                self.startup_status = StartupStatus::Ready;
                Ok(())
            }
            Err(err) => {
                self.storage_key = None;
                self.startup_status = StartupStatus::NeedsFallbackConsent {
                    reason: err.to_string(),
                };
                Ok(())
            }
        }
    }

    fn storage_key(&self) -> Result<&StorageKey, AppError> {
        self.storage_key.as_ref().ok_or(AppError::NotUnlocked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use authenticator_domain::{EntryType, OtpAlgorithm};
    use authenticator_security::MemorySecretStore;
    use authenticator_security::keyring_store::{SecretStore, SecretStoreError};

    fn new_item(name: &str) -> NewItem {
        NewItem {
            entry_type: EntryType::Totp,
            issuer: "Example".to_string(),
            name: name.to_string(),
            note: String::new(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            secret: "JBSWY3DPEHPK3PXP".to_string(),
        }
    }

    #[tokio::test]
    async fn first_run_uses_keyring_secret_store_when_available() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let service = LocalAuthenticatorService::open(repo, store.clone(), false)
            .await
            .unwrap();
        assert_eq!(service.startup_status(), &StartupStatus::Ready);
        let key_ref = service.repository().get_storage_key_ref().await.unwrap();
        assert_eq!(key_ref.source, StorageKeySource::Keyring);
        assert!(
            store
                .get_secret(key_ref.adapter_key_id.as_ref().unwrap())
                .is_ok()
        );
    }

    #[tokio::test]
    async fn add_search_delete_local_item() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let store = MemorySecretStore::default();
        let service = LocalAuthenticatorService::open(repo, store, false)
            .await
            .unwrap();
        let item = service.add_item(new_item("alice")).await.unwrap();
        assert_eq!(service.list_items().await.unwrap().len(), 1);
        assert_eq!(service.search_items("ali").await.unwrap().len(), 1);
        service.delete_item(&item.id).await.unwrap();
        assert!(service.list_items().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn unavailable_keyring_requires_explicit_fallback_consent() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let service = LocalAuthenticatorService::open(repo, FailingStore, false)
            .await
            .unwrap();
        assert!(matches!(
            service.startup_status(),
            StartupStatus::NeedsFallbackConsent { .. }
        ));
    }

    #[tokio::test]
    async fn explicit_fallback_consent_creates_fallback_key_ref() {
        let repo = LibsqlItemRepository::open_in_memory().await.unwrap();
        let mut service = LocalAuthenticatorService::open(repo, FailingStore, false)
            .await
            .unwrap();
        service.accept_fallback_storage().await.unwrap();
        assert_eq!(service.startup_status(), &StartupStatus::Ready);
        let key_ref = service.repository().get_storage_key_ref().await.unwrap();
        assert_eq!(key_ref.source, StorageKeySource::Fallback);
        assert!(key_ref.unsafe_key.is_some());
    }

    #[derive(Clone, Copy, Debug)]
    struct FailingStore;

    impl SecretStore for FailingStore {
        fn set_secret(&self, _key_id: &str, _secret: &[u8]) -> Result<(), SecretStoreError> {
            Err(SecretStoreError::Keyring("unavailable".to_string()))
        }

        fn get_secret(&self, _key_id: &str) -> Result<Vec<u8>, SecretStoreError> {
            Err(SecretStoreError::NotFound)
        }

        fn delete_secret(&self, _key_id: &str) -> Result<(), SecretStoreError> {
            Ok(())
        }
    }
}
