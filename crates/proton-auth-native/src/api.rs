// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for Baryon.

pub mod response;

use serde::{Deserialize, Deserializer};
use thiserror::Error;

#[derive(Debug, Clone, Deserialize)]
pub struct ApiResponse {
    #[serde(rename = "Code", alias = "code")]
    code: ResponseCode,
    #[serde(rename = "Error", alias = "error", default)]
    error_message: Option<String>,
}

impl ApiResponse {
    pub fn is_success(&self) -> bool {
        self.code == ResponseCode::Success
    }

    pub fn code(&self) -> ResponseCode {
        self.code
    }

    pub fn ensure_success(&self) -> Result<(), ApiResponseError> {
        if self.is_success() {
            return Ok(());
        }

        let message = self
            .error_message
            .as_deref()
            .filter(|message| !message.trim().is_empty())
            .unwrap_or("Proton API request failed")
            .to_string();
        Err(ApiResponseError {
            code: self.code,
            message,
        })
    }
}

#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("{message} (Proton response code {code:?})")]
pub struct ApiResponseError {
    code: ResponseCode,
    message: String,
}

impl ApiResponseError {
    pub fn code(&self) -> ResponseCode {
        self.code
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ResponseCode {
    Unknown(i64),
    Unauthorized,
    Forbidden,
    RequestTimeout,
    Success,
    MultipleResponses,
    InvalidRequirements,
    InvalidValue,
    AlreadyExists,
    DoesNotExist,
    Timeout,
    IncompatibleState,
    InvalidApp,
    OutdatedApp,
    Offline,
    IncorrectLoginCredentials,
    AccountDeleted,
    AccountDisabled,
    InvalidRefreshToken,
    NoActiveSubscription,
    UnknownAddress,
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
            _ => Self::Unknown(code),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_response_rejects_application_level_error() {
        let response: ApiResponse = serde_json::from_str(
            r#"{"Code":12087,"Error":"Invalid two-factor authentication code"}"#,
        )
        .unwrap();

        let error = response.ensure_success().unwrap_err().to_string();
        assert!(error.contains("Invalid two-factor authentication code"));
        assert!(error.contains("Unknown(12087)"));
    }

    #[test]
    fn api_response_accepts_success_code() {
        let response: ApiResponse = serde_json::from_str(r#"{"Code":1000}"#).unwrap();

        response.ensure_success().unwrap();
    }
}
