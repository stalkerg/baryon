// SPDX-License-Identifier: GPL-3.0-only

use proton_authenticator::{
    Algorithm as ProtonAlgorithm, AuthenticatorClient, AuthenticatorEntry,
    AuthenticatorEntrySteamCreateParameters, AuthenticatorEntryTotpCreateParameters,
    AuthenticatorEntryType as ProtonEntryType, AuthenticatorEntryUpdateContents,
};
use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

pub type Result<T> = std::result::Result<T, DomainError>;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("invalid authenticator entry: {0}")]
    InvalidEntry(String),
    #[error("code generation failed: {0}")]
    CodeGeneration(String),
    #[error("unsupported authenticator URI: {0}")]
    UnsupportedUri(String),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum EntryType {
    Totp,
    Steam,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum OtpAlgorithm {
    #[default]
    Sha1,
    Sha256,
    Sha512,
}

impl From<ProtonAlgorithm> for OtpAlgorithm {
    fn from(value: ProtonAlgorithm) -> Self {
        match value {
            ProtonAlgorithm::SHA1 => Self::Sha1,
            ProtonAlgorithm::SHA256 => Self::Sha256,
            ProtonAlgorithm::SHA512 => Self::Sha512,
        }
    }
}

impl From<OtpAlgorithm> for ProtonAlgorithm {
    fn from(value: OtpAlgorithm) -> Self {
        match value {
            OtpAlgorithm::Sha1 => Self::SHA1,
            OtpAlgorithm::Sha256 => Self::SHA256,
            OtpAlgorithm::Sha512 => Self::SHA512,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ItemSyncMetadata {
    pub entry_id: String,
    pub revision: u32,
    pub key_id: String,
    pub modify_time: i64,
    pub state: LocalEntryState,
    pub local_modify_time: Option<i64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum LocalEntryState {
    Synced,
    PendingSync,
    PendingToDelete,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthenticatorItem {
    pub id: String,
    pub entry_type: EntryType,
    pub issuer: String,
    pub name: String,
    pub note: String,
    pub order: f64,
    pub period: u16,
    pub digits: u8,
    pub algorithm: OtpAlgorithm,
    pub secret: String,
    pub uri: String,
    pub sync_metadata: Option<ItemSyncMetadata>,
}

impl fmt::Debug for AuthenticatorItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthenticatorItem")
            .field("id", &self.id)
            .field("entry_type", &self.entry_type)
            .field("issuer", &self.issuer)
            .field("name", &self.name)
            .field("note", &self.note)
            .field("order", &self.order)
            .field("period", &self.period)
            .field("digits", &self.digits)
            .field("algorithm", &self.algorithm)
            .field("secret", &"<redacted>")
            .field("uri", &"<redacted>")
            .field("sync_metadata", &self.sync_metadata)
            .finish()
    }
}

impl AuthenticatorItem {
    pub fn from_entry(
        entry: AuthenticatorEntry,
        order: f64,
        sync_metadata: Option<ItemSyncMetadata>,
    ) -> Result<Self> {
        let id = entry.id.clone();
        let entry_type = match &entry.content {
            proton_authenticator::AuthenticatorEntryContent::Totp(_) => EntryType::Totp,
            proton_authenticator::AuthenticatorEntryContent::Steam(_) => EntryType::Steam,
        };
        let params = entry
            .get_totp_parameters()
            .map_err(|e| DomainError::InvalidEntry(format!("{e:?}")))?;
        Ok(Self {
            id,
            entry_type,
            issuer: entry.issuer(),
            name: entry.name(),
            note: entry.note.clone().unwrap_or_default(),
            order,
            period: entry.period(),
            digits: params.digits,
            algorithm: params.algorithm.into(),
            secret: entry.secret(),
            uri: entry.uri(),
            sync_metadata,
        })
    }

    pub fn to_entry(&self) -> Result<AuthenticatorEntry> {
        let mut entry = match self.entry_type {
            EntryType::Totp => AuthenticatorEntry::new_totp_entry_from_params(
                AuthenticatorEntryTotpCreateParameters {
                    name: self.name.clone(),
                    secret: self.secret.clone(),
                    issuer: self.issuer.clone(),
                    period: Some(self.period),
                    digits: Some(self.digits),
                    algorithm: Some(self.algorithm.into()),
                    note: empty_to_none(self.note.clone()),
                },
            ),
            EntryType::Steam => AuthenticatorEntry::new_steam_entry_from_params(
                AuthenticatorEntrySteamCreateParameters {
                    name: self.name.clone(),
                    secret: self.secret.clone(),
                    note: empty_to_none(self.note.clone()),
                },
            ),
        }
        .map_err(|e| DomainError::InvalidEntry(format!("{e:?}")))?;
        if !self.id.is_empty() {
            entry.id = self.id.clone();
        }
        Ok(entry)
    }

    pub fn searchable_text(&self) -> String {
        format!("{} {}", self.issuer, self.name).to_lowercase()
    }

    pub fn matches_search(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty() || self.searchable_text().contains(&query)
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct ItemDraft {
    pub entry_type: EntryType,
    pub issuer: String,
    pub name: String,
    pub note: String,
    pub period: u16,
    pub digits: u8,
    pub algorithm: OtpAlgorithm,
    pub secret: String,
}

impl fmt::Debug for ItemDraft {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ItemDraft")
            .field("entry_type", &self.entry_type)
            .field("issuer", &self.issuer)
            .field("name", &self.name)
            .field("note", &self.note)
            .field("period", &self.period)
            .field("digits", &self.digits)
            .field("algorithm", &self.algorithm)
            .field("secret", &"<redacted>")
            .finish()
    }
}

impl ItemDraft {
    pub fn from_uri(uri: &str, note: String) -> Result<Self> {
        let item = item_from_uri(uri, note)?;
        Ok(Self {
            entry_type: item.entry_type,
            issuer: item.issuer,
            name: item.name,
            note: item.note,
            period: item.period,
            digits: item.digits,
            algorithm: item.algorithm,
            secret: item.secret,
        })
    }

    pub fn into_item(self, order: f64) -> Result<AuthenticatorItem> {
        let mut item = AuthenticatorItem {
            id: String::new(),
            entry_type: self.entry_type,
            issuer: self.issuer,
            name: self.name,
            note: self.note,
            order,
            period: self.period,
            digits: self.digits,
            algorithm: self.algorithm,
            secret: self.secret,
            uri: String::new(),
            sync_metadata: Some(ItemSyncMetadata {
                entry_id: String::new(),
                revision: 0,
                key_id: String::new(),
                modify_time: 0,
                state: LocalEntryState::PendingSync,
                local_modify_time: None,
            }),
        };
        let entry = item.to_entry()?;
        item.id = entry.id.clone();
        item.uri = entry.uri();
        if let Some(sync) = item.sync_metadata.as_mut() {
            sync.entry_id = item.id.clone();
        }
        Ok(item)
    }
    pub fn apply_to(self, item: &mut AuthenticatorItem) -> Result<()> {
        let mut entry = item.to_entry()?;
        entry
            .update(AuthenticatorEntryUpdateContents {
                name: self.name.clone(),
                secret: self.secret.clone(),
                issuer: self.issuer.clone(),
                period: self.period,
                digits: self.digits,
                algorithm: self.algorithm.into(),
                note: empty_to_none(self.note.clone()),
                entry_type: match self.entry_type {
                    EntryType::Totp => ProtonEntryType::Totp,
                    EntryType::Steam => ProtonEntryType::Steam,
                },
            })
            .map_err(|e| DomainError::InvalidEntry(format!("{e:?}")))?;
        *item = AuthenticatorItem::from_entry(entry, item.order, item.sync_metadata.clone())?;
        if let Some(sync) = item.sync_metadata.as_mut() {
            sync.state = LocalEntryState::PendingSync;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GeneratedCode {
    pub item_id: String,
    pub current_code: String,
    pub next_code: String,
    pub period: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthenticatorUriKind {
    Otp,
    Steam,
    GoogleMigration,
}

pub fn authenticator_uri_kind(value: &str) -> Option<AuthenticatorUriKind> {
    let (scheme, _) = value.trim().split_once("://")?;
    if scheme.eq_ignore_ascii_case("otpauth") {
        return Some(AuthenticatorUriKind::Otp);
    }
    if scheme.eq_ignore_ascii_case("steam") {
        return Some(AuthenticatorUriKind::Steam);
    }
    if scheme.eq_ignore_ascii_case("otpauth-migration") {
        return Some(AuthenticatorUriKind::GoogleMigration);
    }
    None
}

pub fn generate_codes(items: &[AuthenticatorItem], unix_time: u64) -> Result<Vec<GeneratedCode>> {
    let entries = items
        .iter()
        .map(AuthenticatorItem::to_entry)
        .collect::<Result<Vec<_>>>()?;
    let client = AuthenticatorClient::new();
    client
        .generate_codes(&entries, unix_time)
        .map_err(|e| DomainError::CodeGeneration(format!("{e:?}")))
        .map(|codes| {
            codes
                .into_iter()
                .map(|code| GeneratedCode {
                    item_id: code.entry.id.clone(),
                    current_code: code.current_code,
                    next_code: code.next_code,
                    period: code.entry.period(),
                })
                .collect()
        })
}

fn item_from_uri(uri: &str, note: String) -> Result<AuthenticatorItem> {
    let trimmed = uri.trim();
    if !matches!(
        authenticator_uri_kind(trimmed),
        Some(AuthenticatorUriKind::Otp | AuthenticatorUriKind::Steam)
    ) {
        return Err(DomainError::UnsupportedUri(trimmed.to_string()));
    }
    let entry = AuthenticatorEntry::from_uri(trimmed, empty_to_none(note))
        .map_err(|error| DomainError::InvalidEntry(format!("{error:?}")))?;
    AuthenticatorItem::from_entry(entry, 0.0, None)
}

fn empty_to_none(value: String) -> Option<String> {
    if value.trim().is_empty() {
        None
    } else {
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_totp_draft() -> ItemDraft {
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
    }

    fn test_totp_item() -> AuthenticatorItem {
        test_totp_draft().into_item(1.0).unwrap()
    }

    #[test]
    fn totp_item_round_trips_through_core_entry() {
        let item = test_totp_item();
        let entry = item.to_entry().unwrap();
        let restored =
            AuthenticatorItem::from_entry(entry, item.order, item.sync_metadata.clone()).unwrap();
        assert_eq!(restored.id, item.id);
        assert_eq!(restored.issuer, item.issuer);
        assert_eq!(restored.name, item.name);
        assert_eq!(restored.secret, item.secret);
        assert_eq!(restored.period, 30);
        assert_eq!(restored.digits, 6);
    }

    #[test]
    fn item_draft_parses_otpauth_uri() {
        let item = ItemDraft::from_uri(
            "otpauth://totp/GitHub%3Aalice%40example.test?secret=JBSWY3DPEHPK3PXP&issuer=GitHub&algorithm=SHA256&digits=8&period=60",
            "imported note".to_string(),
        )
        .unwrap();

        assert_eq!(item.entry_type, EntryType::Totp);
        assert_eq!(item.issuer, "GitHub");
        assert_eq!(item.name, "alice@example.test");
        assert_eq!(item.secret, "JBSWY3DPEHPK3PXP");
        assert_eq!(item.period, 60);
        assert_eq!(item.digits, 8);
        assert_eq!(item.algorithm, OtpAlgorithm::Sha256);
        assert_eq!(item.note, "imported note");
    }

    #[test]
    fn item_draft_parses_steam_uri() {
        let draft = ItemDraft::from_uri("steam://J5GEIX2TIVBVERKU", String::new()).unwrap();

        assert_eq!(draft.entry_type, EntryType::Steam);
        assert_eq!(draft.issuer, "Steam");
        assert_eq!(draft.period, 30);
        assert_eq!(draft.digits, 5);
        assert_eq!(draft.algorithm, OtpAlgorithm::Sha1);
    }

    #[test]
    fn uri_parser_rejects_plain_secret() {
        let error = ItemDraft::from_uri("JBSWY3DPEHPK3PXP", String::new()).unwrap_err();

        assert!(matches!(error, DomainError::UnsupportedUri(_)));
    }

    #[test]
    fn authenticator_uri_kind_recognizes_supported_schemes() {
        assert_eq!(
            authenticator_uri_kind(" otpauth://totp/Test?secret=ABC "),
            Some(AuthenticatorUriKind::Otp)
        );
        assert_eq!(
            authenticator_uri_kind("STEAM://J5GEIX2TIVBVERKU"),
            Some(AuthenticatorUriKind::Steam)
        );
        assert_eq!(
            authenticator_uri_kind("otpauth-migration://offline?data=abc"),
            Some(AuthenticatorUriKind::GoogleMigration)
        );
        assert_eq!(authenticator_uri_kind("https://example.com"), None);
        assert_eq!(authenticator_uri_kind("JBSWY3DPEHPK3PXP"), None);
    }

    #[test]
    fn steam_item_round_trips_through_core_entry() {
        let item = ItemDraft {
            entry_type: EntryType::Steam,
            issuer: "Steam".to_string(),
            name: "steam-account".to_string(),
            note: String::new(),
            period: 30,
            digits: 5,
            algorithm: OtpAlgorithm::Sha1,
            secret: "J5GEIX2TIVBVERKU".to_string(),
        }
        .into_item(2.0)
        .unwrap();
        let restored =
            AuthenticatorItem::from_entry(item.to_entry().unwrap(), item.order, None).unwrap();
        assert_eq!(restored.entry_type, EntryType::Steam);
        assert_eq!(restored.issuer, "Steam");
        assert_eq!(restored.name, "steam-account");
    }

    #[test]
    fn generates_current_and_next_codes_with_core() {
        let item = test_totp_item();
        let codes = generate_codes(&[item], 0).unwrap();
        assert_eq!(codes.len(), 1);
        assert_eq!(codes[0].current_code.len(), 6);
        assert_eq!(codes[0].next_code.len(), 6);
        assert_ne!(codes[0].current_code, codes[0].next_code);
    }

    #[test]
    fn search_uses_clear_text_metadata() {
        let item = test_totp_item();
        assert!(item.matches_search("example"));
        assert!(item.matches_search("ALICE"));
        assert!(!item.matches_search("missing"));
    }

    #[test]
    fn debug_redacts_secret_and_uri() {
        let draft = test_totp_draft();
        let formatted = format!("{draft:?}");
        assert!(!formatted.contains("JBSWY3DPEHPK3PXP"));
        assert!(formatted.contains("<redacted>"));

        let item = test_totp_item();
        let formatted = format!("{item:?}");
        assert!(!formatted.contains("JBSWY3DPEHPK3PXP"));
        assert!(!formatted.contains("otpauth://"));
        assert!(formatted.contains("<redacted>"));
    }
}
