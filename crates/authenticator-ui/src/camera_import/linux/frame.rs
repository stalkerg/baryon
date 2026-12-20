// SPDX-License-Identifier: GPL-3.0-only

use super::{CameraPreview, CameraScanEvent, CameraScanSender};
use image::{ColorType, GrayImage, ImageEncoder, codecs::png::PngEncoder};
use pipewire as pw;
use std::time::{Duration, Instant};

const PREVIEW_INTERVAL: Duration = Duration::from_millis(700);
const PREVIEW_MAX_WIDTH: u32 = 320;

#[derive(Debug)]
pub(super) struct DecodedFrame {
    luma: Vec<u8>,
    width: u32,
    height: u32,
}
impl DecodedFrame {
    pub(super) fn scan_png(&self) -> Result<Vec<u8>, String> {
        luma_to_png(&self.luma, (self.width, self.height))
    }

    fn preview_png(&self) -> Result<Vec<u8>, String> {
        luma_to_preview_png(&self.luma, (self.width, self.height))
    }
}
#[derive(Debug)]
pub(super) struct PreviewThrottle {
    last_sent: Option<Instant>,
}

impl PreviewThrottle {
    pub(super) fn new() -> Self {
        Self { last_sent: None }
    }

    fn ready(&mut self) -> bool {
        let now = Instant::now();
        if self
            .last_sent
            .is_none_or(|last_sent| now.duration_since(last_sent) >= PREVIEW_INTERVAL)
        {
            self.last_sent = Some(now);
            true
        } else {
            false
        }
    }
}
pub(super) fn maybe_send_preview(
    events: &CameraScanSender,
    preview: &mut PreviewThrottle,
    decoded: &DecodedFrame,
) {
    if !preview.ready() {
        return;
    }
    match decoded.preview_png() {
        Ok(png) => {
            tracing::debug!(
                width = decoded.width,
                height = decoded.height,
                "sending camera preview frame"
            );
            let _ = events.send(CameraScanEvent::Preview(CameraPreview {
                png,
                width: decoded.width,
                height: decoded.height,
            }));
        }
        Err(error) => tracing::debug!(%error, "failed to encode camera preview"),
    }
}
pub(super) fn compressed_frame_to_luma(frame: &[u8]) -> Result<DecodedFrame, String> {
    let image = image::load_from_memory(frame)
        .map_err(|error| format!("failed to decode camera image: {error}"))?
        .to_luma8();
    let (width, height) = image.dimensions();
    Ok(DecodedFrame {
        luma: image.into_raw(),
        width,
        height,
    })
}

pub(super) fn yuyv_frame_to_luma(
    frame: &[u8],
    resolution: (u32, u32),
) -> Result<DecodedFrame, String> {
    let expected = (resolution.0 as usize)
        .saturating_mul(resolution.1 as usize)
        .saturating_mul(2);
    if frame.len() < expected {
        return Err(format!(
            "short YUYV frame: {} bytes, expected at least {expected}",
            frame.len()
        ));
    }

    let mut luma = Vec::with_capacity((resolution.0 * resolution.1) as usize);
    for chunk in frame[..expected].as_chunks::<4>().0 {
        luma.push(chunk[0]);
        luma.push(chunk[2]);
    }
    Ok(DecodedFrame {
        luma,
        width: resolution.0,
        height: resolution.1,
    })
}

pub(super) fn rgb3_frame_to_luma(
    frame: &[u8],
    resolution: (u32, u32),
) -> Result<DecodedFrame, String> {
    packed_rgb_to_luma(frame, resolution.0, resolution.1, 0, 3, 0, 1, 2)
}

pub(super) fn bgr3_frame_to_luma(
    frame: &[u8],
    resolution: (u32, u32),
) -> Result<DecodedFrame, String> {
    packed_rgb_to_luma(frame, resolution.0, resolution.1, 0, 3, 2, 1, 0)
}

pub(super) fn uyvy_frame_to_luma(
    frame: &[u8],
    resolution: (u32, u32),
) -> Result<DecodedFrame, String> {
    packed_yuy2_to_luma(frame, resolution.0, resolution.1, 0, true)
}

pub(super) fn gray8_frame_to_luma(
    frame: &[u8],
    resolution: (u32, u32),
) -> Result<DecodedFrame, String> {
    gray8_to_luma(frame, resolution.0, resolution.1, 0)
}

