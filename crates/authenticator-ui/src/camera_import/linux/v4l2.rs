// SPDX-License-Identifier: GPL-3.0-only

use super::frame::{
    DecodedFrame, PreviewThrottle, bgr3_frame_to_luma, compressed_frame_to_luma,
    gray8_frame_to_luma, maybe_send_preview, rgb3_frame_to_luma, uyvy_frame_to_luma,
    yuyv_frame_to_luma,
};
use super::{CameraScanError, CameraScanSender};
use authenticator_domain::authenticator_uri_kind;
use proton_authenticator::qr::parse_qr_code;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

const FRAME_INTERVAL: Duration = Duration::from_millis(90);
const DEVICE_LIMIT: u8 = 10;
const RESOLUTION_CANDIDATES: &[(u32, u32)] = &[
    (1280, 720),
    (1024, 768),
    (800, 600),
    (640, 480),
    (1920, 1080),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FrameFormat {
    Mjpg,
    Jpeg,
    Yuyv,
    Yuy2,
    Uyvy,
    Rgb3,
    Bgr3,
    Grey,
}

impl FrameFormat {
    fn fourcc(self) -> &'static [u8; 4] {
        match self {
            Self::Mjpg => b"MJPG",
            Self::Jpeg => b"JPEG",
            Self::Yuyv => b"YUYV",
            Self::Yuy2 => b"YUY2",
            Self::Uyvy => b"UYVY",
            Self::Rgb3 => b"RGB3",
            Self::Bgr3 => b"BGR3",
            Self::Grey => b"GREY",
        }
    }

    fn decode(self, frame: &[u8], resolution: (u32, u32)) -> Result<DecodedFrame, String> {
        match self {
            Self::Mjpg | Self::Jpeg => compressed_frame_to_luma(frame),
            Self::Yuyv | Self::Yuy2 => yuyv_frame_to_luma(frame, resolution),
            Self::Uyvy => uyvy_frame_to_luma(frame, resolution),
            Self::Rgb3 => rgb3_frame_to_luma(frame, resolution),
            Self::Bgr3 => bgr3_frame_to_luma(frame, resolution),
            Self::Grey => gray8_frame_to_luma(frame, resolution),
        }
    }

    fn from_fourcc(fourcc: [u8; 4]) -> Option<Self> {
        match &fourcc {
            b"MJPG" => Some(Self::Mjpg),
            b"JPEG" => Some(Self::Jpeg),
            b"YUYV" => Some(Self::Yuyv),
            b"YUY2" => Some(Self::Yuy2),
            b"UYVY" => Some(Self::Uyvy),
            b"RGB3" => Some(Self::Rgb3),
            b"BGR3" => Some(Self::Bgr3),
            b"GREY" => Some(Self::Grey),
            _ => None,
        }
    }
}

const FORMAT_CANDIDATES: &[FrameFormat] = &[
    FrameFormat::Mjpg,
    FrameFormat::Jpeg,
    FrameFormat::Yuyv,
    FrameFormat::Yuy2,
    FrameFormat::Uyvy,
    FrameFormat::Rgb3,
    FrameFormat::Bgr3,
    FrameFormat::Grey,
];

pub(super) fn scan_v4l2_devices(
    timeout: Duration,
    events: CameraScanSender,
    cancelled: Arc<AtomicBool>,
) -> Result<String, CameraScanError> {
    scan_v4l2_devices_with_candidates(timeout, events, cancelled, camera_device_candidates())
}

fn scan_v4l2_devices_with_candidates(
    timeout: Duration,
    events: CameraScanSender,
    cancelled: Arc<AtomicBool>,
    devices: Vec<PathBuf>,
) -> Result<String, CameraScanError> {
    let deadline = Instant::now() + timeout;
    if devices.is_empty() {
        return Err(CameraScanError::NoDevice);
    }

    let mut attempts = Vec::new();
    for device in devices {
        if cancelled.load(Ordering::Relaxed) {
            return Err(CameraScanError::Cancelled);
        }
        if Instant::now() >= deadline {
            break;
        }
        tracing::info!(device = %device.display(), "trying camera device");
        match scan_device(&device, deadline, &events, &cancelled) {
            Ok(text) => return Ok(text),
            Err(error) => {
                tracing::debug!(device = %device.display(), %error, "camera QR scan failed for device");
                attempts.push(format!("{}: {error}", device.display()));
            }
        }
    }

    if cancelled.load(Ordering::Relaxed) {
        Err(CameraScanError::Cancelled)
    } else if attempts.is_empty() {
        Err(CameraScanError::Timeout)
    } else {
        Err(CameraScanError::QrNotFound(attempts.join("; ")))
    }
}

fn scan_device(
    device: &Path,
    deadline: Instant,
    events: &CameraScanSender,
    cancelled: &Arc<AtomicBool>,
) -> Result<String, String> {
    let configs = device_configs(device).unwrap_or_else(|error| {
        tracing::debug!(device = %device.display(), %error, "failed to enumerate camera device formats");
        fallback_device_configs()
    });
    for (format, resolution) in configs {
        if cancelled.load(Ordering::Relaxed) {
            return Err("cancelled".to_string());
        }
        if Instant::now() >= deadline {
            return Err("timed out".to_string());
        }
        match scan_device_config(device, format, resolution, deadline, events, cancelled) {
            Ok(text) => return Ok(text),
            Err(error) => {
                tracing::debug!(
                    device = %device.display(),
                    format = %String::from_utf8_lossy(format.fourcc()),
                    width = resolution.0,
                    height = resolution.1,
                    %error,
                    "camera QR scan config failed"
                );
            }
        }
    }
    Err("no supported camera format produced a QR code".to_string())
}

