// SPDX-License-Identifier: GPL-3.0-only

use crate::api::{AuthenticatorApiClient, AuthenticatorApiError};
use crate::crypto::{
    AuthenticatorCryptoSyncError, RemoteEncryptionKey, decrypt_remote_keys,
    encrypt_remote_key_for_user_key, generate_remote_encryption_key,
};
use proton_auth_native::account::ProtonAccountClient;
use proton_auth_native::auth::TokenRefreshError;
use proton_auth_native::session::{
    ProtonAPISession, ProtonKeyFailureKind, proton_key_failure_kind,
};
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

impl RemoteKeySyncError {
    pub fn requires_proton_reauthentication(&self) -> bool {
        match self {
            Self::Api(error) => error.requires_proton_reauthentication(),
            Self::Proton(error) => error
                .downcast_ref::<TokenRefreshError>()
                .is_some_and(TokenRefreshError::requires_reauthentication),
            Self::Crypto(error) => error.requires_proton_reauthentication(),
            Self::MissingUserKeys | Self::NoUsableRemoteKeys => false,
        }
    }

    pub fn requires_proton_key_unlock(&self) -> bool {
        match self {
            Self::MissingUserKeys => true,
            Self::Proton(error) => matches!(
                proton_key_failure_kind(error),
                Some(
                    ProtonKeyFailureKind::PasswordRejected
                        | ProtonKeyFailureKind::KeyPassphraseUnavailable
                )
            ),
            Self::Api(_) | Self::Crypto(_) | Self::NoUsableRemoteKeys => false,
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use proton_auth_native::account::AccountKeyUnlockError;

    #[test]
    fn nested_native_refresh_errors_keep_their_terminal_category() {
        let terminal = RemoteKeySyncError::Proton(anyhow::Error::new(
            TokenRefreshError::ReauthenticationRequired {
                details: "invalid refresh token".to_string(),
            },
        ));
        assert!(terminal.requires_proton_reauthentication());

        let network = RemoteKeySyncError::Proton(anyhow::Error::new(TokenRefreshError::Network {
            details: "connection timed out".to_string(),
        }));
        assert!(!network.requires_proton_reauthentication());
    }

    #[test]
    fn typed_account_key_errors_require_an_unlock_prompt() {
        let error = RemoteKeySyncError::Proton(anyhow::Error::new(
            AccountKeyUnlockError::NoUnlockedUserKey,
        ));

        assert!(error.requires_proton_key_unlock());
        assert!(!error.requires_proton_reauthentication());
    }
}
