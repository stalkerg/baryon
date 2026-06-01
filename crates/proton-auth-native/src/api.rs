// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for proton-authenticator-gpui.

pub mod response;

use serde::{Deserialize, Deserializer};

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct ApiResponse {
    #[serde(rename = "Code", alias = "code")]
    code: ResponseCode,
    #[serde(rename = "Error", alias = "error", default)]
    error_message: Option<String>,
}

impl ApiResponse {
    #[allow(dead_code)]
    pub fn is_success(&self) -> bool {
        self.code == ResponseCode::Success
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResponseCode {
    Unknown = 0,
    Unauthorized = 401,
    Forbidden = 403,
    RequestTimeout = 408,
    Success = 1000,
    MultipleResponses = 1001,
    InvalidRequirements = 2000,
    InvalidValue = 2001,
    AlreadyExists = 2500,
    DoesNotExist = 2501,
    Timeout = 2503,
    IncompatibleState = 2511,
    InvalidApp = 5002,
    OutdatedApp = 5003,
    Offline = 7001,
    IncorrectLoginCredentials = 8002,
    AccountDeleted = 10002,
    AccountDisabled = 10003,
    InvalidRefreshToken = 10013,
    NoActiveSubscription = 22110,
    UnknownAddress = 33102,
}

impl<'de> Deserialize<'de> for ResponseCode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let code = i64::deserialize(deserializer)?;
        Ok(match code {
            401 => Self::Unauthorized,
            403 => Self::Forbidden,
            408 => Self::RequestTimeout,
            1000 => Self::Success,
            1001 => Self::MultipleResponses,
            2000 => Self::InvalidRequirements,
            2001 => Self::InvalidValue,
            2500 => Self::AlreadyExists,
            2501 => Self::DoesNotExist,
            2503 => Self::Timeout,
            2511 => Self::IncompatibleState,
            5002 => Self::InvalidApp,
            5003 => Self::OutdatedApp,
            7001 => Self::Offline,
            8002 => Self::IncorrectLoginCredentials,
            10002 => Self::AccountDeleted,
            10003 => Self::AccountDisabled,
            10013 => Self::InvalidRefreshToken,
            22110 => Self::NoActiveSubscription,
            33102 => Self::UnknownAddress,
            _ => Self::Unknown,
        })
    }
}
