// SPDX-License-Identifier: MIT

use crate::api::{ApiResponse, ResponseCode};
use reqwest::{StatusCode, Url};
use thiserror::Error;

const MAX_ERROR_BODY_LEN: usize = 2048;

#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("HTTP status {status} for url ({url}): {body}")]
pub struct ProtonHttpError {
    status: StatusCode,
    url: String,
    body: String,
    response_code: Option<ResponseCode>,
}

impl ProtonHttpError {
    fn from_body(status: StatusCode, url: String, body: Result<String, String>) -> Self {
        let (body, response_code) = match body {
            Ok(body) => {
                let response_code = serde_json::from_str::<ApiResponse>(&body)
                    .ok()
                    .map(|response| response.code());
                (sanitize_error_body(&body), response_code)
            }
            Err(error) => (format!("<failed to read response body: {error}>"), None),
        };

        Self {
            status,
            url,
            body,
            response_code,
        }
    }

    pub fn status(&self) -> StatusCode {
        self.status
    }

    pub fn response_code(&self) -> Option<ResponseCode> {
        self.response_code
    }

    pub fn is_incorrect_login_credentials(&self) -> bool {
        self.response_code == Some(ResponseCode::IncorrectLoginCredentials)
    }

    pub fn requires_reauthentication(&self) -> bool {
        self.status == StatusCode::UNAUTHORIZED
            || self.response_code == Some(ResponseCode::InvalidRefreshToken)
    }
}

pub async fn ensure_successful_response(
    response: reqwest::Response,
) -> Result<reqwest::Response, ProtonHttpError> {
    if response.status().is_success() {
        return Ok(response);
    }

    let response = read_response_text(response).await;
    Err(ProtonHttpError::from_body(
        response.status,
        response.url,
        response.body,
    ))
}

pub(crate) struct ProtonResponseText {
    pub status: StatusCode,
    pub url: String,
    pub body: Result<String, String>,
}

pub(crate) async fn read_response_text(response: reqwest::Response) -> ProtonResponseText {
    let status = response.status();
    let url = sanitized_url(response.url());
    let body = response.text().await.map_err(|error| error.to_string());
    ProtonResponseText { status, url, body }
}

pub(crate) fn sanitize_error_body(body: &str) -> String {
    truncate_error_body(&redact_error_body(body))
}

fn sanitized_url(url: &Url) -> String {
    let mut url = url.clone();
    url.set_query(None);
    url.set_fragment(None);
    url.to_string()
}

fn truncate_error_body(body: &str) -> String {
    if body.len() <= MAX_ERROR_BODY_LEN {
        return body.to_string();
    }

    let truncate_at = body
        .char_indices()
        .map(|(index, _)| index)
        .take_while(|index| *index <= MAX_ERROR_BODY_LEN)
        .last()
        .unwrap_or(0);
    let mut truncated = body[..truncate_at].to_string();
    truncated.push_str("…<truncated>");
    truncated
}

fn redact_error_body(body: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(body) {
        Ok(mut value) => {
            redact_json_value(&mut value);
            serde_json::to_string(&value)
                .unwrap_or_else(|_| "<redacted unparsable error body>".to_string())
        }
        Err(_) => {
            if may_contain_secret(body) {
                "<redacted potentially sensitive error body>".to_string()
            } else {
                body.to_string()
            }
        }
    }
}

fn redact_json_value(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, value) in map.iter_mut() {
                if is_sensitive_json_key(key) {
                    *value = serde_json::Value::String("<redacted>".to_string());
                } else {
                    redact_json_value(value);
                }
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                redact_json_value(item);
            }
        }
        _ => {}
    }
}

fn is_sensitive_json_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key.contains("token")
        || key.contains("secret")
        || key.contains("key")
        || key.contains("proof")
        || key.contains("password")
        || key.contains("passphrase")
        || key == "authorization"
        || key == "uid"
}

fn may_contain_secret(body: &str) -> bool {
    let body = body.to_ascii_lowercase();
    body.contains("token")
        || body.contains("secret")
        || body.contains("key")
        || body.contains("proof")
        || body.contains("password")
        || body.contains("passphrase")
        || body.contains("authorization")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_error_classification_precedes_redaction() {
        let error = ProtonHttpError::from_body(
            StatusCode::UNPROCESSABLE_ENTITY,
            sanitized_url(
                &Url::parse("https://example.test/core/v4/users/unlock?token=secret").unwrap(),
            ),
            Ok(
                r#"{"Code":8002,"Error":"Incorrect login credentials","AccessToken":"secret"}"#
                    .to_string(),
            ),
        );

        assert_eq!(
            error.response_code(),
            Some(ResponseCode::IncorrectLoginCredentials)
        );
        assert!(!error.to_string().contains("token=secret"));
        assert!(!error.to_string().contains("\"secret\""));
        assert!(error.to_string().contains("<redacted>"));
    }

    #[test]
    fn non_json_secret_like_bodies_are_fully_redacted() {
        assert_eq!(
            sanitize_error_body("password=do-not-log-this"),
            "<redacted potentially sensitive error body>"
        );
    }

    #[test]
    fn large_error_bodies_are_truncated_at_a_character_boundary() {
        let body = "é".repeat(MAX_ERROR_BODY_LEN);
        let sanitized = sanitize_error_body(&body);

        assert!(sanitized.ends_with("…<truncated>"));
        assert!(sanitized.len() < body.len());
    }
}
