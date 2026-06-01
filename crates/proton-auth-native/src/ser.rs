// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for proton-authenticator-gpui.

use crate::PasswordMode;

/// Serializable credentials needed to resume a Proton API session without re-authenticating.
#[derive(Debug, Clone, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StoredCredentials {
    session_id: String,
    username: String,
    user_id: String,
    access_token: String,
    refresh_token: String,
    scopes: Vec<String>,
    is_waiting_for_second_factor_code: bool,
    password_mode: PasswordMode,
}

impl StoredCredentials {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        session_id: String,
        username: String,
        user_id: String,
        access_token: String,
        refresh_token: String,
        scopes: Vec<String>,
        is_waiting_for_second_factor_code: bool,
        password_mode: PasswordMode,
    ) -> Self {
        Self {
            session_id,
            username,
            user_id,
            access_token,
            refresh_token,
            scopes,
            is_waiting_for_second_factor_code,
            password_mode,
        }
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    pub fn access_token(&self) -> &str {
        &self.access_token
    }

    pub fn refresh_token(&self) -> &str {
        &self.refresh_token
    }

    pub fn scopes(&self) -> &[String] {
        &self.scopes
    }

    pub fn is_waiting_for_second_factor_code(&self) -> bool {
        self.is_waiting_for_second_factor_code
    }

    pub fn password_mode(&self) -> PasswordMode {
        self.password_mode
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_credentials_round_trip_json() {
        let credentials = StoredCredentials::new(
            "session-id".to_string(),
            "alice@example.test".to_string(),
            "user-id".to_string(),
            "access-token".to_string(),
            "refresh-token".to_string(),
            vec!["full".to_string()],
            false,
            PasswordMode::Single,
        );

        let encoded = serde_json::to_vec(&credentials).unwrap();
        let decoded: StoredCredentials = serde_json::from_slice(&encoded).unwrap();

        assert_eq!(decoded, credentials);
    }
}
