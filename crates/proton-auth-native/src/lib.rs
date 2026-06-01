// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for proton-authenticator-gpui.

//! Minimal native Proton auth/session layer for proton-authenticator-gpui.
//!
//! This crate intentionally contains only the authentication/session/account-key
//! surface required by the native Authenticator sync implementation.

pub mod account;
pub mod api;
pub mod auth;
pub mod client;
pub mod keys;
pub mod secret;
pub mod ser;
pub mod session;
pub mod users;
pub mod utils;

pub use utils::{AppVersionConfiguration, ReleaseChannel};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct SessionId(String);

impl SessionId {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    pub fn raw(&self) -> &String {
        &self.0
    }
}

impl std::fmt::Display for SessionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct UserId(String);

impl UserId {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    pub fn raw(&self) -> &String {
        &self.0
    }
}

impl std::fmt::Display for UserId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct EventId(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordMode {
    Single = 1,
    Dual = 2,
}

impl<'de> Deserialize<'de> for PasswordMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = i32::deserialize(deserializer)?;
        Ok(match value {
            2 => Self::Dual,
            _ => Self::Single,
        })
    }
}

impl Serialize for PasswordMode {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let value = match self {
            Self::Single => 1,
            Self::Dual => 2,
        };
        serializer.serialize_i32(value)
    }
}