pub(super) fn pipewire_frame_to_luma(
    frame: &[u8],
    format: pw::spa::param::video::VideoFormat,
    width: u32,
    height: u32,
    stride: i32,
) -> Result<DecodedFrame, String> {
    use pw::spa::param::video::VideoFormat;

    if format == VideoFormat::RGB {
        packed_rgb_to_luma(frame, width, height, stride, 3, 0, 1, 2)
    } else if format == VideoFormat::BGR {
        packed_rgb_to_luma(frame, width, height, stride, 3, 2, 1, 0)
    } else if format == VideoFormat::RGBA || format == VideoFormat::RGBx {
        packed_rgb_to_luma(frame, width, height, stride, 4, 0, 1, 2)
    } else if format == VideoFormat::BGRA || format == VideoFormat::BGRx {
        packed_rgb_to_luma(frame, width, height, stride, 4, 2, 1, 0)
    } else if format == VideoFormat::xRGB || format == VideoFormat::ARGB {
        packed_rgb_to_luma(frame, width, height, stride, 4, 1, 2, 3)
    } else if format == VideoFormat::xBGR || format == VideoFormat::ABGR {
        packed_rgb_to_luma(frame, width, height, stride, 4, 3, 2, 1)
    } else if format == VideoFormat::YUY2 {
        packed_yuy2_to_luma(frame, width, height, stride, false)
    } else if format == VideoFormat::UYVY {
        packed_yuy2_to_luma(frame, width, height, stride, true)
    } else if format == VideoFormat::GRAY8
        || format == VideoFormat::I420
        || format == VideoFormat::NV12
        || format == VideoFormat::NV21
    {
        gray8_to_luma(frame, width, height, stride)
    } else {
        Err(format!("unsupported PipeWire camera format: {format:?}"))
    }
}

#[allow(clippy::too_many_arguments)]
fn packed_rgb_to_luma(
    frame: &[u8],
    width: u32,
    height: u32,
    stride: i32,
    bytes_per_pixel: usize,
    red_offset: usize,
    green_offset: usize,
    blue_offset: usize,
) -> Result<DecodedFrame, String> {
    let width_usize = width as usize;
    let height_usize = height as usize;
    let row_bytes = width_usize.saturating_mul(bytes_per_pixel);
    let stride = normalize_stride(stride, row_bytes);
    let mut luma = Vec::with_capacity(width_usize.saturating_mul(height_usize));

    for y in 0..height_usize {
        let row_start = y.saturating_mul(stride);
        let row_end = row_start.saturating_add(row_bytes);
        if row_end > frame.len() {
            return Err(format!(
                "short RGB frame: {} bytes, expected row end {row_end}",
                frame.len()
            ));
        }
        let row = &frame[row_start..row_end];
        for pixel in row.chunks_exact(bytes_per_pixel) {
            luma.push(rgb_to_luma(
                pixel[red_offset],
                pixel[green_offset],
                pixel[blue_offset],
            ));
        }
    }

    Ok(DecodedFrame {
        luma,
        width,
        height,
    })
}

fn packed_yuy2_to_luma(
    frame: &[u8],
    width: u32,
    height: u32,
    stride: i32,
    uyvy: bool,
) -> Result<DecodedFrame, String> {
    let width_usize = width as usize;
    let height_usize = height as usize;
    let row_bytes = width_usize.saturating_mul(2);
    let stride = normalize_stride(stride, row_bytes);
    let mut luma = Vec::with_capacity(width_usize.saturating_mul(height_usize));

    for y in 0..height_usize {
        let row_start = y.saturating_mul(stride);
        let row_end = row_start.saturating_add(row_bytes);
        if row_end > frame.len() {
            return Err(format!(
                "short YUY2 frame: {} bytes, expected row end {row_end}",
                frame.len()
            ));
        }
        let row = &frame[row_start..row_end];
        for chunk in row.as_chunks::<4>().0 {
            if uyvy {
                luma.push(chunk[1]);
                luma.push(chunk[3]);
            } else {
                luma.push(chunk[0]);
                luma.push(chunk[2]);
            }
        }
        if width_usize % 2 == 1 {
            let last = row[row.len() - 2..].first().copied().unwrap_or_default();
            luma.push(last);
        }
    }

    Ok(DecodedFrame {
        luma,
        width,
        height,
    })
}

