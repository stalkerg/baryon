// SPDX-License-Identifier: GPL-3.0-only

mod api;
mod crypto;
mod operations;
mod remote_keys;
mod session;

pub use api::{
    AuthenticatorApiClient, AuthenticatorApiError, RemoteAuthenticatorEntry,
    RemoteAuthenticatorKey, RemoteEntriesPage, RemoteEntryUpdate,
};
pub use crypto::{
    AuthenticatorCryptoSyncError, ParsedRemoteEntries, RemoteEncryptionKey,
    decrypt_remote_key_with_user_keys, decrypt_remote_keys, encrypt_items_for_remote_key,
    encrypt_remote_key_for_user_key, generate_remote_encryption_key, parse_remote_entries,
};
pub use operations::{
    LocalSyncEntry, RemoteSyncEntry, SyncError, SyncOperation, calculate_sync_operations,
};
pub use proton_auth_native::PasswordMode;
pub use proton_auth_native::auth::TokenRefreshError;
pub use proton_auth_native::ser::StoredCredentials;
pub use proton_auth_native::session::{
    ProtonAPISession, ProtonKeyFailureKind, SessionAuthenticationError,
};
pub use remote_keys::{
    RemoteKeySyncError, RemoteKeySyncSummary, load_or_create_remote_encryption_keys,
};
pub use session::{
    PendingSecondFactorSession, ProtonLoginOutcome, ProtonSessionError, ProtonSessionService,
    ProtonSessionStore,
};
