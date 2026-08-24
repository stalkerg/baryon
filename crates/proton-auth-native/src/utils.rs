// SPDX-License-Identifier: MIT
//
// Derived from proton-sdk-rs2.
// Copyright © 2026 tirbofish
// Modified for Baryon.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

/// Release channel for the application version.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ReleaseChannel {
    /// Stable production release.
    #[default]
    Stable,
    /// Beta/preview release.
    Beta,
    /// Release candidate.
    RC,
    /// Alpha/early development release.
    Alpha,
}

impl Display for ReleaseChannel {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ReleaseChannel::Stable => write!(f, "stable"),
            ReleaseChannel::Beta => write!(f, "beta"),
            ReleaseChannel::RC => write!(f, "RC"),
            ReleaseChannel::Alpha => write!(f, "alpha"),
        }
    }
}

/// Builds the Proton `x-pm-appversion` header value used by the native session layer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppVersionConfiguration {
    pub app_name: String,
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub build_number: Option<u64>,
    pub channel: Option<ReleaseChannel>,
    pub channel_suffix: Option<String>,
    pub is_dev: bool,
    pub build_metadata: Option<String>,
}

impl Default for AppVersionConfiguration {
    fn default() -> Self {
        Self {
            app_name: String::from("baryon"),
            major: 0,
            minor: 1,
            patch: 0,
            build_number: None,
            channel: Some(ReleaseChannel::Alpha),
            channel_suffix: None,
            is_dev: true,
            build_metadata: None,
        }
    }
}

impl AppVersionConfiguration {
    pub fn new(app_name: impl Into<String>, major: u64, minor: u64, patch: u64) -> Self {
        Self {
            app_name: app_name.into(),
            major,
            minor,
            patch,
            build_number: None,
            channel: None,
            channel_suffix: None,
            is_dev: false,
            build_metadata: None,
        }
    }

    fn normalized_app_name(&self) -> String {
        self.app_name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect::<String>()
            .trim_matches('_')
            .to_string()
    }
}

impl Display for AppVersionConfiguration {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let app_name = self.normalized_app_name();
        let app_name = if app_name.is_empty() {
            "baryon"
        } else {
            &app_name
        };

        // Keep Proton's external client header shape from the donor SDK while using this app name.
        write!(
            f,
            "external-drive-{}@{}.{}.{}",
            app_name, self.major, self.minor, self.patch
        )?;

        if let Some(build_num) = self.build_number {
            write!(f, ".{}", build_num)?;
        }
        if let Some(ref channel) = self.channel {
            write!(f, "-{}", channel)?;
            if let Some(ref suffix) = self.channel_suffix {
                write!(f, "{}", suffix)?;
            }
        }
        if self.is_dev {
            write!(f, ".dev")?;
        }
        if let Some(ref metadata) = self.build_metadata {
            write!(f, "+{}", metadata)?;
        }

        Ok(())
    }
}

pub(crate) async fn decode_json<T: DeserializeOwned>(
    response: reqwest::Response,
) -> anyhow::Result<T> {
    let body = response.bytes().await?;
    Ok(serde_json::from_slice::<T>(&body)?)
}

pub(crate) fn endpoint(base_url: &http::Uri, path: &str) -> anyhow::Result<reqwest::Url> {
    if path.starts_with("http://") || path.starts_with("https://") {
        return Ok(reqwest::Url::parse(path)?);
    }

    let base = reqwest::Url::parse(&base_url.to_string())?;
    Ok(base.join(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_version_uses_normalized_app_name() {
        let version = AppVersionConfiguration::new("Baryon", 1, 2, 3);
        assert_eq!(version.to_string(), "external-drive-baryon@1.2.3");
    }
}
