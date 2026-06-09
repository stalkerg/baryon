// SPDX-License-Identifier: GPL-3.0-only

use proton_authenticator::qr::parse_qr_code;

pub(crate) fn scan_authenticator_qr_image(bytes: &[u8]) -> Result<String, String> {
    parse_qr_code(bytes)
        .filter(|text| is_authenticator_qr_text(text))
        .ok_or_else(|| "No authenticator QR code was found in the image.".to_string())
}

fn is_authenticator_qr_text(text: &str) -> bool {
    text.starts_with("otpauth-migration://")
        || text.starts_with("otpauth://")
        || text.starts_with("steam://")
}

#[cfg(target_os = "linux")]
mod linux {
    use ashpd::desktop::camera::Camera;
    use image::{ColorType, GrayImage, ImageEncoder, codecs::png::PngEncoder};
    use pipewire as pw;
    use proton_authenticator::qr::parse_qr_code;
    use std::cell::{Cell, RefCell};
    use std::fs;
    use std::os::fd::OwnedFd;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::slice;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    };
    use std::thread;
    use std::time::{Duration, Instant};

    const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(120);
    const FRAME_INTERVAL: Duration = Duration::from_millis(90);
    const PREVIEW_INTERVAL: Duration = Duration::from_millis(700);
    const PREVIEW_MAX_WIDTH: u32 = 320;
    const DEVICE_LIMIT: u8 = 10;
    const RESOLUTION_CANDIDATES: &[(u32, u32)] = &[
        (1280, 720),
        (1024, 768),
        (800, 600),
        (640, 480),
        (1920, 1080),
    ];

    pub(crate) type CameraScanSender = tokio::sync::mpsc::UnboundedSender<CameraScanEvent>;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) struct CameraPreview {
        pub png: Vec<u8>,
        pub width: u32,
        pub height: u32,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) enum CameraScanEvent {
        Status(String),
        Preview(CameraPreview),
    }

    #[derive(Debug)]
    struct DecodedFrame {
        luma: Vec<u8>,
        width: u32,
        height: u32,
    }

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

    impl DecodedFrame {
        fn scan_png(&self) -> Result<Vec<u8>, String> {
            luma_to_png(&self.luma, (self.width, self.height))
        }

        fn preview_png(&self) -> Result<Vec<u8>, String> {
            luma_to_preview_png(&self.luma, (self.width, self.height))
        }
    }

    #[derive(Debug)]
    struct PreviewThrottle {
        last_sent: Option<Instant>,
    }

    impl PreviewThrottle {
        fn new() -> Self {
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

    pub(crate) async fn scan_google_authenticator_qr_from_camera(
        timeout: Duration,
        events: CameraScanSender,
        cancelled: Arc<AtomicBool>,
    ) -> Result<String, String> {
        match CameraBackendPreference::from_env() {
            CameraBackendPreference::Portal => {
                tracing::info!("forcing camera portal backend from BARYON_CAMERA_BACKEND");
                return scan_with_camera_portal(timeout, events, cancelled).await;
            }
            CameraBackendPreference::V4l2 => {
                tracing::info!("forcing direct V4L2 backend from BARYON_CAMERA_BACKEND");
                send_status(&events, "Opening camera device…");
                return tokio::task::spawn_blocking(move || {
                    scan_v4l2_devices(timeout, events, cancelled)
                })
                .await
                .map_err(|error| format!("Camera scan task failed: {error}"))?;
            }
            CameraBackendPreference::Auto => {}
        }

        match scan_with_camera_portal(timeout, events.clone(), cancelled.clone()).await {
            Ok(text) => return Ok(text),
            Err(error) if cancelled.load(Ordering::Relaxed) => return Err(error),
            Err(portal_error) => {
                tracing::warn!(error = %portal_error, "camera portal scan failed; falling back to V4L2");
                send_status(
                    &events,
                    "Camera portal did not return frames. Trying direct camera access…",
                );

                return tokio::task::spawn_blocking(move || {
                    scan_v4l2_devices(timeout, events, cancelled)
                })
                .await
                .map_err(|error| format!("Camera scan task failed: {error}"))?
                .map_err(|direct_error| {
                    format!(
                        "Camera scan failed. Camera portal: {portal_error}. Direct camera: {direct_error}"
                    )
                });
            }
        }
    }

    async fn scan_with_camera_portal(
        timeout: Duration,
        events: CameraScanSender,
        cancelled: Arc<AtomicBool>,
    ) -> Result<String, String> {
        if cancelled.load(Ordering::Relaxed) {
            return Err("Camera scan was cancelled.".to_string());
        }

        send_status(&events, "Requesting camera access…");
        tracing::info!("requesting camera access through xdg-desktop-portal");
        let camera = Camera::new()
            .await
            .map_err(|error| format!("failed to open camera portal: {error}"))?;
        let present = camera
            .is_present()
            .await
            .map_err(|error| format!("failed to query camera portal: {error}"))?;
        if !present {
            return Err("No camera is available through the desktop portal.".to_string());
        }

        camera
            .request_access()
            .await
            .map_err(|error| format!("camera access was not granted: {error}"))?;
        if cancelled.load(Ordering::Relaxed) {
            return Err("Camera scan was cancelled.".to_string());
        }

        send_status(&events, "Camera connected. Looking for QR code…");
        tracing::info!("camera portal returned a PipeWire remote");

        let fd = open_camera_pipewire_remote(&camera).await?;
        run_native_pipewire_reader(fd, timeout, events, cancelled).await
    }

    async fn open_camera_pipewire_remote(camera: &Camera<'_>) -> Result<OwnedFd, String> {
        camera
            .open_pipe_wire_remote()
            .await
            .map_err(|error| format!("failed to open camera PipeWire remote: {error}"))
    }

    async fn run_native_pipewire_reader(
        fd: OwnedFd,
        timeout: Duration,
        events: CameraScanSender,
        cancelled: Arc<AtomicBool>,
    ) -> Result<String, String> {
        tokio::task::spawn_blocking(move || scan_pipewire_stream(fd, timeout, events, cancelled))
            .await
            .map_err(|error| format!("Camera scan task failed: {error}"))?
    }

    fn scan_pipewire_stream(
        fd: OwnedFd,
        timeout: Duration,
        events: CameraScanSender,
        cancelled: Arc<AtomicBool>,
    ) -> Result<String, String> {
        pw::init();

        let mainloop = pw::main_loop::MainLoopRc::new(None)
            .map_err(|error| format!("failed to create PipeWire mainloop: {error}"))?;
        let context = pw::context::ContextRc::new(&mainloop, None)
            .map_err(|error| format!("failed to create PipeWire context: {error}"))?;
        let core = context
            .connect_fd_rc(fd, None)
            .map_err(|error| format!("failed to connect to PipeWire remote: {error}"))?;
        let node = find_camera_node(&mainloop, &core)?;
        tracing::info!(
            node_id = node.id,
            target_object = %node.target_object(),
            node_name = ?node.name,
            description = ?node.description,
            "found camera PipeWire node"
        );
        send_status(&events, "Camera stream found. Waiting for frames…");
        let timed_out = Arc::new(AtomicBool::new(false));
        let (found_sender, found_receiver) = mpsc::channel::<String>();
        let (stream_error_sender, stream_error_receiver) = mpsc::channel::<String>();
        let user_data = PipeWireUserData {
            format: Default::default(),
            events,
            preview: PreviewThrottle::new(),
            found_sender,
            stream_error_sender,
            cancelled: cancelled.clone(),
            found: false,
            reported_format: false,
            reported_buffer_params: false,
            reported_buffer_layout: false,
            reported_unmapped_data: false,
        };

        let loop_for_timer = mainloop.clone();
        let timed_out_for_timer = timed_out.clone();
        let _timer = mainloop.loop_().add_timer(move |_| {
            timed_out_for_timer.store(true, Ordering::Relaxed);
            loop_for_timer.quit();
        });
        _timer
            .update_timer(Some(timeout), None)
            .into_result()
            .map_err(|error| format!("failed to arm PipeWire timer: {error:?}"))?;

        let loop_for_cancel_timer = mainloop.clone();
        let cancelled_for_timer = cancelled.clone();
        let _cancel_timer = mainloop.loop_().add_timer(move |_| {
            if cancelled_for_timer.load(Ordering::Relaxed) {
                loop_for_cancel_timer.quit();
            }
        });
        _cancel_timer
            .update_timer(Some(CANCEL_POLL_INTERVAL), Some(CANCEL_POLL_INTERVAL))
            .into_result()
            .map_err(|error| format!("failed to arm PipeWire cancel timer: {error:?}"))?;

        let stream_props = pw::properties::properties! {
                *pw::keys::MEDIA_TYPE => "Video",
                *pw::keys::MEDIA_CATEGORY => "Capture",
                *pw::keys::MEDIA_ROLE => "Camera",
        };
        let target_object = node.target_object();

        let stream = pw::stream::StreamBox::new(&core, "baryon-camera-qr-scan", stream_props)
            .map_err(|error| format!("failed to create PipeWire stream: {error}"))?;

        let loop_for_process = mainloop.clone();
        let loop_for_state = mainloop.clone();
        let _listener = stream
            .add_local_listener_with_user_data(user_data)
            .add_buffer(|_, _, buffer| {
                tracing::debug!(buffer = ?buffer, "PipeWire camera stream buffer added");
            })
            .remove_buffer(|_, _, buffer| {
                tracing::debug!(buffer = ?buffer, "PipeWire camera stream buffer removed");
            })
            .state_changed(move |_, user_data, old, new| {
                tracing::info!(?old, ?new, "PipeWire camera stream state changed");
                if let pw::stream::StreamState::Error(message) = new {
                    let _ = user_data.stream_error_sender.send(message);
                    loop_for_state.quit();
                }
            })
            .param_changed(|stream, user_data, id, param| {
                let Some(param) = param else {
                    return;
                };
                if id != pw::spa::param::ParamType::Format.as_raw() {
                    return;
                }
                let Ok((media_type, media_subtype)) =
                    pw::spa::param::format_utils::parse_format(param)
                else {
                    return;
                };
                if media_type != pw::spa::param::format::MediaType::Video
                    || media_subtype != pw::spa::param::format::MediaSubtype::Raw
                {
                    return;
                }

                if let Err(error) = user_data.format.parse(param) {
                    tracing::debug!(?error, "failed to parse PipeWire camera video format");
                } else {
                    let size = user_data.format.size();
                    tracing::info!(
                        format = ?user_data.format.format(),
                        width = size.width,
                        height = size.height,
                        "PipeWire camera video format selected"
                    );
                    if !user_data.reported_format {
                        user_data.reported_format = true;
                        send_status(
                            &user_data.events,
                            &format!("Receiving camera frames: {}×{}", size.width, size.height),
                        );
                    }

                    if !user_data.reported_buffer_params {
                        user_data.reported_buffer_params = true;
                        match build_pipewire_buffers_param(
                            user_data.format.format(),
                            size.width,
                            size.height,
                        ) {
                            Ok(buffers_values) => {
                                if let Some(buffers_param) =
                                    pw::spa::pod::Pod::from_bytes(&buffers_values)
                                {
                                    let mut params = [buffers_param];
                                    tracing::debug!(
                                        format = ?user_data.format.format(),
                                        width = size.width,
                                        height = size.height,
                                        pod = %pod_summary(Some(buffers_param)),
                                        "announcing PipeWire camera buffer requirements"
                                    );
                                    if let Err(error) = stream.update_params(&mut params) {
                                        tracing::debug!(
                                            ?error,
                                            "failed to update PipeWire camera buffer parameters"
                                        );
                                    }
                                } else {
                                    tracing::debug!(
                                        "failed to build PipeWire camera buffer parameter pod"
                                    );
                                }
                            }
                            Err(error) => {
                                tracing::debug!(
                                    %error,
                                    "failed to build PipeWire camera buffer parameters"
                                );
                            }
                        }
                    }
                }
            })
            .process(move |stream, user_data| {
                if user_data.cancelled.load(Ordering::Relaxed) || user_data.found {
                    loop_for_process.quit();
                    return;
                }

                let Some(mut buffer) = stream.dequeue_buffer() else {
                    return;
                };
                let datas = buffer.datas_mut();
                if datas.is_empty() {
                    return;
                }

                let data = &mut datas[0];
                let offset = data.chunk().offset() as usize;
                let size = data.chunk().size() as usize;
                let stride = data.chunk().stride();
                let video_size = user_data.format.size();
                if video_size.width == 0 || video_size.height == 0 {
                    return;
                }

                if !user_data.reported_buffer_layout {
                    user_data.reported_buffer_layout = true;
                    tracing::debug!(
                        data_type = ?data.type_(),
                        data_flags = ?data.flags(),
                        fd = data.fd(),
                        mapoffset = data.as_raw().mapoffset,
                        maxsize = data.as_raw().maxsize,
                        chunk_offset = offset,
                        chunk_size = size,
                        stride,
                        data_present = !data.as_raw().data.is_null(),
                        "PipeWire camera buffer layout"
                    );
                }

                let decoded = with_pipewire_data_slice(data, |bytes| {
                    if offset >= bytes.len() {
                        return Err(format!(
                            "camera frame offset {offset} is outside buffer length {}",
                            bytes.len()
                        ));
                    }
                    let end = offset.saturating_add(size).min(bytes.len());
                    let frame = &bytes[offset..end];
                    pipewire_frame_to_luma(
                        frame,
                        user_data.format.format(),
                        video_size.width,
                        video_size.height,
                        stride,
                    )
                });

                match decoded {
                    Ok(Ok(decoded)) => {
                        user_data.reported_unmapped_data = false;
                        maybe_send_preview(&user_data.events, &mut user_data.preview, &decoded);
                        match decoded.scan_png().ok().and_then(|png| parse_qr_code(&png)) {
                            Some(text) if is_authenticator_qr_text(&text) => {
                                tracing::info!(
                                    "Google Authenticator QR code found in camera frame"
                                );
                                user_data.found = true;
                                user_data.cancelled.store(true, Ordering::Relaxed);
                                let _ = user_data.found_sender.send(text);
                                loop_for_process.quit();
                            }
                            _ => {}
                        }
                    }
                    Ok(Err(error)) => {
                        tracing::debug!(%error, "failed to decode PipeWire camera frame");
                    }
                    Err(error) if !user_data.reported_unmapped_data => {
                        user_data.reported_unmapped_data = true;
                        tracing::debug!(%error, "failed to access PipeWire camera frame data");
                    }
                    Err(_) => {}
                }
            })
            .register()
            .map_err(|error| format!("failed to register PipeWire listener: {error}"))?;

        let obj = pw::spa::pod::object!(
            pw::spa::utils::SpaTypes::ObjectParamFormat,
            pw::spa::param::ParamType::EnumFormat,
            pw::spa::pod::property!(
                pw::spa::param::format::FormatProperties::MediaType,
                Id,
                pw::spa::param::format::MediaType::Video
            ),
            pw::spa::pod::property!(
                pw::spa::param::format::FormatProperties::MediaSubtype,
                Id,
                pw::spa::param::format::MediaSubtype::Raw
            ),
            pw::spa::pod::property!(
                pw::spa::param::format::FormatProperties::VideoFormat,
                Choice,
                Enum,
                Id,
                pw::spa::param::video::VideoFormat::RGB,
                pw::spa::param::video::VideoFormat::RGB,
                pw::spa::param::video::VideoFormat::BGR,
                pw::spa::param::video::VideoFormat::RGBA,
                pw::spa::param::video::VideoFormat::BGRA,
                pw::spa::param::video::VideoFormat::RGBx,
                pw::spa::param::video::VideoFormat::BGRx,
                pw::spa::param::video::VideoFormat::xRGB,
                pw::spa::param::video::VideoFormat::xBGR,
                pw::spa::param::video::VideoFormat::YUY2,
                pw::spa::param::video::VideoFormat::UYVY,
                pw::spa::param::video::VideoFormat::GRAY8,
                pw::spa::param::video::VideoFormat::I420,
                pw::spa::param::video::VideoFormat::NV12,
                pw::spa::param::video::VideoFormat::NV21,
            ),
            pw::spa::pod::property!(
                pw::spa::param::format::FormatProperties::VideoSize,
                Choice,
                Range,
                Rectangle,
                pw::spa::utils::Rectangle {
                    width: 640,
                    height: 480
                },
                pw::spa::utils::Rectangle {
                    width: 1,
                    height: 1
                },
                pw::spa::utils::Rectangle {
                    width: 4096,
                    height: 4096
                }
            ),
            pw::spa::pod::property!(
                pw::spa::param::format::FormatProperties::VideoFramerate,
                Choice,
                Range,
                Fraction,
                pw::spa::utils::Fraction { num: 15, denom: 1 },
                pw::spa::utils::Fraction { num: 0, denom: 1 },
                pw::spa::utils::Fraction { num: 30, denom: 1 }
            ),
        );
        let values: Vec<u8> = pw::spa::pod::serialize::PodSerializer::serialize(
            std::io::Cursor::new(Vec::new()),
            &pw::spa::pod::Value::Object(obj),
        )
        .map_err(|error| format!("failed to serialize PipeWire format: {error:?}"))?
        .0
        .into_inner();
        let mut params = [pw::spa::pod::Pod::from_bytes(&values)
            .ok_or_else(|| "failed to build PipeWire format pod".to_string())?];

        let stream_flags = pw::stream::StreamFlags::AUTOCONNECT
            | pw::stream::StreamFlags::MAP_BUFFERS
            | pw::stream::StreamFlags::DONT_RECONNECT;

        tracing::info!(
            target_node_id = node.id,
            target_object = %target_object,
            flags = ?stream_flags,
            "connecting PipeWire camera stream"
        );
        stream
            .connect(
                pw::spa::utils::Direction::Input,
                Some(node.id),
                stream_flags,
                &mut params,
            )
            .map_err(|error| format!("failed to connect PipeWire camera stream: {error}"))?;

        mainloop.run();

        if let Ok(text) = found_receiver.try_recv() {
            Ok(text)
        } else if let Ok(error) = stream_error_receiver.try_recv() {
            Err(format!("Camera portal stream failed: {error}"))
        } else if timed_out.load(Ordering::Relaxed) {
            tracing::warn!("camera scan timed out before a QR code was found");
            Err("Camera scan timed out before a QR code was found.".to_string())
        } else if cancelled.load(Ordering::Relaxed) {
            tracing::info!("camera scan was cancelled");
            Err("Camera scan was cancelled.".to_string())
        } else {
            Err("Camera stream ended before a QR code was found.".to_string())
        }
    }

    fn with_pipewire_data_slice<R>(
        data: &mut pw::spa::buffer::Data,
        read: impl FnOnce(&[u8]) -> R,
    ) -> Result<R, String> {
        let data_type = data.type_();
        let fd = data.fd();
        let maxsize = data.as_raw().maxsize as usize;
        let mapoffset = data.as_raw().mapoffset as libc::off_t;

        if let Some(bytes) = data.data() {
            return Ok(read(bytes));
        }

        if fd < 0 || maxsize == 0 {
            return Err(format!(
                "PipeWire buffer has no mapped data; type={data_type:?}, fd={fd}, maxsize={maxsize}"
            ));
        }

        if data_type != pw::spa::buffer::DataType::MemFd
            && data_type != pw::spa::buffer::DataType::DmaBuf
        {
            return Err(format!(
                "PipeWire buffer has unsupported unmapped data type {data_type:?}"
            ));
        }

        // MAP_BUFFERS should normally expose a borrowed slice above. Keep this
        // fd-backed path for compositors/portal implementations that negotiate
        // mappable buffers but do not attach the mapped pointer to the Data.
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                maxsize,
                libc::PROT_READ,
                libc::MAP_SHARED,
                fd,
                mapoffset,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(format!(
                "failed to mmap PipeWire camera buffer: {}",
                std::io::Error::last_os_error()
            ));
        }

        let result = unsafe { read(slice::from_raw_parts(ptr.cast::<u8>(), maxsize)) };
        let unmap_result = unsafe { libc::munmap(ptr, maxsize) };
        if unmap_result != 0 {
            tracing::debug!(
                error = %std::io::Error::last_os_error(),
                "failed to unmap PipeWire camera buffer"
            );
        }
        Ok(result)
    }

    fn build_pipewire_buffers_param(
        format: pw::spa::param::video::VideoFormat,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        // Keep these local constants explicit: pipewire-rs exposes ParamType but
        // not the individual SPA_PARAM_BUFFERS_* property IDs.
        const SPA_PARAM_BUFFERS_BUFFERS: u32 = 1;
        const SPA_PARAM_BUFFERS_BLOCKS: u32 = 2;
        const SPA_PARAM_BUFFERS_SIZE: u32 = 3;
        const SPA_PARAM_BUFFERS_STRIDE: u32 = 4;
        const SPA_PARAM_BUFFERS_ALIGN: u32 = 5;
        const SPA_PARAM_BUFFERS_DATA_TYPE: u32 = 6;

        let (stride, size) = pipewire_buffer_layout(format, width, height)?;
        let memfd_mask = 1_i32
            .checked_shl(pw::spa::buffer::DataType::MemFd.as_raw())
            .ok_or_else(|| "invalid PipeWire MemFd data type bit".to_string())?;

        let obj = pw::spa::pod::object!(
            pw::spa::utils::SpaTypes::ObjectParamBuffers,
            pw::spa::param::ParamType::Buffers,
            pw::spa::pod::Property::new(
                SPA_PARAM_BUFFERS_BUFFERS,
                pw::spa::pod::Value::Choice(pw::spa::pod::ChoiceValue::Int(
                    pw::spa::utils::Choice(
                        pw::spa::utils::ChoiceFlags::empty(),
                        pw::spa::utils::ChoiceEnum::Range {
                            default: 4,
                            min: 2,
                            max: 8,
                        },
                    ),
                )),
            ),
            pw::spa::pod::Property::new(SPA_PARAM_BUFFERS_BLOCKS, pw::spa::pod::Value::Int(1)),
            pw::spa::pod::Property::new(SPA_PARAM_BUFFERS_SIZE, pw::spa::pod::Value::Int(size)),
            pw::spa::pod::Property::new(SPA_PARAM_BUFFERS_STRIDE, pw::spa::pod::Value::Int(stride)),
            pw::spa::pod::Property::new(SPA_PARAM_BUFFERS_ALIGN, pw::spa::pod::Value::Int(16)),
            pw::spa::pod::Property::new(
                SPA_PARAM_BUFFERS_DATA_TYPE,
                pw::spa::pod::Value::Choice(pw::spa::pod::ChoiceValue::Int(
                    pw::spa::utils::Choice(
                        pw::spa::utils::ChoiceFlags::empty(),
                        pw::spa::utils::ChoiceEnum::Flags {
                            default: memfd_mask,
                            flags: vec![memfd_mask],
                        },
                    ),
                )),
            ),
        );

        pw::spa::pod::serialize::PodSerializer::serialize(
            std::io::Cursor::new(Vec::new()),
            &pw::spa::pod::Value::Object(obj),
        )
        .map_err(|error| format!("failed to serialize PipeWire buffers parameter: {error:?}"))
        .map(|serialized| serialized.0.into_inner())
    }

    fn pipewire_buffer_layout(
        format: pw::spa::param::video::VideoFormat,
        width: u32,
        height: u32,
    ) -> Result<(i32, i32), String> {
        use pw::spa::param::video::VideoFormat;

        let bytes_per_row = if format == VideoFormat::RGB || format == VideoFormat::BGR {
            width.checked_mul(3)
        } else if format == VideoFormat::RGBA
            || format == VideoFormat::BGRA
            || format == VideoFormat::RGBx
            || format == VideoFormat::BGRx
            || format == VideoFormat::xRGB
            || format == VideoFormat::xBGR
            || format == VideoFormat::ARGB
            || format == VideoFormat::ABGR
        {
            width.checked_mul(4)
        } else if format == VideoFormat::YUY2 || format == VideoFormat::UYVY {
            width.checked_mul(2)
        } else if format == VideoFormat::GRAY8
            || format == VideoFormat::I420
            || format == VideoFormat::NV12
            || format == VideoFormat::NV21
        {
            Some(width)
        } else {
            return Err(format!(
                "unsupported PipeWire camera buffer format: {format:?}"
            ));
        }
        .ok_or_else(|| "PipeWire camera stride overflow".to_string())?;

        let size = if format == VideoFormat::I420
            || format == VideoFormat::NV12
            || format == VideoFormat::NV21
        {
            width
                .checked_mul(height)
                .and_then(|pixels| pixels.checked_mul(3))
                .map(|value| value / 2)
        } else {
            bytes_per_row.checked_mul(height)
        }
        .ok_or_else(|| "PipeWire camera buffer size overflow".to_string())?;

        let stride = i32::try_from(bytes_per_row)
            .map_err(|_| "PipeWire camera stride is too large".to_string())?;
        let size = i32::try_from(size)
            .map_err(|_| "PipeWire camera buffer size is too large".to_string())?;
        Ok((stride, size))
    }

    fn pod_summary(pod: Option<&pw::spa::pod::Pod>) -> String {
        let Some(pod) = pod else {
            return "<none>".to_string();
        };
        let bytes = pod.as_bytes();
        format!("{} bytes [{}]", bytes.len(), hex_preview(bytes, 32))
    }

    fn hex_preview(bytes: &[u8], limit: usize) -> String {
        let mut out = bytes
            .iter()
            .take(limit)
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(" ");
        if bytes.len() > limit {
            out.push_str(" …");
        }
        out
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    struct PipeWireCameraNode {
        id: u32,
        serial: Option<String>,
        name: Option<String>,
        description: Option<String>,
        media_role: Option<String>,
        media_class: Option<String>,
    }

    impl PipeWireCameraNode {
        fn target_object(&self) -> String {
            self.serial.clone().unwrap_or_else(|| self.id.to_string())
        }
    }

    fn find_camera_node(
        mainloop: &pw::main_loop::MainLoopRc,
        core: &pw::core::CoreRc,
    ) -> Result<PipeWireCameraNode, String> {
        let registry = core
            .get_registry()
            .map_err(|error| format!("failed to get PipeWire registry: {error}"))?;
        let pending = core
            .sync(0)
            .map_err(|error| format!("failed to sync PipeWire registry: {error}"))?;
        let node = Rc::new(RefCell::new(None::<PipeWireCameraNode>));
        let done = Rc::new(Cell::new(false));

        let loop_clone = mainloop.clone();
        let done_clone = done.clone();
        let _listener_core = core
            .add_listener_local()
            .done(move |id, seq| {
                if id == pw::core::PW_ID_CORE && seq == pending {
                    done_clone.set(true);
                    loop_clone.quit();
                }
            })
            .register();

        let node_clone = node.clone();
        let _listener_registry = registry
            .add_listener_local()
            .global(move |global| {
                let Some(props) = global.props else {
                    return;
                };
                let props = props.as_ref();
                let role = property_value(props, "media.role");
                let media_class = property_value(props, "media.class");
                if role.as_deref() == Some("Camera")
                    || media_class.as_deref() == Some("Video/Source")
                {
                    let candidate = PipeWireCameraNode {
                        id: global.id,
                        serial: property_value(props, "object.serial"),
                        name: property_value(props, "node.name")
                            .or_else(|| property_value(props, "object.path")),
                        description: property_value(props, "node.description")
                            .or_else(|| property_value(props, "device.description")),
                        media_role: role,
                        media_class,
                    };
                    tracing::debug!(
                        node_id = candidate.id,
                        serial = ?candidate.serial,
                        name = ?candidate.name,
                        description = ?candidate.description,
                        media_role = ?candidate.media_role,
                        media_class = ?candidate.media_class,
                        "PipeWire camera candidate node"
                    );
                    if node_clone.borrow().is_none() {
                        *node_clone.borrow_mut() = Some(candidate);
                    }
                }
            })
            .register();

        while !done.get() {
            mainloop.run();
        }

        node.borrow()
            .clone()
            .ok_or_else(|| "Camera portal did not expose a camera stream.".to_string())
    }

    fn property_value(props: &pw::spa::utils::dict::DictRef, key: &str) -> Option<String> {
        props.get(key).map(ToOwned::to_owned)
    }

    struct PipeWireUserData {
        format: pw::spa::param::video::VideoInfoRaw,
        events: CameraScanSender,
        preview: PreviewThrottle,
        found_sender: mpsc::Sender<String>,
        stream_error_sender: mpsc::Sender<String>,
        cancelled: Arc<AtomicBool>,
        found: bool,
        reported_format: bool,
        reported_buffer_params: bool,
        reported_buffer_layout: bool,
        reported_unmapped_data: bool,
    }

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

    fn scan_v4l2_devices(
        timeout: Duration,
        events: CameraScanSender,
        cancelled: Arc<AtomicBool>,
    ) -> Result<String, String> {
        scan_v4l2_devices_with_candidates(timeout, events, cancelled, camera_device_candidates())
    }

    fn scan_v4l2_devices_with_candidates(
        timeout: Duration,
        events: CameraScanSender,
        cancelled: Arc<AtomicBool>,
        devices: Vec<PathBuf>,
    ) -> Result<String, String> {
        let deadline = Instant::now() + timeout;
        if devices.is_empty() {
            return Err(
                "No camera device was found. In Flatpak, make sure the camera portal is available."
                    .to_string(),
            );
        }

        let mut attempts = Vec::new();
        for device in devices {
            if cancelled.load(Ordering::Relaxed) {
                return Err("Camera scan was cancelled.".to_string());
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
            Err("Camera scan was cancelled.".to_string())
        } else if attempts.is_empty() {
            Err("Camera scan timed out before a QR code was found.".to_string())
        } else {
            Err(format!(
                "Camera scan did not find a Google Authenticator QR code. {}",
                attempts.join("; ")
            ))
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
        if candidate.0 < min.0 || candidate.1 < min.1 || candidate.0 > max.0 || candidate.1 > max.1
        {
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
        let mut camera = rscam::Camera::new(device)
            .map_err(|error| format!("failed to open camera: {error}"))?;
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
                        && is_authenticator_qr_text(&text)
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

    fn is_authenticator_qr_text(text: &str) -> bool {
        text.starts_with("otpauth-migration://")
            || text.starts_with("otpauth://")
            || text.starts_with("steam://")
    }

    fn maybe_send_preview(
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

    fn send_status(events: &CameraScanSender, status: &str) {
        let _ = events.send(CameraScanEvent::Status(status.to_string()));
    }

    fn compressed_frame_to_luma(frame: &[u8]) -> Result<DecodedFrame, String> {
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

    fn yuyv_frame_to_luma(frame: &[u8], resolution: (u32, u32)) -> Result<DecodedFrame, String> {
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
        for chunk in frame[..expected].chunks_exact(4) {
            luma.push(chunk[0]);
            luma.push(chunk[2]);
        }
        Ok(DecodedFrame {
            luma,
            width: resolution.0,
            height: resolution.1,
        })
    }

    fn rgb3_frame_to_luma(frame: &[u8], resolution: (u32, u32)) -> Result<DecodedFrame, String> {
        packed_rgb_to_luma(frame, resolution.0, resolution.1, 0, 3, 0, 1, 2)
    }

    fn bgr3_frame_to_luma(frame: &[u8], resolution: (u32, u32)) -> Result<DecodedFrame, String> {
        packed_rgb_to_luma(frame, resolution.0, resolution.1, 0, 3, 2, 1, 0)
    }

    fn uyvy_frame_to_luma(frame: &[u8], resolution: (u32, u32)) -> Result<DecodedFrame, String> {
        packed_yuy2_to_luma(frame, resolution.0, resolution.1, 0, true)
    }

    fn gray8_frame_to_luma(frame: &[u8], resolution: (u32, u32)) -> Result<DecodedFrame, String> {
        gray8_to_luma(frame, resolution.0, resolution.1, 0)
    }

    fn pipewire_frame_to_luma(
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
        } else if format == VideoFormat::GRAY8 {
            gray8_to_luma(frame, width, height, stride)
        } else if format == VideoFormat::I420
            || format == VideoFormat::NV12
            || format == VideoFormat::NV21
        {
            gray8_to_luma(frame, width, height, stride)
        } else {
            Err(format!("unsupported PipeWire camera format: {format:?}"))
        }
    }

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
            for chunk in row.chunks_exact(4) {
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
            bgr3_frame_to_luma, is_authenticator_qr_text, packed_rgb_to_luma, rgb3_frame_to_luma,
            uyvy_frame_to_luma, yuyv_frame_to_luma,
        };

        #[test]
        fn authenticator_qr_text_accepts_google_and_otpauth_schemes() {
            assert!(is_authenticator_qr_text(
                "otpauth-migration://offline?data=abc"
            ));
            assert!(is_authenticator_qr_text(
                "otpauth://totp/Example?secret=abc"
            ));
            assert!(is_authenticator_qr_text("steam://J5GEIX2TIVBVERKU"));
            assert!(!is_authenticator_qr_text("https://example.com"));
        }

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
}

#[cfg(target_os = "linux")]
pub(crate) use linux::{CameraScanEvent, scan_google_authenticator_qr_from_camera};

#[cfg(not(target_os = "linux"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CameraPreview {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[cfg(not(target_os = "linux"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CameraScanEvent {
    Status(String),
    Preview(CameraPreview),
}

#[cfg(not(target_os = "linux"))]
pub(crate) async fn scan_google_authenticator_qr_from_camera(
    _timeout: std::time::Duration,
    _events: tokio::sync::mpsc::UnboundedSender<CameraScanEvent>,
    _cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<String, String> {
    Err("Camera import is currently available only on Linux.".to_string())
}
