// SPDX-License-Identifier: GPL-3.0-only

use crate::api::{AuthenticatorApiClient, AuthenticatorApiError};
use crate::crypto::{
    AuthenticatorCryptoSyncError, RemoteEncryptionKey, decrypt_remote_keys,
    encrypt_remote_key_for_user_key, generate_remote_encryption_key,
};
use proton_auth_native::account::ProtonAccountClient;
use proton_auth_native::session::ProtonAPISession;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RemoteKeySyncError {
    #[error("authenticator API error: {0}")]
    Api(#[from] AuthenticatorApiError),
    #[error("authenticator key crypto error: {0}")]
    Crypto(#[from] AuthenticatorCryptoSyncError),
    #[error("Proton account error: {0}")]
    Proton(#[from] anyhow::Error),
    #[error("Proton account has no unlocked user keys for Authenticator sync")]
    MissingUserKeys,
    #[error("remote Authenticator keys exist, but none could be decrypted")]
    NoUsableRemoteKeys,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemoteKeySyncSummary {
    pub keys: Vec<RemoteEncryptionKey>,
    pub created_key: bool,
    pub skipped_remote_keys: usize,
}

pub async fn load_or_create_remote_encryption_keys(
    api_client: &AuthenticatorApiClient,
    session: &ProtonAPISession,
) -> Result<RemoteKeySyncSummary, RemoteKeySyncError> {
    let account = ProtonAccountClient::new(session);
    let user_keys = account.get_user_keys().await?;
    if user_keys.is_empty() {
        return Err(RemoteKeySyncError::MissingUserKeys);
    }

    let remote_keys = api_client.get_keys(session).await?;
    let decrypted = decrypt_remote_keys(&remote_keys, &user_keys)?;
    let skipped_remote_keys = remote_keys.len().saturating_sub(decrypted.len());

    if !decrypted.is_empty() {
        return Ok(RemoteKeySyncSummary {
            keys: decrypted,
            created_key: false,
            skipped_remote_keys,
        });
    }

    if !remote_keys.is_empty() {
        return Err(RemoteKeySyncError::NoUsableRemoteKeys);
    }

    let key_bytes = generate_remote_encryption_key();
    let encrypted_key = encrypt_remote_key_for_user_key(&key_bytes, &user_keys[0])?;
    let stored_key = api_client.store_key(session, encrypted_key).await?;
    Ok(RemoteKeySyncSummary {
        keys: vec![RemoteEncryptionKey {
            id: stored_key.key_id,
            user_key_id: stored_key.user_key_id,
            key_bytes,
        }],
        created_key: true,
        skipped_remote_keys: 0,
    })
}
