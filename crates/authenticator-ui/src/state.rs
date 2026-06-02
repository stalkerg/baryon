// SPDX-License-Identifier: GPL-3.0-only

use authenticator_app::StartupStatus;
use authenticator_domain::{AuthenticatorItem, GeneratedCode};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AppStatus {
    Launching,
    Locked,
    Ready,
    NeedsFallbackConsent { reason: String },
    Syncing,
    Error(String),
}

impl From<&StartupStatus> for AppStatus {
    fn from(value: &StartupStatus) -> Self {
        match value {
            StartupStatus::Ready => Self::Ready,
            StartupStatus::Locked => Self::Locked,
            StartupStatus::NeedsFallbackConsent { reason } => Self::NeedsFallbackConsent {
                reason: reason.clone(),
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct AuthenticatorAppState {
    pub status: AppStatus,
    pub items: Vec<AuthenticatorItemViewModel>,
    pub search_query: String,
    pub notification: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthenticatorItemViewModel {
    pub id: String,
    pub issuer: String,
    pub name: String,
    pub current_code: String,
    pub next_code: String,
    pub period: u16,
    pub remaining_seconds: u16,
    pub has_sync_metadata: bool,
}

impl AuthenticatorAppState {
    pub fn new(status: AppStatus) -> Self {
        Self {
            status,
            items: Vec::new(),
            search_query: String::new(),
            notification: None,
        }
    }

    pub fn from_items(
        status: AppStatus,
        items: &[AuthenticatorItem],
        codes: &[GeneratedCode],
        notification: Option<String>,
    ) -> Self {
        let code_by_id = codes
            .iter()
            .map(|code| (code.item_id.as_str(), code))
            .collect::<HashMap<_, _>>();
        let now = unix_now();
        let items = items
            .iter()
            .filter_map(|item| {
                let code = code_by_id.get(item.id.as_str())?;
                Some(AuthenticatorItemViewModel {
                    id: item.id.clone(),
                    issuer: item.issuer.clone(),
                    name: item.name.clone(),
                    current_code: code.current_code.clone(),
                    next_code: code.next_code.clone(),
                    period: code.period,
                    remaining_seconds: item.period - (now % item.period as u64) as u16,
                    has_sync_metadata: item.sync_metadata.is_some(),
                })
            })
            .collect();
        Self {
            status,
            items,
            search_query: String::new(),
            notification,
        }
    }
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}