#[allow(clippy::type_complexity)]
fn device_configs(device: &Path) -> Result<Vec<(FrameFormat, (u32, u32))>, String> {
    let camera = rscam::Camera::new(
        device
            .to_str()
            .ok_or_else(|| "camera device path is not valid UTF-8".to_string())?,
    )
    .map_err(|error| format!("failed to open camera for probing: {error}"))?;
    let mut configs = Vec::new();

    for format_info in camera.formats() {
        let format_info =
            format_info.map_err(|error| format!("failed to read camera format: {error}"))?;
        let Some(format) = FrameFormat::from_fourcc(format_info.format) else {
            tracing::debug!(
                device = %device.display(),
                fourcc = %String::from_utf8_lossy(&format_info.format),
                description = %format_info.description,
                "skipping unsupported V4L2 camera format"
            );
            continue;
        };
        let resolutions = match camera.resolutions(format.fourcc()) {
            Ok(rscam::ResolutionInfo::Discretes(discretes)) => discretes,
            Ok(rscam::ResolutionInfo::Stepwise { min, max, step }) => {
                stepwise_resolution_candidates(min, max, step)
            }
            Err(error) => {
                tracing::debug!(
                    device = %device.display(),
                    fourcc = %String::from_utf8_lossy(format.fourcc()),
                    %error,
                    "failed to read camera resolutions"
                );
                RESOLUTION_CANDIDATES.to_vec()
            }
        };
        tracing::info!(
            device = %device.display(),
            fourcc = %String::from_utf8_lossy(format.fourcc()),
            count = resolutions.len(),
            "found supported V4L2 camera format"
        );
        configs.extend(
            preferred_resolutions(resolutions)
                .into_iter()
                .map(|resolution| (format, resolution)),
        );
    }

    if configs.is_empty() {
        Err("no supported V4L2 camera formats were reported".to_string())
    } else {
        Ok(configs)
    }
}

fn fallback_device_configs() -> Vec<(FrameFormat, (u32, u32))> {
    FORMAT_CANDIDATES
        .iter()
        .flat_map(|format| {
            RESOLUTION_CANDIDATES
                .iter()
                .map(move |resolution| (*format, *resolution))
        })
        .collect()
}

fn preferred_resolutions(mut resolutions: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    resolutions.sort_by_key(|resolution| {
        let area = resolution.0.saturating_mul(resolution.1);
        let preferred_area = 640u32 * 480u32;
        area.abs_diff(preferred_area)
    });
    resolutions.truncate(8);
    resolutions
}

fn stepwise_resolution_candidates(
    min: (u32, u32),
    max: (u32, u32),
    step: (u32, u32),
) -> Vec<(u32, u32)> {
    let step = (step.0.max(1), step.1.max(1));
    RESOLUTION_CANDIDATES
        .iter()
        .filter_map(|candidate| align_stepwise_resolution(*candidate, min, max, step))
        .collect()
}

fn align_stepwise_resolution(
    candidate: (u32, u32),
    min: (u32, u32),
    max: (u32, u32),
    step: (u32, u32),
) -> Option<(u32, u32)> {
    if candidate.0 < min.0 || candidate.1 < min.1 || candidate.0 > max.0 || candidate.1 > max.1 {
        return None;
    }
    Some((
        min.0 + ((candidate.0 - min.0) / step.0) * step.0,
        min.1 + ((candidate.1 - min.1) / step.1) * step.1,
    ))
}

fn scan_device_config(
    device: &Path,
    format: FrameFormat,
    resolution: (u32, u32),
    deadline: Instant,
    events: &CameraScanSender,
    cancelled: &Arc<AtomicBool>,
) -> Result<String, String> {
    let device = device
        .to_str()
        .ok_or_else(|| "camera device path is not valid UTF-8".to_string())?;
    let mut camera =
        rscam::Camera::new(device).map_err(|error| format!("failed to open camera: {error}"))?;
    camera
        .start(&rscam::Config {
            interval: (1, 15),
            resolution,
            format: format.fourcc(),
            ..Default::default()
        })
        .map_err(|error| format!("failed to start camera stream: {error}"))?;

    let mut preview = PreviewThrottle::new();
    while Instant::now() < deadline {
        if cancelled.load(Ordering::Relaxed) {
            return Err("cancelled".to_string());
        }
        match camera.capture() {
            Ok(frame) => {
                let decoded = format.decode(&frame, resolution)?;
                maybe_send_preview(events, &mut preview, &decoded);
                if let Some(text) = decoded.scan_png().ok().and_then(|png| parse_qr_code(&png))
                    && authenticator_uri_kind(&text).is_some()
                {
                    return Ok(text);
                }
            }
            Err(error) => return Err(format!("failed to capture camera frame: {error}")),
        }
        thread::sleep(FRAME_INTERVAL);
    }

    Err("timed out".to_string())
}

fn camera_device_candidates() -> Vec<PathBuf> {
    let mut devices = existing_camera_device_candidates();
    if devices.is_empty() {
        devices.extend((0..DEVICE_LIMIT).map(|idx| PathBuf::from(format!("/dev/video{idx}"))));
    }

    devices
}

fn existing_camera_device_candidates() -> Vec<PathBuf> {
    let mut devices = fs::read_dir("/dev")
        .ok()
        .into_iter()
        .flat_map(|entries| entries.filter_map(Result::ok))
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.strip_prefix("video")
                .filter(|suffix| suffix.chars().all(|ch| ch.is_ascii_digit()))
                .map(|_| entry.path())
        })
        .collect::<Vec<_>>();
    devices.sort();
    devices
}
