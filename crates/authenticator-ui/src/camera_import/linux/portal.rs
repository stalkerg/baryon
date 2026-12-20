// SPDX-License-Identifier: GPL-3.0-only

use super::frame::{PreviewThrottle, maybe_send_preview, pipewire_frame_to_luma};
use super::{CameraScanError, CameraScanSender, CameraScanStatus, send_status};
use ashpd::desktop::camera::Camera;
use authenticator_domain::authenticator_uri_kind;
use pipewire as pw;
use proton_authenticator::qr::parse_qr_code;
use std::cell::{Cell, RefCell};
use std::os::fd::OwnedFd;
use std::rc::Rc;
use std::slice;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::Duration;

const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(120);

pub(super) async fn scan_with_camera_portal(
    timeout: Duration,
    events: CameraScanSender,
    cancelled: Arc<AtomicBool>,
) -> Result<String, CameraScanError> {
    if cancelled.load(Ordering::Relaxed) {
        return Err(CameraScanError::Cancelled);
    }

    send_status(&events, CameraScanStatus::RequestingAccess);
    tracing::info!("requesting camera access through xdg-desktop-portal");
    let camera = Camera::new()
        .await
        .map_err(|error| CameraScanError::OpenPortalFailed(error.to_string()))?;
    let present = camera
        .is_present()
        .await
        .map_err(|error| CameraScanError::QueryPortalFailed(error.to_string()))?;
    if !present {
        return Err(CameraScanError::NoPortalCamera);
    }

    camera
        .request_access(Default::default())
        .await
        .and_then(|request| request.response())
        .map_err(|error| classify_camera_access_error("camera access was not granted", error))?;
    if cancelled.load(Ordering::Relaxed) {
        return Err(CameraScanError::Cancelled);
    }

    send_status(&events, CameraScanStatus::Connected);
    tracing::info!("camera portal returned a PipeWire remote");

    let fd = open_camera_pipewire_remote(&camera).await?;
    run_native_pipewire_reader(fd, timeout, events, cancelled).await
}

async fn open_camera_pipewire_remote(camera: &Camera) -> Result<OwnedFd, CameraScanError> {
    camera
        .open_pipe_wire_remote(Default::default())
        .await
        .map_err(|error| {
            classify_camera_access_error("failed to open camera PipeWire remote", error)
        })
}

fn classify_camera_access_error(prefix: &str, error: ashpd::Error) -> CameraScanError {
    match error {
        ashpd::Error::Response(
            ashpd::desktop::ResponseError::Cancelled | ashpd::desktop::ResponseError::Other,
        )
        | ashpd::Error::Portal(
            ashpd::PortalError::NotAllowed(_) | ashpd::PortalError::Cancelled(_),
        ) => CameraScanError::PermissionDenied(format!("{prefix}: {error}")),
        other => CameraScanError::Technical(format!("{prefix}: {other}")),
    }
}

async fn run_native_pipewire_reader(
    fd: OwnedFd,
    timeout: Duration,
    events: CameraScanSender,
    cancelled: Arc<AtomicBool>,
) -> Result<String, CameraScanError> {
    tokio::task::spawn_blocking(move || scan_pipewire_stream(fd, timeout, events, cancelled))
        .await
        .map_err(|error| CameraScanError::TaskFailed(error.to_string()))?
}

fn scan_pipewire_stream(
    fd: OwnedFd,
    timeout: Duration,
    events: CameraScanSender,
    cancelled: Arc<AtomicBool>,
) -> Result<String, CameraScanError> {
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
    send_status(&events, CameraScanStatus::WaitingForFrames);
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
            let Ok((media_type, media_subtype)) = pw::spa::param::format_utils::parse_format(param)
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
                        CameraScanStatus::ReceivingFrames {
                            size: format!("{}×{}", size.width, size.height),
                        },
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
                        Some(text) if authenticator_uri_kind(&text).is_some() => {
                            tracing::info!("Google Authenticator QR code found in camera frame");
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
        Err(CameraScanError::PortalStreamFailed(error))
    } else if timed_out.load(Ordering::Relaxed) {
        tracing::warn!("camera scan timed out before a QR code was found");
        Err(CameraScanError::Timeout)
    } else if cancelled.load(Ordering::Relaxed) {
        tracing::info!("camera scan was cancelled");
        Err(CameraScanError::Cancelled)
    } else {
        Err(CameraScanError::StreamEnded)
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

    if data_type != pw::spa::buffer::DataType::MemFd {
        return Err(format!(
            "PipeWire buffer has unsupported unmapped data type {data_type:?}"
        ));
    }

    // MAP_BUFFERS should normally expose a borrowed slice above. Keep this
    // fd-backed path for compositors/portal implementations that negotiate
    // mappable buffers but do not attach the mapped pointer to the Data.
    let mapping = MappedPipeWireBuffer::new(fd, mapoffset, maxsize)?;
    Ok(read(mapping.as_slice()))
}

struct MappedPipeWireBuffer {
    ptr: *mut libc::c_void,
    len: usize,
}

impl MappedPipeWireBuffer {
    fn new(fd: i32, offset: libc::off_t, len: usize) -> Result<Self, String> {
        if len > isize::MAX as usize {
            return Err(format!(
                "PipeWire buffer is too large to map safely: {len} bytes"
            ));
        }

        // SAFETY: fd, offset, and len come from the live PipeWire buffer. `len`
        // is non-zero and bounded above; an invalid fd or offset is reported by
        // mmap. The returned mapping is owned by `Self` and unmapped in Drop.
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ,
                libc::MAP_SHARED,
                fd,
                offset,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(format!(
                "failed to mmap PipeWire camera buffer: {}",
                std::io::Error::last_os_error()
            ));
        }

        let mapping = Self { ptr, len };
        if mapping.ptr.is_null() {
            return Err("PipeWire camera buffer was mapped at a null address".to_string());
        }
        Ok(mapping)
    }

    fn as_slice(&self) -> &[u8] {
        // SAFETY: construction accepts only a successful, non-null, read-only
        // mapping of `len <= isize::MAX`. The slice borrows `self`, so it cannot
        // outlive the mapping that Drop releases.
        unsafe { slice::from_raw_parts(self.ptr.cast::<u8>(), self.len) }
    }
}

