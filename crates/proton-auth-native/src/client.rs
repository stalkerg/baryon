// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for Baryon.

use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{ACCEPT, HeaderMap, HeaderValue};

use crate::auth::{TokenCredential, redact_error_body, truncate_error_body};
use crate::utils::AppVersionConfiguration;

#[derive(Default)]
pub struct ProtonClientOptions {
    /// Overrides the default Proton API base URL.
    pub base_url: Option<http::Uri>,
    /// Custom `User-Agent` header value sent with every request.
    pub user_agent: Option<String>,
    /// TLS verification strictness; defaults to `Strict`.
    pub tls_policy: Option<ProtonClientTlsPolicy>,
    /// URI that the token-refresh flow redirects to after a successful refresh.
    pub refresh_redirect_uri: Option<http::Uri>,
    /// BCP-47 language tag forwarded to the Proton API.
    pub bindings_language: Option<String>,
}

#[derive(Clone)]
pub struct ProtonClientConfiguration {
    pub base_url: http::Uri,
    pub app_version: AppVersionConfiguration,
    pub user_agent: String,
    pub tls_policy: ProtonClientTlsPolicy,
    pub refresh_redirect_uri: http::Uri,
    pub bindings_language: Option<String>,
}

impl ProtonClientConfiguration {
    pub fn new(
        app_version: AppVersionConfiguration,
        options: ProtonClientOptions,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            base_url: options.base_url.unwrap_or(ProtonApiDefaults::base_url()),
            app_version,
            user_agent: options.user_agent.unwrap_or_default(),
            tls_policy: options.tls_policy.unwrap_or(ProtonClientTlsPolicy::Strict),
            refresh_redirect_uri: options
                .refresh_redirect_uri
                .unwrap_or(ProtonApiDefaults::refresh_redirect_uri()),
            bindings_language: options.bindings_language,
        })
    }

    pub fn get_http_client(
        &self,
        base_route_path: Option<String>,
        attempt_timeout: Option<Duration>,
        total_timeout: Option<Duration>,
    ) -> anyhow::Result<reqwest::Client> {
        let _base_address = reqwest::Url::parse(&self.base_url.to_string())?
            .join(base_route_path.unwrap_or_default().as_str())?;

        let mut default_headers = HeaderMap::new();
        default_headers.insert(
            "x-pm-appversion",
            HeaderValue::from_str(self.app_version.to_string().as_str())?,
        );
        default_headers.insert(
            "Language",
            HeaderValue::from_str(self.bindings_language.as_deref().unwrap_or("en"))?,
        );
        default_headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/vnd.protonmail.v1+json"),
        );

        let mut builder = reqwest::Client::builder().default_headers(default_headers);
        if self.user_agent.is_empty() {
            builder = builder.user_agent(ProtonApiDefaults::user_agent());
        } else {
            builder = builder.user_agent(self.user_agent.clone());
        }
        if let Some(connect_timeout) = attempt_timeout {
            builder = builder.connect_timeout(connect_timeout);
        }
        if let Some(total_request_timeout) = total_timeout {
            builder = builder.timeout(total_request_timeout);
        }
        if !matches!(self.tls_policy, ProtonClientTlsPolicy::Strict) {
            builder = builder.danger_accept_invalid_certs(true);
        }

        Ok(builder.build()?)
    }
}

pub struct ProtonApiDefaults;

impl ProtonApiDefaults {
    pub fn user_agent() -> String {
        format!(
            "Baryon/{} (Rust; {})",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS
        )
    }

    pub fn base_url() -> http::Uri {
        "https://drive-api.proton.me/"
            .parse()
            .expect("invalid default Proton API base URL")
    }

    pub fn refresh_redirect_uri() -> http::Uri {
        "https://proton.me"
            .parse()
            .expect("invalid default refresh redirect URI")
    }
}

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord,
)]
#[repr(i32)]
pub enum ProtonClientTlsPolicy {
    Strict = 0,
    NoCertificatePinning = 1,
    NoCertificateValidation = 2,
}

pub(crate) async fn send_get_with_token_refresh(
    http_client: &reqwest::Client,
    token_credential: &TokenCredential,
    url: reqwest::Url,
) -> anyhow::Result<reqwest::Response> {
    let (access_token, _) = token_credential.get_tokens().await?;
    let session_id = token_credential.session_id();

    let first = http_client
        .get(url.clone())
        .bearer_auth(access_token.clone())
        .header("x-pm-uid", session_id.raw())
        .send()
        .await?;

    log::debug!("Proton GET {} returned {}", url.path(), first.status());
    if first.status() == StatusCode::UNAUTHORIZED {
        let refreshed = token_credential
            .get_refreshed_access_token(access_token)
            .await?;
        let refreshed = http_client
            .get(url)
            .bearer_auth(refreshed)
            .header("x-pm-uid", session_id.raw())
            .send()
            .await?;
        log::debug!(
            "refreshed Proton GET {} returned {}",
            refreshed.url().path(),
            refreshed.status()
        );
        error_for_status_with_body(refreshed).await
    } else {
        error_for_status_with_body(first).await
    }
}

async fn error_for_status_with_body(
    response: reqwest::Response,
) -> anyhow::Result<reqwest::Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }

    let url = response.url().clone();
    let body = response
        .text()
        .await
        .unwrap_or_else(|error| format!("<failed to read response body: {error}>"));
    let body = truncate_error_body(&redact_error_body(&body));

    if status.is_client_error() {
        anyhow::bail!("HTTP status client error ({status}) for url ({url}): {body}");
    } else if status.is_server_error() {
        anyhow::bail!("HTTP status server error ({status}) for url ({url}): {body}");
    } else {
        anyhow::bail!("HTTP status error ({status}) for url ({url}): {body}");
    }
}