fn gray8_to_luma(
    frame: &[u8],
    width: u32,
    height: u32,
    stride: i32,
) -> Result<DecodedFrame, String> {
    let width_usize = width as usize;
    let height_usize = height as usize;
    let row_bytes = width_usize;
    let stride = normalize_stride(stride, row_bytes);
    let mut luma = Vec::with_capacity(width_usize.saturating_mul(height_usize));

    for y in 0..height_usize {
        let row_start = y.saturating_mul(stride);
        let row_end = row_start.saturating_add(row_bytes);
        if row_end > frame.len() {
            return Err(format!(
                "short grayscale frame: {} bytes, expected row end {row_end}",
                frame.len()
            ));
        }
        luma.extend_from_slice(&frame[row_start..row_end]);
    }

    Ok(DecodedFrame {
        luma,
        width,
        height,
    })
}

fn normalize_stride(stride: i32, fallback: usize) -> usize {
    if stride > 0 {
        stride as usize
    } else {
        fallback
    }
}

fn rgb_to_luma(red: u8, green: u8, blue: u8) -> u8 {
    let red = red as u64;
    let green = green as u64;
    let blue = blue as u64;
    ((306 * red + 601 * green + 117 * blue + 0x200) >> 10) as u8
}

fn luma_to_png(luma: &[u8], resolution: (u32, u32)) -> Result<Vec<u8>, String> {
    let expected = (resolution.0 as usize).saturating_mul(resolution.1 as usize);
    if luma.len() != expected {
        return Err(format!(
            "invalid grayscale frame: {} bytes, expected {expected}",
            luma.len()
        ));
    }
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(luma, resolution.0, resolution.1, ColorType::L8.into())
        .map_err(|error| format!("failed to encode camera frame: {error}"))?;
    Ok(png)
}

fn luma_to_preview_png(luma: &[u8], resolution: (u32, u32)) -> Result<Vec<u8>, String> {
    let expected = (resolution.0 as usize).saturating_mul(resolution.1 as usize);
    if luma.len() != expected {
        return Err(format!(
            "invalid grayscale preview: {} bytes, expected {expected}",
            luma.len()
        ));
    }

    let image = GrayImage::from_raw(resolution.0, resolution.1, luma.to_vec())
        .ok_or_else(|| "failed to build grayscale preview".to_string())?;
    let preview = if resolution.0 > PREVIEW_MAX_WIDTH {
        let height =
            ((resolution.1 as u64) * (PREVIEW_MAX_WIDTH as u64) / (resolution.0 as u64)) as u32;
        image::imageops::resize(
            &image,
            PREVIEW_MAX_WIDTH,
            height.max(1),
            image::imageops::FilterType::Triangle,
        )
    } else {
        image
    };
    let (width, height) = preview.dimensions();
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(preview.as_raw(), width, height, ColorType::L8.into())
        .map_err(|error| format!("failed to encode camera preview: {error}"))?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::{
        bgr3_frame_to_luma, packed_rgb_to_luma, rgb3_frame_to_luma, uyvy_frame_to_luma,
        yuyv_frame_to_luma,
    };

    #[test]
    fn yuyv_frame_conversion_uses_luma_bytes() {
        let decoded = yuyv_frame_to_luma(&[10, 99, 20, 88], (2, 1)).expect("valid frame");
        assert_eq!(decoded.luma, &[10, 20]);
    }

    #[test]
    fn rgb3_frame_conversion_computes_luma() {
        let decoded = rgb3_frame_to_luma(&[255, 0, 0, 0, 255, 0], (2, 1)).expect("valid frame");
        assert_eq!(decoded.luma.len(), 2);
        assert!(decoded.luma[0] < decoded.luma[1]);
    }

    #[test]
    fn packed_rgb_conversion_honors_stride() {
        let decoded = packed_rgb_to_luma(
            &[
                255, 0, 0, 0, 0, 0, // first row with padding pixel
                0, 255, 0, 0, 0, 0, // second row with padding pixel
            ],
            1,
            2,
            6,
            3,
            0,
            1,
            2,
        )
        .expect("valid frame");
        assert_eq!(decoded.luma.len(), 2);
        assert!(decoded.luma[0] < decoded.luma[1]);
    }

    #[test]
    fn uyvy_frame_conversion_uses_luma_bytes() {
        let decoded = uyvy_frame_to_luma(&[99, 10, 88, 20], (2, 1)).expect("valid frame");
        assert_eq!(decoded.luma, &[10, 20]);
    }

    #[test]
    fn bgr3_frame_conversion_computes_luma() {
        let decoded = bgr3_frame_to_luma(&[0, 0, 255, 0, 255, 0], (2, 1)).expect("valid frame");
        assert_eq!(decoded.luma.len(), 2);
        assert!(decoded.luma[0] < decoded.luma[1]);
    }
}
