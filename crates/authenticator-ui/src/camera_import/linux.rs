// SPDX-License-Identifier: GPL-3.0-only

mod frame;
mod portal;
mod v4l2;

use super::{CameraPreview, CameraScanError, CameraScanEvent, CameraScanSender, CameraScanStatus};
use portal::scan_with_camera_portal;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use v4l2::scan_v4l2_devices;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CameraBackendPreference {
    Auto,
    Portal,
    V4l2,
}

impl CameraBackendPreference {
    fn from_env() -> Self {
        match std::env::var("BARYON_CAMERA_BACKEND") {
            Ok(value) if value.eq_ignore_ascii_case("portal") => Self::Portal,
            Ok(value) if value.eq_ignore_ascii_case("pipewire") => Self::Portal,
            Ok(value) if value.eq_ignore_ascii_case("v4l2") => Self::V4l2,
            Ok(value) if value.eq_ignore_ascii_case("video") => Self::V4l2,
            Ok(value) if value.eq_ignore_ascii_case("direct") => Self::V4l2,
            Ok(value) if value.eq_ignore_ascii_case("auto") => Self::Auto,
            Ok(value) => {
                tracing::warn!(
                    value,
                    "unknown BARYON_CAMERA_BACKEND value; using automatic camera backend"
                );
                Self::Auto
            }
            Err(_) => Self::Auto,
        }
    }
}

pub(crate) async fn scan_google_authenticator_qr_from_camera(
    timeout: Duration,
    events: CameraScanSender,
    cancelled: Arc<AtomicBool>,
) -> Result<String, CameraScanError> {
    match CameraBackendPreference::from_env() {
        CameraBackendPreference::Portal => {
            tracing::info!("forcing camera portal backend from BARYON_CAMERA_BACKEND");
            return scan_with_camera_portal(timeout, events, cancelled).await;
        }
        CameraBackendPreference::V4l2 => {
            tracing::info!("forcing direct V4L2 backend from BARYON_CAMERA_BACKEND");
            send_status(&events, CameraScanStatus::OpeningDevice);
            return tokio::task::spawn_blocking(move || {
                scan_v4l2_devices(timeout, events, cancelled)
            })
            .await
            .map_err(|error| CameraScanError::TaskFailed(error.to_string()))?;
        }
        CameraBackendPreference::Auto => {}
    }

    match scan_with_camera_portal(timeout, events.clone(), cancelled.clone()).await {
        Ok(text) => Ok(text),
        Err(error) if cancelled.load(Ordering::Relaxed) => Err(error),
        Err(error @ CameraScanError::PermissionDenied(_)) => Err(error),
        Err(portal_error) => {
            tracing::warn!(error = ?portal_error, "camera portal scan failed; falling back to V4L2");
            send_status(&events, CameraScanStatus::PortalFallback);

            tokio::task::spawn_blocking(move || scan_v4l2_devices(timeout, events, cancelled))
                .await
                .map_err(|error| CameraScanError::TaskFailed(error.to_string()))?
                .map_err(|direct_error| CameraScanError::ScanFailed {
                    portal: Box::new(portal_error),
                    direct: Box::new(direct_error),
                })
        }
    }
}

fn send_status(events: &CameraScanSender, status: CameraScanStatus) {
    let _ = events.send(CameraScanEvent::Status(status));
}
