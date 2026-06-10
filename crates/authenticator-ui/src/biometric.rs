// SPDX-License-Identifier: GPL-3.0-only

use futures::StreamExt;
use std::fmt;
use std::time::Duration;
use tokio::time::timeout;
use zbus::zvariant::OwnedObjectPath;
use zbus::{Connection, Proxy};

const FPRINT_SERVICE: &str = "net.reactivated.Fprint";
const FPRINT_MANAGER_PATH: &str = "/net/reactivated/Fprint/Manager";
const FPRINT_MANAGER_INTERFACE: &str = "net.reactivated.Fprint.Manager";
const FPRINT_DEVICE_INTERFACE: &str = "net.reactivated.Fprint.Device";
const FPRINT_VERIFY_TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FingerprintError {
    Unavailable(String),
    NoDevice(String),
    NoEnrolledFingers,
    NoMatch,
    TimedOut,
    Failed(String),
}

impl fmt::Display for FingerprintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(error) => write!(f, "fingerprint service unavailable: {error}"),
            Self::NoDevice(error) => write!(f, "no fingerprint reader available: {error}"),
            Self::NoEnrolledFingers => f.write_str("no enrolled fingerprints for this user"),
            Self::NoMatch => f.write_str("fingerprint did not match"),
            Self::TimedOut => f.write_str("fingerprint verification timed out"),
            Self::Failed(error) => write!(f, "fingerprint verification failed: {error}"),
        }
    }
}

impl std::error::Error for FingerprintError {}

pub async fn verify_fingerprint() -> Result<(), FingerprintError> {
    let connection = Connection::system()
        .await
        .map_err(|error| FingerprintError::Unavailable(error.to_string()))?;
    let manager = Proxy::new(
        &connection,
        FPRINT_SERVICE,
        FPRINT_MANAGER_PATH,
        FPRINT_MANAGER_INTERFACE,
    )
    .await
    .map_err(map_connection_error)?;

    let device_path: OwnedObjectPath = manager
        .call("GetDefaultDevice", &())
        .await
        .map_err(map_device_error)?;
    let device_path_label = device_path.to_string();
    let device = Proxy::new(
        &connection,
        FPRINT_SERVICE,
        device_path.as_str(),
        FPRINT_DEVICE_INTERFACE,
    )
    .await
    .map_err(map_connection_error)?;

    device
        .call::<_, _, ()>("Claim", &"")
        .await
        .map_err(map_device_error)?;
    tracing::debug!(device_path = %device_path_label, "claimed fingerprint device");

    let result = verify_on_claimed_device(&device).await;
    cleanup_device(&device).await;
    result
}

async fn verify_on_claimed_device(device: &Proxy<'_>) -> Result<(), FingerprintError> {
    let enrolled: Vec<String> = device
        .call("ListEnrolledFingers", &"")
        .await
        .map_err(map_device_error)?;
    if enrolled.is_empty() {
        return Err(FingerprintError::NoEnrolledFingers);
    }
    tracing::debug!(
        enrolled_fingers = enrolled.len(),
        "starting fingerprint verification"
    );

    let mut verify_status = device
        .receive_signal("VerifyStatus")
        .await
        .map_err(map_connection_error)?;
    device
        .call::<_, _, ()>("VerifyStart", &"any")
        .await
        .map_err(map_device_error)?;

    timeout(FPRINT_VERIFY_TIMEOUT, async {
        while let Some(message) = verify_status.next().await {
            let (status, done): (String, bool) = message
                .body()
                .deserialize()
                .map_err(|error| FingerprintError::Failed(error.to_string()))?;
            tracing::debug!(%status, done, "fingerprint verification status");
            match verify_status_result(&status, done) {
                FingerprintStatusResult::Success => return Ok(()),
                FingerprintStatusResult::Retry => {}
                FingerprintStatusResult::NoMatch => return Err(FingerprintError::NoMatch),
                FingerprintStatusResult::Failed => return Err(FingerprintError::Failed(status)),
            }
        }

        Err(FingerprintError::Failed(
            "fingerprint status stream ended".to_string(),
        ))
    })
    .await
    .map_err(|_| FingerprintError::TimedOut)?
}

async fn cleanup_device(device: &Proxy<'_>) {
    if let Err(error) = device.call::<_, _, ()>("VerifyStop", &()).await {
        tracing::debug!(%error, "failed to stop fingerprint verification");
    }
    if let Err(error) = device.call::<_, _, ()>("Release", &()).await {
        tracing::debug!(%error, "failed to release fingerprint device");
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FingerprintStatusResult {
    Success,
    Retry,
    NoMatch,
    Failed,
}

fn verify_status_result(status: &str, done: bool) -> FingerprintStatusResult {
    match status {
        "verify-match" => FingerprintStatusResult::Success,
        "verify-no-match" if done => FingerprintStatusResult::NoMatch,
        "verify-no-match" => FingerprintStatusResult::Retry,
        retry if retry.starts_with("verify-retry-") && done => FingerprintStatusResult::NoMatch,
        retry if retry.starts_with("verify-retry-") => FingerprintStatusResult::Retry,
        _ if done => FingerprintStatusResult::Failed,
        _ => FingerprintStatusResult::Retry,
    }
}

fn map_connection_error(error: zbus::Error) -> FingerprintError {
    FingerprintError::Unavailable(error.to_string())
}

fn map_device_error(error: zbus::Error) -> FingerprintError {
    let message = error.to_string();
    if message.contains("NoSuchDevice")
        || message.contains("No devices")
        || message.contains("net.reactivated.Fprint.Error.NoSuchDevice")
    {
        FingerprintError::NoDevice(message)
    } else {
        FingerprintError::Failed(message)
    }
}

#[cfg(test)]
mod tests {
    use super::{FingerprintStatusResult, verify_status_result};

    #[test]
    fn fingerprint_statuses_are_classified() {
        assert_eq!(
            verify_status_result("verify-match", true),
            FingerprintStatusResult::Success
        );
        assert_eq!(
            verify_status_result("verify-no-match", true),
            FingerprintStatusResult::NoMatch
        );
        assert_eq!(
            verify_status_result("verify-no-match", false),
            FingerprintStatusResult::Retry
        );
        assert_eq!(
            verify_status_result("verify-retry-scan", false),
            FingerprintStatusResult::Retry
        );
        assert_eq!(
            verify_status_result("verify-retry-scan", true),
            FingerprintStatusResult::NoMatch
        );
        assert_eq!(
            verify_status_result("verify-disconnected", true),
            FingerprintStatusResult::Failed
        );
    }
}
