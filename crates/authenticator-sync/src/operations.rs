// SPDX-License-Identifier: GPL-3.0-only

use authenticator_domain::{AuthenticatorItem, DomainError, LocalEntryState};
use proton_authenticator::operations::{
    AuthenticatorEntryState, AuthenticatorOperation, LocalEntry, RemoteEntry,
    calculate_operations_to_perform,
};
use thiserror::Error;

#[derive(Clone, Debug)]
pub struct LocalSyncEntry {
    pub item: AuthenticatorItem,
    pub state: LocalEntryState,
    pub modify_time: i64,
    pub local_modify_time: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct RemoteSyncEntry {
    pub remote_id: String,
    pub revision: u32,
    pub item: AuthenticatorItem,
    pub modify_time: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SyncOperation {
    Upsert {
        remote_id: Option<String>,
        revision: Option<u32>,
        item_id: String,
    },
    DeleteLocal {
        item_id: String,
    },
    DeleteLocalAndRemote {
        remote_id: Option<String>,
        revision: Option<u32>,
        item_id: String,
    },
    Push {
        remote_id: Option<String>,
        revision: Option<u32>,
        item_id: String,
    },
}

#[derive(Debug, Error)]
pub enum SyncError {
    #[error("domain conversion failed: {0}")]
    Domain(#[from] DomainError),
}

pub fn calculate_sync_operations(
    remote: Vec<RemoteSyncEntry>,
    local: Vec<LocalSyncEntry>,
) -> Result<Vec<SyncOperation>, SyncError> {
    let remote = remote
        .into_iter()
        .map(|entry| {
            Ok(RemoteEntry {
                remote_id: entry.remote_id,
                revision: entry.revision,
                entry: entry.item.to_entry()?,
                modify_time: entry.modify_time,
            })
        })
        .collect::<Result<Vec<_>, SyncError>>()?;
    let local = local
        .into_iter()
        .map(|entry| {
            Ok(LocalEntry {
                entry: entry.item.to_entry()?,
                state: map_state(entry.state),
                modify_time: entry.modify_time,
                local_modify_time: entry.local_modify_time,
            })
        })
        .collect::<Result<Vec<_>, SyncError>>()?;

    Ok(calculate_operations_to_perform(remote, local)
        .into_iter()
        .map(|op| match op.operation {
            AuthenticatorOperation::Upsert => SyncOperation::Upsert {
                remote_id: op.remote_id,
                revision: op.revision,
                item_id: op.entry.id,
            },
            AuthenticatorOperation::DeleteLocal => SyncOperation::DeleteLocal {
                item_id: op.entry.id,
            },
            AuthenticatorOperation::DeleteLocalAndRemote => SyncOperation::DeleteLocalAndRemote {
                remote_id: op.remote_id,
                revision: op.revision,
                item_id: op.entry.id,
            },
            AuthenticatorOperation::Push => SyncOperation::Push {
                remote_id: op.remote_id,
                revision: op.revision,
                item_id: op.entry.id,
            },
        })
        .collect())
}

fn map_state(state: LocalEntryState) -> AuthenticatorEntryState {
    match state {
        LocalEntryState::Synced => AuthenticatorEntryState::Synced,
        LocalEntryState::PendingSync => AuthenticatorEntryState::PendingSync,
        LocalEntryState::PendingToDelete => AuthenticatorEntryState::PendingToDelete,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use authenticator_domain::{EntryType, ItemDraft, OtpAlgorithm};

    fn item(name: &str) -> AuthenticatorItem {
        ItemDraft {
            entry_type: EntryType::Totp,
            issuer: "Example".to_string(),
            name: name.to_string(),
            note: String::new(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            secret: "JBSWY3DPEHPK3PXP".to_string(),
        }
        .into_item(0.0)
        .unwrap()
    }

    #[test]
    fn local_pending_item_is_pushed() {
        let item = item("alice");
        let ops = calculate_sync_operations(
            vec![],
            vec![LocalSyncEntry {
                item: item.clone(),
                state: LocalEntryState::PendingSync,
                modify_time: 10,
                local_modify_time: Some(20),
            }],
        )
        .unwrap();
        assert_eq!(
            ops,
            vec![SyncOperation::Push {
                remote_id: None,
                revision: None,
                item_id: item.id
            }]
        );
    }
}