impl Drop for MappedPipeWireBuffer {
    fn drop(&mut self) {
        // SAFETY: `ptr` and `len` describe the still-owned mapping created by
        // mmap in `new`; this is its single munmap call, including on unwind.
        let result = unsafe { libc::munmap(self.ptr, self.len) };
        if result != 0 {
            tracing::debug!(
                error = %std::io::Error::last_os_error(),
                "failed to unmap PipeWire camera buffer"
            );
        }
    }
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
            pw::spa::pod::Value::Choice(pw::spa::pod::ChoiceValue::Int(pw::spa::utils::Choice(
                pw::spa::utils::ChoiceFlags::empty(),
                pw::spa::utils::ChoiceEnum::Range {
                    default: 4,
                    min: 2,
                    max: 8,
                },
            ),)),
        ),
        pw::spa::pod::Property::new(SPA_PARAM_BUFFERS_BLOCKS, pw::spa::pod::Value::Int(1)),
        pw::spa::pod::Property::new(SPA_PARAM_BUFFERS_SIZE, pw::spa::pod::Value::Int(size)),
        pw::spa::pod::Property::new(SPA_PARAM_BUFFERS_STRIDE, pw::spa::pod::Value::Int(stride)),
        pw::spa::pod::Property::new(SPA_PARAM_BUFFERS_ALIGN, pw::spa::pod::Value::Int(16)),
        pw::spa::pod::Property::new(
            SPA_PARAM_BUFFERS_DATA_TYPE,
            pw::spa::pod::Value::Choice(pw::spa::pod::ChoiceValue::Int(pw::spa::utils::Choice(
                pw::spa::utils::ChoiceFlags::empty(),
                pw::spa::utils::ChoiceEnum::Flags {
                    default: memfd_mask,
                    flags: vec![memfd_mask],
                },
            ),)),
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
    let size =
        i32::try_from(size).map_err(|_| "PipeWire camera buffer size is too large".to_string())?;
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
) -> Result<PipeWireCameraNode, CameraScanError> {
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
            let role = property_value(props, "media.role");
            let media_class = property_value(props, "media.class");
            if role.as_deref() == Some("Camera") || media_class.as_deref() == Some("Video/Source") {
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

    node.borrow().clone().ok_or(CameraScanError::NoPortalStream)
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

#[cfg(test)]
mod tests {
    use super::classify_camera_access_error;
    use crate::camera_import::CameraScanError;

    #[test]
    fn portal_denials_are_classified_as_permission_denied() {
        assert!(matches!(
            classify_camera_access_error(
                "denied",
                ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled),
            ),
            CameraScanError::PermissionDenied(_)
        ));
        assert!(matches!(
            classify_camera_access_error(
                "denied",
                ashpd::Error::Portal(ashpd::PortalError::NotAllowed("blocked".to_string())),
            ),
            CameraScanError::PermissionDenied(_)
        ));
        assert!(matches!(
            classify_camera_access_error(
                "denied",
                ashpd::Error::Portal(ashpd::PortalError::Cancelled("cancelled".to_string())),
            ),
            CameraScanError::PermissionDenied(_)
        ));
        assert!(matches!(
            classify_camera_access_error(
                "failed",
                ashpd::Error::Portal(ashpd::PortalError::Failed("backend".to_string())),
            ),
            CameraScanError::Technical(_)
        ));
    }
}
