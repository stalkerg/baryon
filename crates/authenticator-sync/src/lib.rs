// SPDX-License-Identifier: GPL-3.0-only

pub mod api;
pub mod operations;
pub mod session;

pub use api::{
    AuthenticatorApiClient, AuthenticatorApiError, RemoteAuthenticatorEntry,
    RemoteAuthenticatorKey, RemoteEntriesPage, RemoteEntryUpdate,
};
pub use operations::{LocalSyncEntry, RemoteSyncEntry, SyncOperation, calculate_sync_operations};
pub use proton_sdk_rs2::session::ProtonAPISession;
pub use session::{
    PendingSecondFactorSession, ProtonLoginOutcome, ProtonSessionError, ProtonSessionService,
    ProtonSessionStore,
};
