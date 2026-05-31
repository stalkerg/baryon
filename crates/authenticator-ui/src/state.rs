// SPDX-License-Identifier: GPL-3.0-only

use authenticator_domain::{EntryType, NewItem, OtpAlgorithm, generate_codes};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AppStatus {
    Launching,
    Locked,
    Ready,
    Syncing,
    Error(String),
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
}

impl AuthenticatorAppState {
    pub fn sample_ready() -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let sample = NewItem {
            entry_type: EntryType::Totp,
            issuer: "Proton".to_string(),
            name: "native-linux@example.test".to_string(),
            note: "Phase 0 sample item".to_string(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            secret: "JBSWY3DPEHPK3PXP".to_string(),
        }
        .into_item(0.0)
        .expect("sample item must be valid");
        let code = generate_codes(&[sample.clone()], now)
            .expect("sample TOTP must generate")
            .into_iter()
            .next()
            .expect("sample TOTP response");
        let remaining_seconds = sample.period - (now % sample.period as u64) as u16;
        Self {
            status: AppStatus::Ready,
            items: vec![AuthenticatorItemViewModel {
                id: sample.id,
                issuer: sample.issuer,
                name: sample.name,
                current_code: code.current_code,
                next_code: code.next_code,
                period: code.period,
                remaining_seconds,
            }],
            search_query: String::new(),
            notification: Some("Native GPUI skeleton is running".to_string()),
        }
    }
}
