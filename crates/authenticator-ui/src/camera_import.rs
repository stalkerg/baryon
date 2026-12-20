// SPDX-License-Identifier: GPL-3.0-only

use authenticator_domain::authenticator_uri_kind;
use proton_authenticator::qr::parse_qr_code;

pub(crate) type CameraScanSender = tokio::sync::mpsc::UnboundedSender<CameraScanEvent>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CameraPreview {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CameraScanStatus {
    OpeningDevice,
    PortalFallback,
    RequestingAccess,
    Connected,
    WaitingForFrames,
    ReceivingFrames { size: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CameraScanError {
    NoQrInImage,
    Cancelled,
    PermissionDenied(String),
    NoPortalCamera,
    Timeout,
    StreamEnded,
    NoPortalStream,
    NoDevice,
    #[cfg(not(target_os = "linux"))]
    UnsupportedPlatform,
    ChannelClosed,
    TaskFailed(String),
    PortalStreamFailed(String),
    OpenPortalFailed(String),
    QueryPortalFailed(String),
    QrNotFound(String),
    ScanFailed {
        portal: Box<CameraScanError>,
        direct: Box<CameraScanError>,
    },
    Technical(String),
}

impl From<String> for CameraScanError {
    fn from(message: String) -> Self {
        Self::Technical(message)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CameraScanEvent {
    Status(CameraScanStatus),
    Preview(CameraPreview),
}

pub(crate) fn scan_authenticator_qr_image(bytes: &[u8]) -> Result<String, CameraScanError> {
    parse_qr_code(bytes)
        .filter(|text| authenticator_uri_kind(text).is_some())
        .ok_or(CameraScanError::NoQrInImage)
}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::scan_google_authenticator_qr_from_camera;

#[cfg(not(target_os = "linux"))]
pub(crate) async fn scan_google_authenticator_qr_from_camera(
    _timeout: std::time::Duration,
    _events: tokio::sync::mpsc::UnboundedSender<CameraScanEvent>,
    _cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<String, CameraScanError> {
    Err(CameraScanError::UnsupportedPlatform)
}

#[cfg(test)]
mod tests {
    use super::{CameraScanError, scan_authenticator_qr_image};

    #[test]
    fn image_scan_reports_a_typed_missing_qr_error() {
        assert_eq!(
            scan_authenticator_qr_image(b"not an image"),
            Err(CameraScanError::NoQrInImage)
        );
    }
}
