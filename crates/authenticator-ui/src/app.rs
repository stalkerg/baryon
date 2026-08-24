// SPDX-License-Identifier: GPL-3.0-only

use crate::camera_import::{
    CameraScanEvent, scan_authenticator_qr_image, scan_google_authenticator_qr_from_camera,
};
use crate::components::controls::{
    choice_button, choice_button_with_id, danger_button, danger_button_with_id, disabled_button,
    ghost_button, icon_button, lucide_icon, password_visibility_button, primary_button,
    primary_button_with_id, secondary_button, secondary_button_with_id, settings_switch,
    sidebar_button,
};
#[cfg(test)]
use crate::components::selectors::language_label;
use crate::components::selectors::{
    DigitStyleSelectItem, LanguageSelectItem, ThemeModeSelectItem, digit_style_label,
    digit_style_select_index, digit_style_select_items, digit_style_selector,
    language_preference_label, language_select_index, language_select_items, language_selector,
    theme_mode_label, theme_mode_select_index, theme_mode_select_items, theme_mode_selector,
};
use crate::components::text_input::{TextInput, TextInputTheme, bind_keys as bind_text_input_keys};
use crate::components::theme_bridge::{apply_component_theme, theme_is_light};
use crate::gpui_http::BaryonGpuiHttpClient;
use crate::i18n::{I18n, LanguagePreference};
use crate::import_flow::{
    IMPORT_SOURCE_ORDER, ImportModalStep, ImportRunReport, ImportSource,
    apply_import_summary_to_report, import_error_bad_password, import_error_needs_password,
    import_failure_message, import_result_notification, import_run_detail,
    import_source_allows_multiple_files, import_source_can_retry_with_password,
    import_source_extension_error, import_source_file_hint_text, import_source_has_valid_extension,
    import_source_instruction_texts, import_source_label, import_source_provider_for_path,
    import_source_supported,
};
#[cfg(test)]
use crate::import_flow::{import_source_file_hint, import_source_instruction};
use crate::preferences::DigitStyle;
use crate::state::{AppStatus, AuthenticatorAppState, AuthenticatorItemViewModel, unix_now};
use crate::theme::{Theme, ThemeMode};
use authenticator_app::{
    AppError, ImportProvider, LocalAuthenticatorService, PendingOrderReplay, SyncSummary,
};
use authenticator_domain::{AuthenticatorItem, EntryType, ItemUpdate, NewItem, OtpAlgorithm};
#[cfg(not(test))]
use authenticator_security::KeyringSecretStore;
#[cfg(test)]
use authenticator_security::MemorySecretStore;
use authenticator_security::StorageKeySource;
use authenticator_storage::LibsqlItemRepository;
use authenticator_sync::{
    PendingSecondFactorSession, ProtonAPISession, ProtonLoginOutcome, ProtonSessionService,
};
use directories::{ProjectDirs, UserDirs};
use gpui::{
    Anchor, Animation, AnimationExt as _, AnyElement, App, AsyncApp, Bounds, ClipboardItem,
    Context, Entity, Focusable, Hsla, Image, ImageFormat, IntoElement, KeyBinding, MouseButton,
    ObjectFit, PathBuilder, PathPromptOptions, Rgba, ScrollHandle, SharedString, Subscription,
    WeakEntity, Window, WindowAppearance, WindowBounds, WindowOptions, actions, canvas, div,
    ease_out_quint, img, point, prelude::*, px, rgb, rgba, size,
};
use gpui_component::{
    Root as ComponentRoot, WindowExt as _,
    button::{Button as ComponentButton, ButtonVariant, ButtonVariants as _},
    dialog::DialogButtonProps,
    group_box::{GroupBox, GroupBoxVariants as _},
    menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem},
    notification::Notification,
    select::{SelectEvent, SelectState},
    tab::{Tab, TabBar},
};
use lucide_icons::{Icon as LucideIcon, LUCIDE_FONT_BYTES};
use proton_authenticator::TOTPIssuerMapper;
use std::borrow::Cow;
use std::fs;
use std::path::PathBuf;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use tokio::runtime::Runtime;

mod modals;

#[cfg(test)]
use modals::proton_sync_intro_visible;
use modals::{
    add_form_modal, backup_modal, export_modal, import_modal, lock_modal, sync_auth_modal,
    unlock_panel,
};

actions!(
    authenticator_root,
    [
        NewEntry,
        FocusSearch,
        OpenSettings,
        OpenImport,
        OpenExport,
        CopySelectedToken,
        DeleteSelectedToken,
        CancelUi,
        SubmitActiveForm,
        FocusNextField,
        FocusPreviousField
    ]
);

const BARYON_ROOT_CONTEXT: &str = "BaryonRoot";

fn bind_root_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-n", NewEntry, Some(BARYON_ROOT_CONTEXT)),
        KeyBinding::new("ctrl-f", FocusSearch, Some(BARYON_ROOT_CONTEXT)),
        KeyBinding::new("ctrl-,", OpenSettings, Some(BARYON_ROOT_CONTEXT)),
        KeyBinding::new("ctrl-i", OpenImport, Some(BARYON_ROOT_CONTEXT)),
        KeyBinding::new("ctrl-e", OpenExport, Some(BARYON_ROOT_CONTEXT)),
        KeyBinding::new("enter", CopySelectedToken, Some(BARYON_ROOT_CONTEXT)),
        KeyBinding::new("space", CopySelectedToken, Some(BARYON_ROOT_CONTEXT)),
        KeyBinding::new("delete", DeleteSelectedToken, Some(BARYON_ROOT_CONTEXT)),
        KeyBinding::new("escape", CancelUi, Some(BARYON_ROOT_CONTEXT)),
        KeyBinding::new("tab", FocusNextField, Some(BARYON_ROOT_CONTEXT)),
        KeyBinding::new("shift-tab", FocusPreviousField, Some(BARYON_ROOT_CONTEXT)),
        KeyBinding::new("enter", SubmitActiveForm, Some("TextInput")),
        KeyBinding::new("tab", FocusNextField, Some("TextInput")),
        KeyBinding::new("shift-tab", FocusPreviousField, Some("TextInput")),
    ]);
}

const NOTIFICATION_VISIBLE_TICKS: u8 = 6;
const CAMERA_SCAN_TIMEOUT: Duration = Duration::from_secs(18);
const DEFAULT_WINDOW_WIDTH: f32 = 800.0;
const DEFAULT_WINDOW_HEIGHT: f32 = 600.0;
const READY_SIDEBAR_WIDTH: f32 = 56.0;
const TOKEN_GRID_LEFT_PADDING: f32 = 24.0;
const TOKEN_GRID_SCROLLBAR_WIDTH: f32 = 8.0;
const TOKEN_GRID_RIGHT_PADDING: f32 = TOKEN_GRID_LEFT_PADDING - TOKEN_GRID_SCROLLBAR_WIDTH;
const TOKEN_GRID_GAP: f32 = 12.0;
const TOKEN_CARD_BASIS: f32 = 312.0;
const TOKEN_CARD_MIN_WIDTH: f32 = 280.0;
const TOKEN_CARD_MAX_WIDTH: f32 = 380.0;
const TOKEN_DRAG_AUTOSCROLL_EDGE: f32 = 48.0;
const TOKEN_DRAG_AUTOSCROLL_STEP: f32 = 18.0;
const ISSUER_FALLBACK_LOGO_SIZE: f32 = 36.0;
const ISSUER_FALLBACK_GRADIENT_SLICES: usize = 9;
const ISSUER_FALLBACK_WARM_BOTTOM_HEX: u32 = 0xf1c77a;
const SETTING_THEME: &str = "theme";
const SETTING_DIGIT_STYLE: &str = "digitStyle";
const SETTING_LANGUAGE: &str = "language";
const SETTING_HIDE_CODES: &str = "hideCodes";
const SETTING_PRIVACY_HIDE_INACTIVE: &str = "privacyHideInactive";
const SETTING_ANIMATE_CODES: &str = "animateCodes";
const JAPANESE_UI_FONT_FAMILIES: &[&str] = &[
    "Noto Sans CJK JP",
    "Source Han Sans JP",
    "IPAPGothic",
    "IPAGothic",
    "IPAMonaUIGothic",
    "Droid Sans Fallback",
    "M+1 Nerd Font Propo",
    "M+1 Nerd Font",
    "Noto Sans JP",
    "M PLUS 1",
    "M PLUS 1p",
    "M+ 1p",
];
const CHINESE_SIMPLIFIED_UI_FONT_FAMILIES: &[&str] = &[
    "Noto Sans CJK SC",
    "Noto Sans SC",
    "Source Han Sans SC",
    "WenQuanYi Zen Hei",
    "Microsoft YaHei",
    "Droid Sans Fallback",
    "M+1 Nerd Font Propo",
    "M+1 Nerd Font",
];
const CHINESE_TRADITIONAL_UI_FONT_FAMILIES: &[&str] = &[
    "Noto Sans CJK TC",
    "Noto Sans TC",
    "Source Han Sans TC",
    "Microsoft JhengHei",
    "Droid Sans Fallback",
    "M+1 Nerd Font Propo",
    "M+1 Nerd Font",
];
const TOTP_DIGIT_OPTIONS: [u8; 3] = [6, 7, 8];
const TOTP_PERIOD_OPTIONS: [u16; 2] = [30, 60];
const TOTP_ALGORITHM_OPTIONS: [OtpAlgorithm; 3] = [
    OtpAlgorithm::Sha1,
    OtpAlgorithm::Sha256,
    OtpAlgorithm::Sha512,
];
const BARYON_APP_ICON_PNG: &[u8] =
    include_bytes!("../../../packaging/flatpak/icons/hicolor/256x256/apps/app.baryon.Baryon.png");
const BARYON_PROJECT_URL: &str =
    "https://app.radicle.xyz/nodes/rosa.radicle.network/rad:z3wK5io4NPwG5sjWpfSP5hjskyJPt";
const BARYON_ISSUES_URL: &str =
    "https://radicle.network/nodes/rosa.radicle.network/rad:z3wK5io4NPwG5sjWpfSP5hjskyJPt/issues";
const PROTON_SIGNUP_URL: &str = "https://account.proton.me/signup";
static ISSUER_MAPPER: OnceLock<TOTPIssuerMapper> = OnceLock::new();
static BARYON_APP_ICON: OnceLock<Arc<Image>> = OnceLock::new();

pub fn run() {
    let runtime = Arc::new(Runtime::new().expect("failed to create Tokio runtime"));
    let service = runtime.block_on(open_service(false));
    let http_client =
        BaryonGpuiHttpClient::new(runtime.clone()).expect("failed to create GPUI HTTP client");
    gpui_platform::application()
        .with_http_client(Arc::new(http_client))
        .run(move |cx: &mut App| {
            if let Err(error) = cx
                .text_system()
                .add_fonts(vec![Cow::Borrowed(LUCIDE_FONT_BYTES)])
            {
                tracing::warn!(%error, "failed to load Lucide icon font");
            }
            gpui_component::init(cx);
            bind_text_input_keys(cx);
            bind_root_keys(cx);
            let bounds = Bounds::centered(
                None,
                size(px(DEFAULT_WINDOW_WIDTH), px(DEFAULT_WINDOW_HEIGHT)),
                cx,
            );
            let mut runtime = Some(runtime);
            let mut service = Some(service);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(420.0), px(480.0))),
                    app_id: Some("app.baryon.Baryon".to_string()),
                    ..Default::default()
                },
                move |window, cx| {
                    let system_appearance = window.appearance();
                    let view = cx.new(|cx| {
                        let mut view = RootView::new(
                            runtime.take().expect("runtime consumed once"),
                            service.take().expect("service consumed once"),
                            system_appearance,
                            cx,
                        );
                        window.set_window_title("Baryon");
                        view.observe_window_appearance(window, cx);
                        view.observe_window_activation(window, cx);
                        view.start_ticker(cx);
                        view.start_initial_proton_sync(cx);
                        view
                    });
                    cx.new(|cx| ComponentRoot::new(view, window, cx))
                },
            )
            .expect("failed to open GPUI window");
            cx.activate(true);
        });
}

#[cfg(not(test))]
type AppSecretStore = KeyringSecretStore;
#[cfg(test)]
type AppSecretStore = MemorySecretStore;

async fn open_service(
    allow_fallback_creation: bool,
) -> Result<LocalAuthenticatorService<AppSecretStore>, String> {
    let db_path = database_path()?;
    let repo = LibsqlItemRepository::open(&db_path)
        .await
        .map_err(|e| e.to_string())?;
    let keyring = app_secret_store();
    LocalAuthenticatorService::open(repo, keyring, allow_fallback_creation)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(not(test))]
fn app_secret_store() -> AppSecretStore {
    let service_name = if cfg!(debug_assertions) {
        KeyringSecretStore::DEV_SERVICE_NAME
    } else {
        KeyringSecretStore::SERVICE_NAME
    };
    let fallback_service_names = keyring_fallback_service_names(cfg!(debug_assertions));

    if fallback_service_names.is_empty() {
        KeyringSecretStore::new(service_name)
    } else {
        KeyringSecretStore::with_fallback_service_names(service_name, fallback_service_names)
    }
}

#[cfg(test)]
fn app_secret_store() -> AppSecretStore {
    MemorySecretStore::default()
}

#[cfg(not(test))]
fn keyring_fallback_service_names(debug_build: bool) -> Vec<String> {
    let env_fallbacks = std::env::var("BARYON_KEYRING_FALLBACK_SERVICES")
        .ok()
        .map(|value| parse_keyring_fallback_service_names(&value))
        .unwrap_or_default();
    let inferred_legacy_fallback = std::env::var("USER")
        .ok()
        .and_then(|username| inferred_user_legacy_keyring_service_name(&username, debug_build));

    deduplicate_keyring_service_names(
        inferred_legacy_fallback
            .into_iter()
            .chain(env_fallbacks)
            .collect(),
    )
}

fn parse_keyring_fallback_service_names(value: &str) -> Vec<String> {
    deduplicate_keyring_service_names(
        value
            .split(',')
            .map(str::trim)
            .filter(|service_name| !service_name.is_empty())
            .map(ToOwned::to_owned)
            .collect(),
    )
}

fn deduplicate_keyring_service_names(service_names: Vec<String>) -> Vec<String> {
    service_names.into_iter().fold(
        Vec::new(),
        |mut service_names: Vec<String>, service_name| {
            if !service_names.contains(&service_name) {
                service_names.push(service_name);
            }
            service_names
        },
    )
}

fn inferred_user_legacy_keyring_service_name(username: &str, debug_build: bool) -> Option<String> {
    let username = username.trim();
    if username.is_empty()
        || username
            .chars()
            .any(|ch| ch == ',' || ch == '/' || ch.is_whitespace())
    {
        return None;
    }

    let suffix = if debug_build { ".dev" } else { "" };
    Some(format!("dev.{username}.baryon{suffix}"))
}

fn database_path() -> Result<PathBuf, String> {
    let dirs = ProjectDirs::from("app", "baryon", "Baryon")
        .ok_or_else(|| "could not determine application data directory".to_string())?;
    let data_dir = dirs.data_local_dir();
    fs::create_dir_all(data_dir).map_err(|e| format!("could not create data directory: {e}"))?;
    Ok(data_dir.join("authenticator.libsql"))
}

pub fn log_dir() -> Result<PathBuf, String> {
    let dirs = ProjectDirs::from("app", "baryon", "Baryon")
        .ok_or_else(|| "could not determine application log directory".to_string())?;
    let base = dirs.state_dir().unwrap_or_else(|| dirs.data_local_dir());
    let logs = base.join("logs");
    fs::create_dir_all(&logs).map_err(|e| format!("could not create log directory: {e}"))?;
    Ok(logs)
}

fn default_dialog_dir() -> PathBuf {
    UserDirs::new()
        .and_then(|dirs| {
            dirs.document_dir()
                .or(Some(dirs.home_dir()))
                .map(|path| path.to_path_buf())
        })
        .unwrap_or_else(|| PathBuf::from("."))
}

fn user_home_dir() -> Result<PathBuf, String> {
    UserDirs::new()
        .map(|dirs| dirs.home_dir().to_path_buf())
        .ok_or_else(|| "could not determine user home directory".to_string())
}

fn display_file_name(path: &std::path::Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| path.display().to_string())
}

#[cfg(target_os = "linux")]
fn open_log_folder(path: PathBuf) {
    std::thread::spawn(move || {
        const OPENERS: &[(&str, &[&str])] = &[
            ("xdg-open", &[]),
            ("kde-open5", &[]),
            ("kde-open", &[]),
            ("kioclient5", &["exec"]),
            ("kioclient", &["exec"]),
            ("gio", &["open"]),
        ];

        for (program, args) in OPENERS {
            tracing::info!(
                program,
                args = ?args,
                path = %path.display(),
                "trying log folder opener"
            );
            match std::process::Command::new(program)
                .args(*args)
                .arg(&path)
                .output()
            {
                Ok(output) if output.status.success() => {
                    tracing::info!(
                        program,
                        status = %output.status,
                        "log folder opener succeeded"
                    );
                    return;
                }
                Ok(output) => {
                    tracing::warn!(
                        program,
                        status = %output.status,
                        stdout = %String::from_utf8_lossy(&output.stdout).trim(),
                        stderr = %String::from_utf8_lossy(&output.stderr).trim(),
                        "log folder opener failed"
                    );
                }
                Err(error) => {
                    tracing::warn!(program, error = %error, "failed to start log folder opener");
                }
            }
        }

        tracing::warn!(path = %path.display(), "all log folder openers failed");
    });
}

#[cfg(not(target_os = "linux"))]
fn open_log_folder(path: PathBuf) {
    tracing::warn!(
        path = %path.display(),
        "log folder opening is currently implemented only on Linux"
    );
}

#[cfg(target_os = "linux")]
async fn verify_fingerprint_for_unlock() -> Result<(), String> {
    crate::biometric::verify_fingerprint()
        .await
        .map_err(|error| error.to_string())
}

#[cfg(not(target_os = "linux"))]
async fn verify_fingerprint_for_unlock() -> Result<(), String> {
    Err("fingerprint unlock is unavailable".to_string())
}

fn issuer_initials(issuer: &str) -> String {
    issuer
        .trim()
        .chars()
        .find(|character| character.is_ascii_alphanumeric())
        .map(|character| character.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "-".to_string())
}

fn issuer_icon_url(issuer: &str) -> Option<String> {
    let issuer = issuer.trim();
    if issuer.is_empty() {
        return None;
    }

    ISSUER_MAPPER
        .get_or_init(TOTPIssuerMapper::new)
        .lookup(issuer)
        .map(|info| info.icon_url)
        .filter(|url| !url.trim().is_empty())
}

fn item_sync_indicator_enabled(sync_enabled: bool, has_sync_metadata: bool) -> bool {
    sync_enabled && !has_sync_metadata
}

fn selected_token_index(
    items: &[AuthenticatorItemViewModel],
    selected_id: Option<&str>,
) -> Option<usize> {
    selected_id
        .and_then(|id| items.iter().position(|item| item.id == id))
        .or_else(|| (!items.is_empty()).then_some(0))
}

fn sync_summary_message(summary: &SyncSummary, i18n: &I18n) -> String {
    let mut message = i18n.text_with_three_str(
        "sync-summary-primary",
        "fetched",
        &summary.fetched_remote_entries.to_string(),
        "upserts",
        &summary.local_upserts.to_string(),
        "deletes",
        &summary.local_deletes.to_string(),
    );
    message.push(' ');
    message.push_str(&i18n.text_with_three_str(
        "sync-summary-remote",
        "creates",
        &summary.remote_creates.to_string(),
        "updates",
        &summary.remote_updates.to_string(),
        "deletes",
        &summary.remote_deletes.to_string(),
    ));
    if summary.remote_reorders > 0 {
        message.push(' ');
        message.push_str(&i18n.text_with_str(
            "sync-summary-reorders",
            "count",
            &summary.remote_reorders.to_string(),
        ));
    }
    if summary.pending_order_retained {
        message.push(' ');
        message.push_str(&i18n.text("sync-summary-order-queued"));
    }
    message
}

fn baryon_app_icon(size: f32, opacity: f32) -> AnyElement {
    div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .opacity(opacity)
        .child(
            img(baryon_app_icon_image())
                .size_full()
                .object_fit(ObjectFit::Contain),
        )
        .into_any_element()
}

fn baryon_app_icon_image() -> Arc<Image> {
    BARYON_APP_ICON
        .get_or_init(|| {
            Arc::new(Image::from_bytes(
                ImageFormat::Png,
                BARYON_APP_ICON_PNG.to_vec(),
            ))
        })
        .clone()
}

fn text_input_theme(theme: Theme) -> TextInputTheme {
    TextInputTheme {
        background: theme.background,
        border: theme.border,
        focused_border: theme.accent,
        text: theme.text,
        placeholder: theme.muted_text,
        selection: theme.accent.opacity(0.18),
        cursor: theme.accent,
    }
}

fn requires_proton_key_unlock(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    message.contains("no unlocked user keys")
        || message.contains("none could be unlocked")
        || message.contains("unable to unlock")
        || message.contains("unable to locate passphrase")
        || message.contains("no passphrase found")
}

fn proton_key_unlock_failure_notification(message: &str, i18n: &I18n) -> String {
    let lower = message.to_ascii_lowercase();
    if lower.contains("none could be unlocked")
        || lower.contains("unable to unlock")
        || lower.contains("passphrase")
        || lower.contains("no unlocked user keys")
    {
        i18n.text("proton-key-unlock-failed-password")
    } else if lower.contains("incorrect login credentials") || lower.contains("\"code\":8002") {
        i18n.text("proton-password-not-accepted")
    } else if lower.contains("missingscopes") && lower.contains("locked") {
        i18n.text("proton-reauth-required")
    } else {
        i18n.text_with_str(
            "proton-key-unlock-failed-generic",
            "error",
            &compact_notification_error(message, i18n),
        )
    }
}

fn localize_camera_message(message: &str, i18n: &I18n) -> String {
    match message {
        "No authenticator QR code was found in the image." => {
            i18n.text("camera-error-no-qr-in-image")
        }
        "Opening camera device…" => i18n.text("camera-status-opening-device"),
        "Camera portal did not return frames. Trying direct camera access…" => {
            i18n.text("camera-status-portal-fallback")
        }
        "Requesting camera access…" => i18n.text("camera-status-requesting-access"),
        "Camera connected. Looking for QR code…" => i18n.text("camera-status-connected"),
        "Camera stream found. Waiting for frames…" => i18n.text("camera-status-waiting-frames"),
        "Camera scan was cancelled." => i18n.text("camera-error-cancelled"),
        "No camera is available through the desktop portal." => {
            i18n.text("camera-error-no-portal-camera")
        }
        "Camera scan timed out before a QR code was found." => i18n.text("camera-error-timeout"),
        "Camera stream ended before a QR code was found." => i18n.text("camera-error-stream-ended"),
        "Camera portal did not expose a camera stream." => {
            i18n.text("camera-error-no-portal-stream")
        }
        "No camera device was found. In Flatpak, make sure the camera portal is available." => {
            i18n.text("camera-error-no-device")
        }
        "Camera import is currently available only on Linux." => {
            i18n.text("camera-error-linux-only")
        }
        _ => {
            if let Some(size) = message.strip_prefix("Receiving camera frames: ") {
                i18n.text_with_str("camera-status-receiving-frames", "size", size)
            } else if let Some(error) = message.strip_prefix("Camera scan task failed: ") {
                i18n.text_with_str("camera-error-task-failed", "error", error)
            } else if let Some(error) = message.strip_prefix("Camera portal stream failed: ") {
                i18n.text_with_str("camera-error-portal-stream-failed", "error", error)
            } else if let Some(error) = message.strip_prefix("failed to open camera portal: ") {
                i18n.text_with_str("camera-error-open-portal-failed", "error", error)
            } else if let Some(error) = message.strip_prefix("failed to query camera portal: ") {
                i18n.text_with_str("camera-error-query-portal-failed", "error", error)
            } else if let Some(details) =
                message.strip_prefix("Camera scan did not find a Google Authenticator QR code. ")
            {
                i18n.text_with_str("camera-error-google-qr-not-found", "details", details)
            } else if let Some(details) = message.strip_prefix("Camera scan failed. ") {
                i18n.text_with_str("camera-error-scan-failed", "details", details)
            } else {
                message.to_string()
            }
        }
    }
}

fn compact_notification_error(message: &str, i18n: &I18n) -> String {
    const MAX_LEN: usize = 180;
    const MAX_TOKEN_LEN: usize = 72;

    let mut compact = String::new();
    for token in message.split_whitespace() {
        let mut token = token.to_string();
        if token.len() > MAX_TOKEN_LEN {
            token.truncate(MAX_TOKEN_LEN);
            token.push('…');
        }
        if !compact.is_empty() {
            compact.push(' ');
        }
        compact.push_str(&token);
    }

    if compact.len() > MAX_LEN {
        compact.truncate(MAX_LEN);
        compact.push('…');
    }

    if compact.is_empty() {
        i18n.text("proton-error-unknown")
    } else {
        compact
    }
}

fn next_focus_index(len: usize, focused: Option<usize>, reverse: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }

    match (focused, reverse) {
        (Some(index), false) if index + 1 < len => Some(index + 1),
        (Some(_), false) | (None, false) => Some(0),
        (Some(index), true) if index > 0 && index < len => Some(index - 1),
        (Some(_), true) | (None, true) => Some(len - 1),
    }
}

#[derive(Default)]
struct NotificationLifetime {
    message: Option<String>,
    ticks_remaining: u8,
}

struct BaryonNotification;

impl NotificationLifetime {
    fn advance(&mut self, notification: &mut Option<String>) {
        let Some(message) = notification.as_ref() else {
            self.message = None;
            self.ticks_remaining = 0;
            return;
        };

        if self.message.as_ref() != Some(message) {
            self.message = Some(message.clone());
            self.ticks_remaining = NOTIFICATION_VISIBLE_TICKS;
            return;
        }

        if self.ticks_remaining > 0 {
            self.ticks_remaining -= 1;
        }
        if self.ticks_remaining == 0 {
            *notification = None;
            self.message = None;
        }
    }
}

type UiService = Result<LocalAuthenticatorService<AppSecretStore>, String>;

fn load_ui_settings(runtime: &Runtime, service: &UiService) -> UiSettings {
    let Ok(service) = service.as_ref() else {
        return UiSettings::default();
    };

    let theme_mode = runtime
        .block_on(service.get_setting(SETTING_THEME))
        .ok()
        .flatten()
        .as_deref()
        .and_then(ThemeMode::from_setting)
        .unwrap_or_default();
    let hide_codes = runtime
        .block_on(service.get_setting(SETTING_HIDE_CODES))
        .ok()
        .flatten()
        .as_deref()
        .and_then(bool_from_setting)
        .unwrap_or_default();
    let privacy_hide_inactive = runtime
        .block_on(service.get_setting(SETTING_PRIVACY_HIDE_INACTIVE))
        .ok()
        .flatten()
        .as_deref()
        .and_then(bool_from_setting)
        .unwrap_or(true);
    let digit_style = runtime
        .block_on(service.get_setting(SETTING_DIGIT_STYLE))
        .ok()
        .flatten()
        .as_deref()
        .and_then(DigitStyle::from_setting)
        .unwrap_or_default();
    let animate_codes = runtime
        .block_on(service.get_setting(SETTING_ANIMATE_CODES))
        .ok()
        .flatten()
        .as_deref()
        .and_then(bool_from_setting)
        .unwrap_or_default();
    let language = runtime
        .block_on(service.get_setting(SETTING_LANGUAGE))
        .ok()
        .flatten()
        .as_deref()
        .and_then(LanguagePreference::from_setting)
        .unwrap_or_default();

    UiSettings {
        theme_mode,
        hide_codes,
        privacy_hide_inactive,
        digit_style,
        animate_codes,
        language,
    }
}

fn load_storage_key_source(runtime: &Runtime, service: &UiService) -> Option<StorageKeySource> {
    service
        .as_ref()
        .ok()
        .filter(|service| service.is_ready())
        .and_then(|service| runtime.block_on(service.storage_key_source()).ok())
}

fn load_biometric_unlock_enabled(runtime: &Runtime, service: &UiService) -> bool {
    service
        .as_ref()
        .ok()
        .and_then(|service| runtime.block_on(service.biometric_unlock_enabled()).ok())
        .unwrap_or_default()
}

fn load_last_backup_epoch(runtime: &Runtime, service: &UiService) -> Option<i64> {
    service
        .as_ref()
        .ok()
        .filter(|service| service.is_ready())
        .and_then(|service| runtime.block_on(service.last_backup_epoch()).ok())
        .flatten()
}

struct AddForm {
    editing_id: Option<String>,
    mode: AddFormMode,
    entry_type: EntryType,
    issuer: Entity<TextInput>,
    name: Entity<TextInput>,
    secret: Entity<TextInput>,
    qr_uri: Entity<TextInput>,
    note: Entity<TextInput>,
    period: u16,
    digits: u8,
    algorithm: OtpAlgorithm,
    show_advanced: bool,
    error: Option<String>,
    qr_scanning: bool,
    qr_scan_id: u64,
    qr_cancel: Option<Arc<AtomicBool>>,
    qr_preview: Option<Arc<Image>>,
    qr_status: Option<String>,
    scroll_handle: ScrollHandle,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AddFormMode {
    Manual,
    ScanQr,
    ReviewQr,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PasswordPromptFocusTarget {
    UnlockStorage,
    ProtonKeyUnlock,
    ImportPassword,
    ExportPassword,
    BackupPassword,
    LockPassword,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum ComponentDialogRequest {
    Delete(String),
    ResetLocalData,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct AddFormValues {
    entry_type: EntryType,
    issuer: String,
    name: String,
    secret: String,
    note: String,
    period: u16,
    digits: u8,
    algorithm: OtpAlgorithm,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct EntryFormPayload {
    entry_type: EntryType,
    issuer: String,
    name: String,
    secret: String,
    note: String,
    period: u16,
    digits: u8,
    algorithm: OtpAlgorithm,
}

impl EntryFormPayload {
    fn into_new_item(self) -> NewItem {
        NewItem {
            entry_type: self.entry_type,
            issuer: self.issuer,
            name: self.name,
            note: self.note,
            period: self.period,
            digits: self.digits,
            algorithm: self.algorithm,
            secret: self.secret,
        }
    }

    fn into_item_update(self) -> ItemUpdate {
        ItemUpdate {
            entry_type: self.entry_type,
            issuer: self.issuer,
            name: self.name,
            note: self.note,
            period: self.period,
            digits: self.digits,
            algorithm: self.algorithm,
            secret: self.secret,
        }
    }
}

impl From<NewItem> for EntryFormPayload {
    fn from(item: NewItem) -> Self {
        Self {
            entry_type: item.entry_type,
            issuer: item.issuer,
            name: item.name,
            secret: item.secret,
            note: item.note,
            period: item.period,
            digits: item.digits,
            algorithm: item.algorithm,
        }
    }
}

fn entry_form_payload_from_values(
    values: AddFormValues,
    i18n: &I18n,
) -> Result<EntryFormPayload, String> {
    if looks_like_supported_authenticator_uri(&values.secret) {
        return Err(i18n.text("add-uri-wrong-tab"));
    }

    let entry_type = values.entry_type;
    let issuer = if entry_type == EntryType::Steam {
        "Steam".to_string()
    } else {
        values.issuer.trim().to_string()
    };

    Ok(EntryFormPayload {
        entry_type,
        issuer,
        name: values.name.trim().to_string(),
        secret: values.secret.trim().to_string(),
        note: values.note,
        period: if entry_type == EntryType::Steam {
            30
        } else {
            values.period
        },
        digits: if entry_type == EntryType::Steam {
            5
        } else {
            values.digits
        },
        algorithm: if entry_type == EntryType::Steam {
            OtpAlgorithm::Sha1
        } else {
            values.algorithm
        },
    })
}

fn looks_like_supported_authenticator_uri(value: &str) -> bool {
    let lower = value.trim().to_ascii_lowercase();
    lower.starts_with("otpauth://") || lower.starts_with("steam://")
}

fn add_form_item_from_authenticator_uri(
    uri: &str,
    note: String,
    i18n: &I18n,
) -> Result<NewItem, String> {
    let trimmed = uri.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("otpauth-migration://") {
        return Err(i18n.text("add-google-export-qr-use-import"));
    }
    if !looks_like_supported_authenticator_uri(trimmed) {
        return Err(i18n.text("add-uri-expected"));
    }

    NewItem::from_uri(trimmed, note).map_err(|error| error.to_string())
}

fn cancel_add_form_qr_scan(form: &mut AddForm) {
    if let Some(cancelled) = form.qr_cancel.take() {
        cancelled.store(true, Ordering::Relaxed);
    }
    form.qr_scanning = false;
    form.qr_preview = None;
    form.qr_scan_id = form.qr_scan_id.wrapping_add(1);
}

fn populate_add_form_from_new_item(form: &mut AddForm, item: NewItem, cx: &mut Context<RootView>) {
    form.entry_type = item.entry_type;
    form.period = item.period;
    form.digits = item.digits;
    form.algorithm = item.algorithm;
    form.show_advanced = true;
    form.error = None;
    form.issuer
        .update(cx, |input, cx| input.set_text(item.issuer.clone(), cx));
    form.name
        .update(cx, |input, cx| input.set_text(item.name.clone(), cx));
    form.secret
        .update(cx, |input, cx| input.set_text(item.secret.clone(), cx));
    form.note
        .update(cx, |input, cx| input.set_text(item.note.clone(), cx));
}

#[derive(Clone, Copy)]
enum MoveDirection {
    Up,
    Down,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct TokenDragInfo {
    id: String,
    display_name: String,
}

struct TokenDragPreview {
    display_name: String,
    position: gpui::Point<gpui::Pixels>,
    theme: Theme,
}

impl TokenDragPreview {
    fn new(display_name: String, position: gpui::Point<gpui::Pixels>, theme: Theme) -> Self {
        Self {
            display_name,
            position,
            theme,
        }
    }
}

impl Render for TokenDragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .pl(self.position.x - px(150.0))
            .pt(self.position.y - px(32.0))
            .child(
                div()
                    .w(px(300.0))
                    .min_h(px(64.0))
                    .rounded_md()
                    .bg(self.theme.panel)
                    .border_1()
                    .border_color(self.theme.accent)
                    .px_3()
                    .py_2()
                    .flex()
                    .items_center()
                    .text_color(self.theme.text)
                    .child(self.display_name.clone()),
            )
    }
}

fn ordered_ids_after_move(
    ordered_ids: &[String],
    moved_id: &str,
    direction: MoveDirection,
) -> Option<Vec<String>> {
    let from = ordered_ids.iter().position(|id| id == moved_id)?;
    let to = match direction {
        MoveDirection::Up if from > 0 => from - 1,
        MoveDirection::Down if from + 1 < ordered_ids.len() => from + 1,
        _ => return None,
    };
    Some(reordered_ids(ordered_ids, from, to))
}

fn ordered_ids_after_drag_drop(
    ordered_ids: &[String],
    dragged_id: &str,
    target_id: &str,
) -> Option<Vec<String>> {
    if dragged_id == target_id {
        return None;
    }
    let from = ordered_ids.iter().position(|id| id == dragged_id)?;
    let to = ordered_ids.iter().position(|id| id == target_id)?;
    Some(reordered_ids(ordered_ids, from, to))
}

fn reordered_ids(ordered_ids: &[String], from: usize, to: usize) -> Vec<String> {
    let mut next = ordered_ids.to_vec();
    let moved = next.remove(from);
    next.insert(to, moved);
    next
}

fn token_drag_autoscroll_delta(
    pointer_y: gpui::Pixels,
    bounds: Bounds<gpui::Pixels>,
) -> gpui::Pixels {
    let edge = px(TOKEN_DRAG_AUTOSCROLL_EDGE);
    let step = px(TOKEN_DRAG_AUTOSCROLL_STEP);

    if pointer_y < bounds.top() + edge {
        step
    } else if pointer_y > bounds.bottom() - edge {
        -step
    } else {
        px(0.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum ProtonAuthStatus {
    SignedOut,
    Busy { message: String },
    AwaitingSecondFactor { username: String },
    Authenticated { username: String },
    Error { message: String },
}

impl ProtonAuthStatus {
    #[cfg(test)]
    fn badge_label(&self) -> &'static str {
        match self {
            Self::SignedOut => "Not signed in",
            Self::Busy { .. } => "Working",
            Self::AwaitingSecondFactor { .. } => "2FA required",
            Self::Authenticated { .. } => "Connected",
            Self::Error { .. } => "Auth error",
        }
    }
}

fn proton_auth_status_badge_label(status: &ProtonAuthStatus, i18n: &I18n) -> String {
    match status {
        ProtonAuthStatus::SignedOut => i18n.text("status-not-signed-in"),
        ProtonAuthStatus::Busy { .. } => i18n.text("status-working"),
        ProtonAuthStatus::AwaitingSecondFactor { .. } => i18n.text("status-2fa-required"),
        ProtonAuthStatus::Authenticated { .. } => i18n.text("status-connected"),
        ProtonAuthStatus::Error { .. } => i18n.text("status-auth-error"),
    }
}

fn proton_sync_toggle_checked(status: &ProtonAuthStatus, has_session: bool) -> bool {
    match status {
        ProtonAuthStatus::SignedOut => false,
        ProtonAuthStatus::Error { .. } => has_session,
        ProtonAuthStatus::Busy { .. }
        | ProtonAuthStatus::AwaitingSecondFactor { .. }
        | ProtonAuthStatus::Authenticated { .. } => true,
    }
}

fn proton_sync_toggle_loading(status: &ProtonAuthStatus, sync_in_progress: bool) -> bool {
    sync_in_progress || matches!(status, ProtonAuthStatus::Busy { .. })
}

fn proton_sync_now_visible(
    status: &ProtonAuthStatus,
    has_session: bool,
    sync_in_progress: bool,
) -> bool {
    has_session
        && !sync_in_progress
        && matches!(
            status,
            ProtonAuthStatus::Authenticated { .. } | ProtonAuthStatus::Error { .. }
        )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AutoProtonSyncAction {
    Skip,
    Start,
    Queue,
}

fn auto_proton_sync_action(
    has_session: bool,
    service_ready: bool,
    sync_in_progress: bool,
) -> AutoProtonSyncAction {
    if !has_session || !service_ready {
        AutoProtonSyncAction::Skip
    } else if sync_in_progress {
        AutoProtonSyncAction::Queue
    } else {
        AutoProtonSyncAction::Start
    }
}

enum ProtonSecondFactorTaskResult {
    Ready(ProtonAPISession),
    Failed {
        pending: PendingSecondFactorSession,
        username: String,
        message: String,
    },
}

#[derive(Debug)]
enum ProtonSyncTaskError {
    Sync(AppError),
    Task(String),
}

impl ProtonSyncTaskError {
    fn requires_reauthentication(&self) -> bool {
        matches!(
            self,
            Self::Sync(error) if error.requires_proton_reauthentication()
        )
    }
}

impl std::fmt::Display for ProtonSyncTaskError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sync(error) => error.fmt(formatter),
            Self::Task(message) => formatter.write_str(message),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct ProtonSyncDisableReport {
    final_sync_attempted: bool,
    final_sync_completed: bool,
    remote_sign_out_completed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct UiSettings {
    theme_mode: ThemeMode,
    hide_codes: bool,
    privacy_hide_inactive: bool,
    digit_style: DigitStyle,
    animate_codes: bool,
    language: LanguagePreference,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Automatic,
            hide_codes: false,
            privacy_hide_inactive: true,
            digit_style: DigitStyle::Plain,
            animate_codes: false,
            language: LanguagePreference::System,
        }
    }
}

fn bool_setting_value(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn bool_from_setting(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Some(true),
        "false" | "0" | "no" => Some(false),
        _ => None,
    }
}

fn algorithm_label(algorithm: OtpAlgorithm) -> &'static str {
    match algorithm {
        OtpAlgorithm::Sha1 => "SHA1",
        OtpAlgorithm::Sha256 => "SHA256",
        OtpAlgorithm::Sha512 => "SHA512",
    }
}

fn digit_label(digits: u8, i18n: &I18n) -> String {
    match digits {
        6 => "6".to_string(),
        7 => "7".to_string(),
        8 => "8".to_string(),
        _ => i18n.text("option-custom"),
    }
}

fn period_label(period: u16, i18n: &I18n) -> String {
    match period {
        30 => i18n.text("option-30-seconds"),
        60 => i18n.text("option-60-seconds"),
        _ => i18n.text("option-custom"),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReadyTab {
    Tokens,
    Settings,
}

impl ReadyTab {
    fn label(self) -> &'static str {
        match self {
            Self::Tokens => "Tokens",
            Self::Settings => "Settings",
        }
    }
}

struct RootView {
    runtime: Arc<Runtime>,
    service: UiService,
    proton_session_service: ProtonSessionService<AppSecretStore>,
    proton_session: Option<ProtonAPISession>,
    proton_pending_second_factor: Option<PendingSecondFactorSession>,
    proton_auth_status: ProtonAuthStatus,
    proton_auth_feedback: Option<String>,
    proton_sync_in_progress: bool,
    proton_sync_queued: bool,
    proton_key_unlock_required: bool,
    loaded_items: Vec<AuthenticatorItem>,
    state: AuthenticatorAppState,
    notification_lifetime: NotificationLifetime,
    last_pushed_notification: Option<String>,
    theme: Theme,
    theme_mode: ThemeMode,
    language: LanguagePreference,
    i18n: I18n,
    language_select: Option<Entity<SelectState<Vec<LanguageSelectItem>>>>,
    _language_select_subscription: Option<Subscription>,
    theme_mode_select: Option<Entity<SelectState<Vec<ThemeModeSelectItem>>>>,
    _theme_mode_select_subscription: Option<Subscription>,
    digit_style_select: Option<Entity<SelectState<Vec<DigitStyleSelectItem>>>>,
    _digit_style_select_subscription: Option<Subscription>,
    available_font_names: Vec<String>,
    system_appearance: WindowAppearance,
    search_input: Entity<TextInput>,
    _search_subscription: Subscription,
    _appearance_subscription: Option<Subscription>,
    _activation_subscription: Option<Subscription>,
    settings_scroll_handle: ScrollHandle,
    token_grid_scroll_handle: ScrollHandle,
    proton_username: Entity<TextInput>,
    proton_password: Entity<TextInput>,
    proton_second_factor_code: Entity<TextInput>,
    proton_key_password: Entity<TextInput>,
    unlock_password: Entity<TextInput>,
    unlock_password_visible: bool,
    lock_password: Entity<TextInput>,
    lock_password_confirmation: Entity<TextInput>,
    import_source: ImportSource,
    import_modal_step: ImportModalStep,
    import_pending_paths: Vec<PathBuf>,
    import_feedback: Option<String>,
    import_password: Entity<TextInput>,
    import_password_visible: bool,
    import_camera_scanning: bool,
    import_camera_scan_id: u64,
    import_camera_cancel: Option<Arc<AtomicBool>>,
    import_camera_preview: Option<Arc<Image>>,
    export_password: Entity<TextInput>,
    export_password_confirmation: Entity<TextInput>,
    export_passwords_visible: bool,
    backup_password: Entity<TextInput>,
    backup_password_confirmation: Entity<TextInput>,
    backup_directory: Option<PathBuf>,
    last_backup_epoch: Option<i64>,
    storage_key_source: Option<StorageKeySource>,
    biometric_unlock_enabled: bool,
    biometric_unlock_busy: bool,
    autofocused_password_prompt: Option<PasswordPromptFocusTarget>,
    add_form: Option<AddForm>,
    pending_delete: Option<String>,
    pending_reset: bool,
    active_component_dialog: Option<ComponentDialogRequest>,
    ready_tab: ReadyTab,
    selected_item_id: Option<String>,
    sync_modal_open: bool,
    import_modal_open: bool,
    export_modal_open: bool,
    backup_modal_open: bool,
    lock_modal_open: bool,
    window_active: bool,
    hide_codes: bool,
    privacy_hide_inactive: bool,
    digit_style: DigitStyle,
    animate_codes: bool,
}

impl RootView {
    fn new(
        runtime: Arc<Runtime>,
        service: UiService,
        system_appearance: WindowAppearance,
        cx: &mut Context<Self>,
    ) -> Self {
        let ui_settings = load_ui_settings(&runtime, &service);
        let i18n = I18n::new(ui_settings.language);
        let available_font_names = cx.text_system().all_font_names();
        let search_input = cx.new(|cx| TextInput::new(i18n.text("search-placeholder"), cx));
        let search_subscription = cx.observe(&search_input, |this, input, cx| {
            let query = input.read(cx).text();
            if this.state.search_query != query {
                this.state.search_query = query;
                this.reload_current_items_with(None);
                cx.notify();
            }
        });
        let proton_username =
            cx.new(|cx| TextInput::new(i18n.text("proton-username-placeholder"), cx));
        let proton_password =
            cx.new(|cx| TextInput::new_secure(i18n.text("proton-password-placeholder"), cx));
        let proton_second_factor_code =
            cx.new(|cx| TextInput::new(i18n.text("proton-2fa-placeholder"), cx));
        let proton_key_password =
            cx.new(|cx| TextInput::new_secure(i18n.text("proton-key-password-placeholder"), cx));
        let unlock_password =
            cx.new(|cx| TextInput::new_secure(i18n.text("password-placeholder"), cx));
        let lock_password =
            cx.new(|cx| TextInput::new_secure(i18n.text("new-password-placeholder"), cx));
        let lock_password_confirmation =
            cx.new(|cx| TextInput::new_secure(i18n.text("confirm-new-password-placeholder"), cx));
        let import_password =
            cx.new(|cx| TextInput::new_secure(i18n.text("import-password-placeholder"), cx));
        let export_password =
            cx.new(|cx| TextInput::new_secure(i18n.text("export-password-placeholder"), cx));
        let export_password_confirmation = cx
            .new(|cx| TextInput::new_secure(i18n.text("confirm-export-password-placeholder"), cx));
        let backup_password =
            cx.new(|cx| TextInput::new_secure(i18n.text("backup-password-placeholder"), cx));
        let backup_password_confirmation = cx
            .new(|cx| TextInput::new_secure(i18n.text("confirm-backup-password-placeholder"), cx));
        let backup_directory = service
            .as_ref()
            .ok()
            .filter(|service| service.is_ready())
            .and_then(|service| {
                runtime
                    .block_on(service.configured_backup_directory())
                    .ok()
                    .flatten()
            });
        let last_backup_epoch = load_last_backup_epoch(&runtime, &service);
        let storage_key_source = load_storage_key_source(&runtime, &service);
        let biometric_unlock_enabled = load_biometric_unlock_enabled(&runtime, &service);
        let initial_theme = Theme::for_mode(ui_settings.theme_mode, system_appearance);
        apply_component_theme(initial_theme, ui_settings.theme_mode, system_appearance, cx);
        let initial_input_theme = text_input_theme(initial_theme);
        for input in [
            search_input.clone(),
            proton_username.clone(),
            proton_password.clone(),
            proton_second_factor_code.clone(),
            proton_key_password.clone(),
            unlock_password.clone(),
            lock_password.clone(),
            lock_password_confirmation.clone(),
            import_password.clone(),
            export_password.clone(),
            export_password_confirmation.clone(),
            backup_password.clone(),
            backup_password_confirmation.clone(),
        ] {
            input.update(cx, |input, cx| input.set_theme(initial_input_theme, cx));
        }
        let proton_session_service = ProtonSessionService::new(app_secret_store());
        let (proton_session, proton_auth_status, startup_notification) =
            match runtime.block_on(async { proton_session_service.restore_saved_session() }) {
                Ok(Some(session)) => {
                    let username = session.username.clone();
                    (
                        Some(session),
                        ProtonAuthStatus::Authenticated { username },
                        String::new(),
                    )
                }
                Ok(None) => (None, ProtonAuthStatus::SignedOut, String::new()),
                Err(err) => {
                    tracing::warn!("Proton session restore failed: {err}");
                    let message = i18n.text("notification-proton-session-restore-failed");
                    (
                        None,
                        ProtonAuthStatus::Error {
                            message: message.clone(),
                        },
                        message,
                    )
                }
            };
        let mut this = Self {
            runtime,
            service,
            proton_session_service,
            proton_session,
            proton_pending_second_factor: None,
            proton_auth_status,
            proton_auth_feedback: None,
            proton_sync_in_progress: false,
            proton_sync_queued: false,
            proton_key_unlock_required: false,
            loaded_items: Vec::new(),
            state: AuthenticatorAppState::new(AppStatus::Launching),
            notification_lifetime: NotificationLifetime::default(),
            last_pushed_notification: None,
            theme: initial_theme,
            theme_mode: ui_settings.theme_mode,
            language: ui_settings.language,
            i18n,
            language_select: None,
            _language_select_subscription: None,
            theme_mode_select: None,
            _theme_mode_select_subscription: None,
            digit_style_select: None,
            _digit_style_select_subscription: None,
            available_font_names,
            system_appearance,
            search_input,
            _search_subscription: search_subscription,
            _appearance_subscription: None,
            _activation_subscription: None,
            settings_scroll_handle: ScrollHandle::new(),
            token_grid_scroll_handle: ScrollHandle::new(),
            proton_username,
            proton_password,
            proton_second_factor_code,
            proton_key_password,
            unlock_password,
            unlock_password_visible: false,
            lock_password,
            lock_password_confirmation,
            import_source: ImportSource::ProtonAuthenticator,
            import_modal_step: ImportModalStep::SourcePicker,
            import_pending_paths: Vec::new(),
            import_feedback: None,
            import_password,
            import_password_visible: false,
            import_camera_scanning: false,
            import_camera_scan_id: 0,
            import_camera_cancel: None,
            import_camera_preview: None,
            export_password,
            export_password_confirmation,
            export_passwords_visible: false,
            backup_password,
            backup_password_confirmation,
            backup_directory,
            last_backup_epoch,
            storage_key_source,
            biometric_unlock_enabled,
            biometric_unlock_busy: false,
            autofocused_password_prompt: None,
            add_form: None,
            pending_delete: None,
            pending_reset: false,
            active_component_dialog: None,
            ready_tab: ReadyTab::Tokens,
            selected_item_id: None,
            sync_modal_open: false,
            import_modal_open: false,
            export_modal_open: false,
            backup_modal_open: false,
            lock_modal_open: false,
            window_active: true,
            hide_codes: ui_settings.hide_codes,
            privacy_hide_inactive: ui_settings.privacy_hide_inactive,
            digit_style: ui_settings.digit_style,
            animate_codes: ui_settings.animate_codes,
        };
        if startup_notification.is_empty() {
            this.reload_current_items_with(None);
        } else {
            this.reload_current_items(startup_notification);
        }
        this
    }

    fn observe_window_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._appearance_subscription =
            Some(cx.observe_window_appearance(window, |this, window, cx| {
                this.system_appearance = window.appearance();
                this.theme = Theme::for_mode(this.theme_mode, this.system_appearance);
                apply_component_theme(this.theme, this.theme_mode, this.system_appearance, cx);
                this.apply_text_input_theme(cx);
                cx.notify();
            }));
    }

    fn observe_window_activation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.window_active = window.is_window_active();
        self._activation_subscription =
            Some(cx.observe_window_activation(window, |this, window, cx| {
                let active = window.is_window_active();
                if this.window_active != active {
                    this.window_active = active;
                    cx.notify();
                }
            }));
    }

    fn apply_text_input_theme(&self, cx: &mut Context<Self>) {
        let input_theme = text_input_theme(self.theme);
        for input in self.all_text_fields() {
            input.update(cx, |input, cx| input.set_theme(input_theme, cx));
        }
    }

    fn apply_localized_placeholders(&self, cx: &mut Context<Self>) {
        self.search_input.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("search-placeholder"), cx)
        });
        self.proton_username.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("proton-username-placeholder"), cx)
        });
        self.proton_password.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("proton-password-placeholder"), cx)
        });
        self.proton_second_factor_code.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("proton-2fa-placeholder"), cx)
        });
        self.proton_key_password.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("proton-key-password-placeholder"), cx)
        });
        self.unlock_password.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("password-placeholder"), cx)
        });
        self.lock_password.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("new-password-placeholder"), cx)
        });
        self.lock_password_confirmation.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("confirm-new-password-placeholder"), cx)
        });
        self.import_password.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("import-password-placeholder"), cx)
        });
        self.export_password.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("export-password-placeholder"), cx)
        });
        self.export_password_confirmation.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("confirm-export-password-placeholder"), cx)
        });
        self.backup_password.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("backup-password-placeholder"), cx)
        });
        self.backup_password_confirmation.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.text("confirm-backup-password-placeholder"), cx)
        });
        if let Some(form) = self.add_form.as_ref() {
            form.issuer.update(cx, |input, cx| {
                input.set_placeholder(self.i18n.text("issuer-placeholder"), cx)
            });
            form.name.update(cx, |input, cx| {
                input.set_placeholder(self.i18n.text("title-account-placeholder"), cx)
            });
            form.secret.update(cx, |input, cx| {
                input.set_placeholder(self.i18n.text("secret-key-placeholder"), cx)
            });
            form.qr_uri.update(cx, |input, cx| {
                input.set_placeholder(self.i18n.text("authenticator-uri-placeholder"), cx)
            });
            form.note.update(cx, |input, cx| {
                input.set_placeholder(self.i18n.text("note-placeholder"), cx)
            });
        }
    }

    fn set_language_preference(&mut self, language: LanguagePreference, cx: &mut Context<Self>) {
        if self.language == language {
            cx.notify();
            return;
        }
        self.language = language;
        self.i18n = I18n::new(language);
        self.persist_ui_setting(SETTING_LANGUAGE, language.as_setting());
        self.apply_localized_placeholders(cx);
        self.state.notification = Some(self.i18n.text("language-change-applied"));
        self.notification_lifetime = NotificationLifetime::default();
        cx.notify();
    }

    fn language_select_state(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<SelectState<Vec<LanguageSelectItem>>> {
        if self.language_select.is_none() {
            let items = language_select_items(&self.i18n);
            let selected_index = language_select_index(self.language);
            let state =
                cx.new(|cx| SelectState::new(items, selected_index, window, cx).searchable(false));
            self._language_select_subscription = Some(cx.subscribe(
                &state,
                |this, _state, event: &SelectEvent<Vec<LanguageSelectItem>>, cx| {
                    let SelectEvent::Confirm(Some(language)) = event else {
                        return;
                    };
                    this.set_language_preference(*language, cx);
                },
            ));
            self.language_select = Some(state);
        }

        let state = self
            .language_select
            .as_ref()
            .expect("language select is initialized")
            .clone();
        let items = language_select_items(&self.i18n);
        let selected_index = language_select_index(self.language);
        state.update(cx, |state, cx| {
            state.set_items(items, window, cx);
            state.set_selected_index(selected_index, window, cx);
        });
        state
    }

    fn theme_mode_select_state(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<SelectState<Vec<ThemeModeSelectItem>>> {
        if self.theme_mode_select.is_none() {
            let items = theme_mode_select_items(&self.i18n);
            let selected_index = theme_mode_select_index(self.theme_mode);
            let state =
                cx.new(|cx| SelectState::new(items, selected_index, window, cx).searchable(false));
            self._theme_mode_select_subscription = Some(cx.subscribe(
                &state,
                |this, _state, event: &SelectEvent<Vec<ThemeModeSelectItem>>, cx| {
                    let SelectEvent::Confirm(Some(mode)) = event else {
                        return;
                    };
                    this.set_theme_mode_value(*mode, cx);
                },
            ));
            self.theme_mode_select = Some(state);
        }

        let state = self
            .theme_mode_select
            .as_ref()
            .expect("theme mode select is initialized")
            .clone();
        let items = theme_mode_select_items(&self.i18n);
        let selected_index = theme_mode_select_index(self.theme_mode);
        state.update(cx, |state, cx| {
            state.set_items(items, window, cx);
            state.set_selected_index(selected_index, window, cx);
        });
        state
    }

    fn digit_style_select_state(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<SelectState<Vec<DigitStyleSelectItem>>> {
        if self.digit_style_select.is_none() {
            let items = digit_style_select_items(&self.i18n);
            let selected_index = digit_style_select_index(self.digit_style);
            let state =
                cx.new(|cx| SelectState::new(items, selected_index, window, cx).searchable(false));
            self._digit_style_select_subscription = Some(cx.subscribe(
                &state,
                |this, _state, event: &SelectEvent<Vec<DigitStyleSelectItem>>, cx| {
                    let SelectEvent::Confirm(Some(style)) = event else {
                        return;
                    };
                    this.set_digit_style_value(*style, cx);
                },
            ));
            self.digit_style_select = Some(state);
        }

        let state = self
            .digit_style_select
            .as_ref()
            .expect("digit style select is initialized")
            .clone();
        let items = digit_style_select_items(&self.i18n);
        let selected_index = digit_style_select_index(self.digit_style);
        state.update(cx, |state, cx| {
            state.set_items(items, window, cx);
            state.set_selected_index(selected_index, window, cx);
        });
        state
    }

    fn refresh_security_state(&mut self) {
        self.storage_key_source = load_storage_key_source(&self.runtime, &self.service);
        self.biometric_unlock_enabled = load_biometric_unlock_enabled(&self.runtime, &self.service);
    }

    fn refresh_backup_state(&mut self) {
        self.backup_directory = self
            .service
            .as_ref()
            .ok()
            .filter(|service| service.is_ready())
            .and_then(|service| {
                self.runtime
                    .block_on(service.configured_backup_directory())
                    .ok()
                    .flatten()
            });
        self.last_backup_epoch = load_last_backup_epoch(&self.runtime, &self.service);
    }

    fn all_text_fields(&self) -> Vec<Entity<TextInput>> {
        let mut fields = vec![
            self.search_input.clone(),
            self.proton_username.clone(),
            self.proton_password.clone(),
            self.proton_second_factor_code.clone(),
            self.proton_key_password.clone(),
            self.unlock_password.clone(),
            self.lock_password.clone(),
            self.lock_password_confirmation.clone(),
            self.import_password.clone(),
            self.export_password.clone(),
            self.export_password_confirmation.clone(),
            self.backup_password.clone(),
            self.backup_password_confirmation.clone(),
        ];
        if let Some(form) = self.add_form.as_ref() {
            fields.extend([
                form.name.clone(),
                form.secret.clone(),
                form.qr_uri.clone(),
                form.issuer.clone(),
                form.note.clone(),
            ]);
        }
        fields
    }

    fn start_ticker(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |view: WeakEntity<RootView>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if view
                    .update(cx, |view, cx| {
                        view.refresh_codes(None);
                        view.advance_notification_lifetime();
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn start_initial_proton_sync(&mut self, cx: &mut Context<Self>) {
        self.request_automatic_proton_sync(
            Some(self.i18n.text("notification-proton-sync-started")),
            cx,
        );
    }

    fn reload_current_items(&mut self, notification: String) {
        self.reload_current_items_with(Some(notification));
    }

    fn reload_current_items_with(&mut self, notification: Option<String>) {
        let query = self.state.search_query.clone();
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                let items = if query.trim().is_empty() {
                    self.runtime.block_on(service.list_items())
                } else {
                    self.runtime.block_on(service.search_items(&query))
                };
                match items {
                    Ok(items) => {
                        self.loaded_items = items;
                        self.refresh_codes(notification);
                    }
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                    }
                }
            }
            Ok(service) => {
                self.state = AuthenticatorAppState::new(AppStatus::from(service.startup_status()))
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
    }

    fn advance_notification_lifetime(&mut self) {
        self.notification_lifetime
            .advance(&mut self.state.notification);
    }

    fn sync_notification_layer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.last_pushed_notification == self.state.notification {
            return;
        }

        window.clear_notifications(cx);
        if let Some(message) = self.state.notification.clone() {
            window.push_notification(
                Notification::info(message)
                    .id::<BaryonNotification>()
                    .autohide(false),
                cx,
            );
        }
        self.last_pushed_notification = self.state.notification.clone();
    }

    fn sync_component_dialog_layer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let desired = self
            .pending_delete
            .clone()
            .map(ComponentDialogRequest::Delete)
            .or_else(|| {
                self.pending_reset
                    .then_some(ComponentDialogRequest::ResetLocalData)
            });

        if self.active_component_dialog == desired {
            return;
        }

        if self.active_component_dialog.is_some() && window.has_active_dialog(cx) {
            window.close_all_dialogs(cx);
        }

        self.active_component_dialog = desired.clone();

        let Some(dialog) = desired else {
            return;
        };

        let root = cx.entity();
        match dialog {
            ComponentDialogRequest::Delete(id) => {
                let display_name = self
                    .state
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .map(|item| item_display_name(&item.issuer, &item.name))
                    .unwrap_or_else(|| "code".to_string());
                let title = SharedString::from(self.i18n.text_with_str(
                    "delete-title",
                    "name",
                    &display_name,
                ));
                let warning = SharedString::from(self.i18n.text("delete-warning"));
                let cancel_label = SharedString::from(self.i18n.text("action-cancel"));
                let confirm_label = SharedString::from(self.i18n.text("action-confirm"));

                window.open_alert_dialog(cx, move |dialog, _, _| {
                    let cancel_root = root.clone();
                    let ok_root = root.clone();
                    let close_root = root.clone();
                    let confirm_id = id.clone();

                    dialog
                        .width(px(460.0))
                        .title(title.clone())
                        .description(
                            div()
                                .text_size(px(14.0))
                                .line_height(px(20.0))
                                .whitespace_normal()
                                .child(warning.clone()),
                        )
                        .button_props(
                            DialogButtonProps::default()
                                .show_cancel(true)
                                .cancel_text(cancel_label.clone())
                                .ok_text(confirm_label.clone())
                                .ok_variant(ButtonVariant::Danger),
                        )
                        .on_cancel(move |_, _, cx| {
                            cancel_root.update(cx, |this, cx| {
                                this.pending_delete = None;
                                this.active_component_dialog = None;
                                cx.notify();
                            });
                            true
                        })
                        .on_ok(move |_, _, cx| {
                            let confirm_id = confirm_id.clone();
                            ok_root.update(cx, |this, cx| {
                                this.active_component_dialog = None;
                                this.confirm_delete(confirm_id, cx);
                            });
                            true
                        })
                        .on_close(move |_, _, cx| {
                            close_root.update(cx, |this, cx| {
                                this.pending_delete = None;
                                this.active_component_dialog = None;
                                cx.notify();
                            });
                        })
                });
            }
            ComponentDialogRequest::ResetLocalData => {
                let title = SharedString::from(self.i18n.text("reset-title"));
                let warning = SharedString::from(self.i18n.text("reset-warning"));
                let danger_warning = SharedString::from(self.i18n.text("reset-danger-warning"));
                let cancel_label = SharedString::from(self.i18n.text("action-cancel"));
                let confirm_label = SharedString::from(self.i18n.text("action-confirm-reset"));
                let danger_color = self.theme.danger;

                window.open_alert_dialog(cx, move |dialog, _, _| {
                    let cancel_root = root.clone();
                    let ok_root = root.clone();
                    let close_root = root.clone();

                    dialog
                        .width(px(520.0))
                        .title(title.clone())
                        .description(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .text_size(px(14.0))
                                .line_height(px(20.0))
                                .whitespace_normal()
                                .child(warning.clone())
                                .child(
                                    div().text_color(danger_color).child(danger_warning.clone()),
                                ),
                        )
                        .button_props(
                            DialogButtonProps::default()
                                .show_cancel(true)
                                .cancel_text(cancel_label.clone())
                                .ok_text(confirm_label.clone())
                                .ok_variant(ButtonVariant::Danger),
                        )
                        .on_cancel(move |_, _, cx| {
                            cancel_root.update(cx, |this, cx| {
                                this.pending_reset = false;
                                this.active_component_dialog = None;
                                cx.notify();
                            });
                            true
                        })
                        .on_ok(move |_, _, cx| {
                            ok_root.update(cx, |this, cx| {
                                this.active_component_dialog = None;
                                this.confirm_local_reset_value(cx);
                            });
                            true
                        })
                        .on_close(move |_, _, cx| {
                            close_root.update(cx, |this, cx| {
                                this.pending_reset = false;
                                this.active_component_dialog = None;
                                cx.notify();
                            });
                        })
                });
            }
        }
    }

    fn persist_ui_setting(&mut self, key: &'static str, value: &str) {
        let Ok(service) = self.service.as_ref() else {
            return;
        };
        if let Err(err) = self.runtime.block_on(service.put_setting(key, value)) {
            self.state.notification = Some(self.i18n.text_with_str(
                "notification-failed-save-setting",
                "error",
                &err.to_string(),
            ));
            self.notification_lifetime = NotificationLifetime::default();
        }
    }

    fn reload_after_local_change(&mut self, notification: String) {
        let notification = self.backup_notification(notification);
        self.reload_current_items(notification);
    }

    fn reload_after_syncable_local_change(&mut self, notification: String, cx: &mut Context<Self>) {
        self.reload_after_local_change(notification);
        self.request_automatic_proton_sync(None, cx);
    }

    fn backup_notification(&mut self, notification: String) -> String {
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                match self.runtime.block_on(service.run_configured_backup()) {
                    Ok(Some(summary)) => {
                        if summary.pruned.is_empty() {
                            self.i18n.text_with_str(
                                "notification-backup-updated",
                                "message",
                                &notification,
                            )
                        } else {
                            self.i18n.text_with_two_str(
                                "notification-backup-updated-pruned",
                                "message",
                                &notification,
                                "count",
                                &summary.pruned.len().to_string(),
                            )
                        }
                    }
                    Ok(None) => notification,
                    Err(err) => self.i18n.text_with_two_str(
                        "notification-backup-failed",
                        "message",
                        &notification,
                        "error",
                        &err.to_string(),
                    ),
                }
            }
            _ => notification,
        }
    }

    fn refresh_codes(&mut self, notification: Option<String>) {
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                match service.generate_codes_for_items(&self.loaded_items, unix_now()) {
                    Ok(codes) => {
                        let mut state = AuthenticatorAppState::from_items(
                            AppStatus::Ready,
                            &self.loaded_items,
                            &codes,
                            notification.or_else(|| self.state.notification.clone()),
                        );
                        state.search_query.clone_from(&self.state.search_query);
                        self.state = state;
                        self.ensure_selected_token();
                    }
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                    }
                }
            }
            Ok(service) => {
                self.state = AuthenticatorAppState::new(AppStatus::from(service.startup_status()))
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
    }

    fn accept_fallback(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.service.as_mut() {
            Ok(service) => match self.runtime.block_on(service.accept_fallback_storage()) {
                Ok(()) => {
                    self.reload_current_items(self.i18n.text("notification-fallback-accepted"));
                    self.request_automatic_proton_sync(
                        Some(self.i18n.text("notification-proton-sync-started")),
                        cx,
                    );
                }
                Err(err) => {
                    self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                }
            },
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn clear_search(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.search_input
            .update(cx, |input, cx| input.set_text("", cx));
        cx.notify();
    }

    fn open_add_form(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_add_form(cx);
    }

    fn select_tokens(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ready_tab = ReadyTab::Tokens;
        cx.notify();
    }

    fn select_settings(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ready_tab = ReadyTab::Settings;
        cx.notify();
    }

    fn open_sync_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_modal_open = true;
        cx.notify();
    }

    fn close_sync_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_modal_open = false;
        cx.notify();
    }

    fn open_how_to_use(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.open_url(BARYON_PROJECT_URL);
        self.state.notification = Some(self.i18n.text("notification-opened-project-page"));
        cx.notify();
    }

    fn open_report_issue(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.open_url(BARYON_ISSUES_URL);
        self.state.notification = Some(self.i18n.text("notification-opened-issue-tracker"));
        cx.notify();
    }

    fn open_proton_signup(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.open_url(PROTON_SIGNUP_URL);
        self.state.notification = Some(self.i18n.text("notification-opened-proton-signup"));
        cx.notify();
    }

    fn open_logs_folder(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match log_dir() {
            Ok(path) => {
                tracing::info!(path = %path.display(), "opening log folder requested");
                open_log_folder(path.clone());
                self.state.notification = Some(self.i18n.text_with_str(
                    "notification-opened-log-folder",
                    "path",
                    &path.display().to_string(),
                ));
            }
            Err(err) => {
                tracing::warn!(error = %err, "could not resolve log folder");
                self.state.notification = Some(self.i18n.text_with_str(
                    "notification-open-log-folder-failed",
                    "error",
                    &err.to_string(),
                ));
            }
        }
        cx.notify();
    }

    fn open_import_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.import_modal_open = true;
        self.import_modal_step = ImportModalStep::SourcePicker;
        self.import_feedback = None;
        self.import_pending_paths.clear();
        self.import_password
            .update(cx, |input, cx| input.set_text("", cx));
        self.set_import_password_visible(false, cx);
        self.cancel_import_camera_scan();
        cx.notify();
    }

    fn select_import_source(&mut self, source: ImportSource, cx: &mut Context<Self>) {
        self.import_source = source;
        self.import_modal_step = ImportModalStep::Instructions;
        self.import_feedback = None;
        self.import_pending_paths.clear();
        self.import_password
            .update(cx, |input, cx| input.set_text("", cx));
        self.set_import_password_visible(false, cx);
        self.cancel_import_camera_scan();
        cx.notify();
    }

    fn close_import_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        tracing::debug!(
            camera_scanning = self.import_camera_scanning,
            "closing import modal"
        );
        self.import_modal_open = false;
        self.import_modal_step = ImportModalStep::SourcePicker;
        self.import_feedback = None;
        self.import_pending_paths.clear();
        self.import_password
            .update(cx, |input, cx| input.set_text("", cx));
        self.set_import_password_visible(false, cx);
        self.cancel_import_camera_scan();
        cx.notify();
    }

    fn cancel_import_camera_scan_from_ui(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.import_camera_scanning {
            tracing::debug!("cancelling camera QR scan from import modal");
            self.cancel_import_camera_scan();
            self.import_feedback = Some(self.i18n.text("notification-camera-scan-cancelled"));
            self.state.notification = Some(self.i18n.text("notification-camera-scan-cancelled"));
            self.notification_lifetime = NotificationLifetime::default();
        }
        cx.notify();
    }

    fn open_export_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.export_modal_open = true;
        self.set_export_passwords_visible(false, cx);
        cx.notify();
    }

    fn close_export_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.export_modal_open = false;
        self.export_password
            .update(cx, |input, cx| input.set_text("", cx));
        self.export_password_confirmation
            .update(cx, |input, cx| input.set_text("", cx));
        self.set_export_passwords_visible(false, cx);
        cx.notify();
    }

    fn set_unlock_password_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.unlock_password_visible = visible;
        self.unlock_password
            .update(cx, |input, cx| input.set_secure_visible(visible, cx));
    }

    fn toggle_unlock_password_visibility(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_unlock_password_visible(!self.unlock_password_visible, cx);
        cx.notify();
    }

    fn set_import_password_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.import_password_visible = visible;
        self.import_password
            .update(cx, |input, cx| input.set_secure_visible(visible, cx));
    }

    fn cancel_import_camera_scan(&mut self) {
        if let Some(cancelled) = self.import_camera_cancel.take() {
            cancelled.store(true, Ordering::Relaxed);
        }
        self.import_camera_scanning = false;
        self.import_camera_preview = None;
        self.import_camera_scan_id = self.import_camera_scan_id.wrapping_add(1);
    }

    fn cancel_add_qr_scan(&mut self) {
        if let Some(form) = self.add_form.as_mut() {
            cancel_add_form_qr_scan(form);
        }
    }

    fn toggle_import_password_visibility(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_import_password_visible(!self.import_password_visible, cx);
        cx.notify();
    }

    fn set_export_passwords_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.export_passwords_visible = visible;
        for input in [
            self.export_password.clone(),
            self.export_password_confirmation.clone(),
        ] {
            input.update(cx, |input, cx| input.set_secure_visible(visible, cx));
        }
    }

    fn toggle_export_password_visibility(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_export_passwords_visible(!self.export_passwords_visible, cx);
        cx.notify();
    }

    fn open_backup_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.backup_modal_open = true;
        cx.notify();
    }

    fn toggle_automatic_backup(
        &mut self,
        event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.backup_directory.is_some() {
            self.disable_automatic_backup(event, window, cx);
        } else {
            self.open_backup_modal(event, window, cx);
        }
    }

    fn close_backup_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.backup_modal_open = false;
        self.backup_password
            .update(cx, |input, cx| input.set_text("", cx));
        self.backup_password_confirmation
            .update(cx, |input, cx| input.set_text("", cx));
        cx.notify();
    }

    fn open_lock_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.lock_modal_open = true;
        cx.notify();
    }

    fn close_lock_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.lock_modal_open = false;
        self.lock_password
            .update(cx, |input, cx| input.set_text("", cx));
        self.lock_password_confirmation
            .update(cx, |input, cx| input.set_text("", cx));
        cx.notify();
    }

    fn show_add_form(&mut self, cx: &mut Context<Self>) {
        self.ready_tab = ReadyTab::Tokens;
        self.cancel_add_qr_scan();
        let issuer_placeholder = self.i18n.text("issuer-placeholder");
        let name_placeholder = self.i18n.text("title-account-placeholder");
        let secret_placeholder = self.i18n.text("secret-key-placeholder");
        let uri_placeholder = self.i18n.text("authenticator-uri-placeholder");
        let note_placeholder = self.i18n.text("note-placeholder");
        self.add_form = Some(AddForm {
            editing_id: None,
            mode: AddFormMode::Manual,
            entry_type: EntryType::Totp,
            issuer: cx.new(move |cx| TextInput::new(issuer_placeholder, cx)),
            name: cx.new(move |cx| TextInput::new(name_placeholder, cx)),
            secret: cx.new(move |cx| TextInput::new(secret_placeholder, cx)),
            qr_uri: cx.new(move |cx| TextInput::new(uri_placeholder, cx)),
            note: cx.new(move |cx| TextInput::new(note_placeholder, cx)),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            show_advanced: false,
            error: None,
            qr_scanning: false,
            qr_scan_id: 0,
            qr_cancel: None,
            qr_preview: None,
            qr_status: None,
            scroll_handle: ScrollHandle::new(),
        });
        self.apply_text_input_theme(cx);
        cx.notify();
    }

    fn shortcut_new_entry(
        &mut self,
        _event: &NewEntry,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.state.status, AppStatus::Ready) {
            self.show_add_form(cx);
        }
    }

    fn shortcut_focus_search(
        &mut self,
        _event: &FocusSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ready_tab = ReadyTab::Tokens;
        self.search_input
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    fn shortcut_focus_next_field(
        &mut self,
        _event: &FocusNextField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_text_field(false, window, cx);
    }

    fn shortcut_focus_previous_field(
        &mut self,
        _event: &FocusPreviousField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_text_field(true, window, cx);
    }

    fn shortcut_submit_active_form(
        &mut self,
        _event: &SubmitActiveForm,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.sync_modal_open {
            match self.proton_auth_status {
                ProtonAuthStatus::SignedOut | ProtonAuthStatus::Error { .. } => {
                    self.submit_proton_sign_in(window, cx);
                }
                ProtonAuthStatus::AwaitingSecondFactor { .. } => {
                    self.submit_proton_second_factor(window, cx);
                }
                ProtonAuthStatus::Authenticated { .. } if self.proton_key_unlock_required => {
                    self.submit_proton_key_unlock(window, cx);
                }
                ProtonAuthStatus::Busy { .. } | ProtonAuthStatus::Authenticated { .. } => {}
            }
            return;
        }

        if self.import_modal_open && self.import_modal_step == ImportModalStep::Password {
            self.submit_import_password(cx);
            return;
        }

        if matches!(self.state.status, AppStatus::Locked) {
            self.submit_local_storage_unlock(cx);
        }
    }

    fn focus_text_field(&mut self, reverse: bool, window: &mut Window, cx: &mut Context<Self>) {
        let fields = self.active_text_fields();
        let focused = fields
            .iter()
            .position(|field| field.read(cx).focus_handle(cx).is_focused(window));
        let Some(index) = next_focus_index(fields.len(), focused, reverse) else {
            return;
        };

        fields[index].read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn active_text_fields(&self) -> Vec<Entity<TextInput>> {
        if self.pending_reset || self.pending_delete.is_some() {
            return Vec::new();
        }

        if let Some(form) = self.add_form.as_ref() {
            if form.mode == AddFormMode::ScanQr {
                return vec![form.qr_uri.clone()];
            }
            return vec![
                form.name.clone(),
                form.secret.clone(),
                form.issuer.clone(),
                form.note.clone(),
            ];
        }
        if self.lock_modal_open {
            return vec![
                self.lock_password.clone(),
                self.lock_password_confirmation.clone(),
            ];
        }
        if self.backup_modal_open {
            return vec![
                self.backup_password.clone(),
                self.backup_password_confirmation.clone(),
            ];
        }
        if self.export_modal_open {
            return vec![
                self.export_password.clone(),
                self.export_password_confirmation.clone(),
            ];
        }
        if self.import_modal_open && self.import_modal_step == ImportModalStep::Password {
            return vec![self.import_password.clone()];
        }
        if self.sync_modal_open {
            return match self.proton_auth_status {
                ProtonAuthStatus::SignedOut | ProtonAuthStatus::Error { .. } => {
                    vec![self.proton_username.clone(), self.proton_password.clone()]
                }
                ProtonAuthStatus::AwaitingSecondFactor { .. } => {
                    vec![self.proton_second_factor_code.clone()]
                }
                ProtonAuthStatus::Authenticated { .. } if self.proton_key_unlock_required => {
                    vec![self.proton_key_password.clone()]
                }
                ProtonAuthStatus::Busy { .. } | ProtonAuthStatus::Authenticated { .. } => {
                    Vec::new()
                }
            };
        }
        if matches!(self.state.status, AppStatus::Locked) {
            return vec![self.unlock_password.clone()];
        }
        if self.ready_tab == ReadyTab::Tokens {
            return vec![self.search_input.clone()];
        }

        Vec::new()
    }

    fn password_prompt_focus_target(
        &self,
    ) -> Option<(
        PasswordPromptFocusTarget,
        Entity<TextInput>,
        Vec<Entity<TextInput>>,
    )> {
        if self.pending_reset || self.pending_delete.is_some() {
            return None;
        }

        if matches!(self.state.status, AppStatus::Locked) {
            return Some((
                PasswordPromptFocusTarget::UnlockStorage,
                self.unlock_password.clone(),
                vec![self.unlock_password.clone()],
            ));
        }

        if self.sync_modal_open
            && self.proton_key_unlock_required
            && matches!(
                self.proton_auth_status,
                ProtonAuthStatus::Authenticated { .. }
            )
        {
            return Some((
                PasswordPromptFocusTarget::ProtonKeyUnlock,
                self.proton_key_password.clone(),
                vec![self.proton_key_password.clone()],
            ));
        }

        if self.import_modal_open && self.import_modal_step == ImportModalStep::Password {
            return Some((
                PasswordPromptFocusTarget::ImportPassword,
                self.import_password.clone(),
                vec![self.import_password.clone()],
            ));
        }

        if self.export_modal_open {
            return Some((
                PasswordPromptFocusTarget::ExportPassword,
                self.export_password.clone(),
                vec![
                    self.export_password.clone(),
                    self.export_password_confirmation.clone(),
                ],
            ));
        }

        if self.backup_modal_open {
            return Some((
                PasswordPromptFocusTarget::BackupPassword,
                self.backup_password.clone(),
                vec![
                    self.backup_password.clone(),
                    self.backup_password_confirmation.clone(),
                ],
            ));
        }

        if self.lock_modal_open {
            return Some((
                PasswordPromptFocusTarget::LockPassword,
                self.lock_password.clone(),
                vec![
                    self.lock_password.clone(),
                    self.lock_password_confirmation.clone(),
                ],
            ));
        }

        None
    }

    fn focus_password_prompt_if_needed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((target, primary, fields)) = self.password_prompt_focus_target() else {
            self.autofocused_password_prompt = None;
            return;
        };

        if self.autofocused_password_prompt == Some(target) {
            return;
        }

        if !fields
            .iter()
            .any(|field| field.read(cx).focus_handle(cx).is_focused(window))
        {
            primary.read(cx).focus_handle(cx).focus(window, cx);
        }
        self.autofocused_password_prompt = Some(target);
    }

    fn any_text_field_focused(&self, window: &Window, cx: &App) -> bool {
        self.all_text_fields()
            .iter()
            .any(|field| field.read(cx).is_focused(window))
    }

    fn ensure_selected_token(&mut self) {
        let selected_exists = self
            .selected_item_id
            .as_ref()
            .is_some_and(|id| self.state.items.iter().any(|item| &item.id == id));
        if !selected_exists {
            self.selected_item_id = self.state.items.first().map(|item| item.id.clone());
        }
    }

    fn token_keyboard_shortcuts_allowed(&self, window: &Window, cx: &App) -> bool {
        matches!(self.state.status, AppStatus::Ready)
            && self.ready_tab == ReadyTab::Tokens
            && self.pending_delete.is_none()
            && !self.pending_reset
            && !self.sync_modal_open
            && !self.import_modal_open
            && !self.export_modal_open
            && !self.backup_modal_open
            && !self.lock_modal_open
            && self.add_form.is_none()
            && !self.any_text_field_focused(window, cx)
    }

    fn shortcut_open_import(
        &mut self,
        _event: &OpenImport,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.state.status, AppStatus::Ready) {
            self.import_modal_open = true;
            self.import_modal_step = ImportModalStep::SourcePicker;
            self.import_feedback = None;
            self.import_pending_paths.clear();
            self.import_camera_preview = None;
            self.import_password
                .update(cx, |input, cx| input.set_text("", cx));
            self.set_import_password_visible(false, cx);
            self.cancel_import_camera_scan();
            cx.notify();
        }
    }

    fn shortcut_open_settings(
        &mut self,
        _event: &OpenSettings,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.state.status, AppStatus::Ready) {
            self.ready_tab = ReadyTab::Settings;
            cx.notify();
        }
    }

    fn shortcut_open_export(
        &mut self,
        _event: &OpenExport,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.state.status, AppStatus::Ready) {
            self.export_modal_open = true;
            self.set_export_passwords_visible(false, cx);
            cx.notify();
        }
    }

    fn shortcut_copy_selected_token(
        &mut self,
        _event: &CopySelectedToken,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.token_keyboard_shortcuts_allowed(window, cx) {
            return;
        }
        let Some(index) = selected_token_index(&self.state.items, self.selected_item_id.as_deref())
        else {
            return;
        };
        let item = &self.state.items[index];
        self.selected_item_id = Some(item.id.clone());
        self.copy_code_to_clipboard(item.current_code.clone(), cx);
        cx.notify();
    }

    fn shortcut_delete_selected_token(
        &mut self,
        _event: &DeleteSelectedToken,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.token_keyboard_shortcuts_allowed(window, cx) {
            return;
        }
        let Some(index) = selected_token_index(&self.state.items, self.selected_item_id.as_deref())
        else {
            return;
        };
        let id = self.state.items[index].id.clone();
        self.selected_item_id = Some(id.clone());
        self.request_delete(id, cx);
    }

    fn shortcut_cancel(&mut self, _event: &CancelUi, _window: &mut Window, cx: &mut Context<Self>) {
        if self.sync_modal_open {
            self.sync_modal_open = false;
            cx.notify();
            return;
        }
        if self.import_modal_open {
            self.import_modal_open = false;
            self.import_modal_step = ImportModalStep::SourcePicker;
            self.import_feedback = None;
            self.import_pending_paths.clear();
            self.import_password
                .update(cx, |input, cx| input.set_text("", cx));
            self.set_import_password_visible(false, cx);
            self.cancel_import_camera_scan();
            cx.notify();
            return;
        }
        if self.export_modal_open {
            self.export_modal_open = false;
            self.export_password
                .update(cx, |input, cx| input.set_text("", cx));
            self.export_password_confirmation
                .update(cx, |input, cx| input.set_text("", cx));
            self.set_export_passwords_visible(false, cx);
            cx.notify();
            return;
        }
        if self.backup_modal_open {
            self.backup_modal_open = false;
            cx.notify();
            return;
        }
        if self.lock_modal_open {
            self.lock_modal_open = false;
            cx.notify();
            return;
        }
        if self.add_form.is_some() {
            self.cancel_add_qr_scan();
            self.add_form = None;
            cx.notify();
            return;
        }
        if self.pending_delete.take().is_some() {
            cx.notify();
            return;
        }
        if self.pending_reset {
            self.pending_reset = false;
            cx.notify();
            return;
        }
        if self.ready_tab == ReadyTab::Settings {
            self.ready_tab = ReadyTab::Tokens;
            cx.notify();
            return;
        }
        if !self.state.search_query.is_empty() {
            self.search_input
                .update(cx, |input, cx| input.set_text("", cx));
            self.state.search_query.clear();
            self.reload_current_items_with(None);
            cx.notify();
        }
    }

    fn toggle_hide_codes(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hide_codes = !self.hide_codes;
        self.persist_ui_setting(SETTING_HIDE_CODES, bool_setting_value(self.hide_codes));
        cx.notify();
    }

    fn toggle_privacy_hide_inactive(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.privacy_hide_inactive = !self.privacy_hide_inactive;
        self.persist_ui_setting(
            SETTING_PRIVACY_HIDE_INACTIVE,
            bool_setting_value(self.privacy_hide_inactive),
        );
        cx.notify();
    }

    fn toggle_animate_codes(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.animate_codes = !self.animate_codes;
        self.persist_ui_setting(
            SETTING_ANIMATE_CODES,
            bool_setting_value(self.animate_codes),
        );
        cx.notify();
    }

    fn set_theme_mode_value(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.theme_mode = mode;
        self.theme = Theme::for_mode(self.theme_mode, self.system_appearance);
        apply_component_theme(self.theme, self.theme_mode, self.system_appearance, cx);
        self.apply_text_input_theme(cx);
        self.persist_ui_setting(SETTING_THEME, mode.as_setting());
        cx.notify();
    }

    fn set_digit_style_value(&mut self, style: DigitStyle, cx: &mut Context<Self>) {
        self.digit_style = style;
        self.persist_ui_setting(SETTING_DIGIT_STYLE, self.digit_style.as_setting());
        cx.notify();
    }

    fn open_edit_form(&mut self, id: String, cx: &mut Context<Self>) {
        self.cancel_add_qr_scan();
        let Some(item) = self.loaded_items.iter().find(|item| item.id == id).cloned() else {
            self.state.notification = Some(self.i18n.text("notification-entry-not-found"));
            cx.notify();
            return;
        };

        let issuer_placeholder = self.i18n.text("issuer-placeholder");
        let name_placeholder = self.i18n.text("title-account-placeholder");
        let secret_placeholder = self.i18n.text("secret-key-placeholder");
        let uri_placeholder = self.i18n.text("authenticator-uri-placeholder");
        let note_placeholder = self.i18n.text("note-placeholder");

        let issuer = cx.new(move |cx| TextInput::new(issuer_placeholder, cx));
        issuer.update(cx, |input, cx| input.set_text(item.issuer.clone(), cx));

        let name = cx.new(move |cx| TextInput::new(name_placeholder, cx));
        name.update(cx, |input, cx| input.set_text(item.name.clone(), cx));

        let secret = cx.new(move |cx| TextInput::new(secret_placeholder, cx));
        secret.update(cx, |input, cx| input.set_text(item.secret.clone(), cx));

        let qr_uri = cx.new(move |cx| TextInput::new(uri_placeholder, cx));

        let note = cx.new(move |cx| TextInput::new(note_placeholder, cx));
        note.update(cx, |input, cx| input.set_text(item.note.clone(), cx));

        self.add_form = Some(AddForm {
            editing_id: Some(item.id),
            mode: AddFormMode::Manual,
            entry_type: item.entry_type,
            issuer,
            name,
            secret,
            qr_uri,
            note,
            period: item.period,
            digits: item.digits,
            algorithm: item.algorithm,
            show_advanced: false,
            error: None,
            qr_scanning: false,
            qr_scan_id: 0,
            qr_cancel: None,
            qr_preview: None,
            qr_status: None,
            scroll_handle: ScrollHandle::new(),
        });
        self.apply_text_input_theme(cx);
        cx.notify();
    }

    fn cancel_add_form(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cancel_add_qr_scan();
        self.add_form = None;
        cx.notify();
    }

    fn show_add_advanced_options(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = self.add_form.as_mut() {
            form.show_advanced = true;
            form.error = None;
        }
        cx.notify();
    }

    fn set_add_form_entry_type(&mut self, entry_type: EntryType, cx: &mut Context<Self>) {
        if let Some(form) = self.add_form.as_mut() {
            form.entry_type = entry_type;
            if entry_type == EntryType::Steam {
                form.issuer
                    .update(cx, |input, cx| input.set_text("Steam".to_string(), cx));
                form.period = 30;
                form.digits = 5;
                form.algorithm = OtpAlgorithm::Sha1;
            } else if form.digits == 5 {
                form.digits = 6;
            }
            form.error = None;
        }
        cx.notify();
    }

    fn set_add_form_digits(&mut self, digits: u8, cx: &mut Context<Self>) {
        if let Some(form) = self.add_form.as_mut() {
            form.digits = digits;
            form.error = None;
        }
        cx.notify();
    }

    fn set_add_form_period(&mut self, period: u16, cx: &mut Context<Self>) {
        if let Some(form) = self.add_form.as_mut() {
            form.period = period;
            form.error = None;
        }
        cx.notify();
    }

    fn set_add_form_algorithm(&mut self, algorithm: OtpAlgorithm, cx: &mut Context<Self>) {
        if let Some(form) = self.add_form.as_mut() {
            form.algorithm = algorithm;
            form.error = None;
        }
        cx.notify();
    }

    fn apply_add_uri_to_form(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = self.add_form.as_mut() else {
            return;
        };

        let uri = form.qr_uri.read(cx).text();
        if uri.trim().is_empty() {
            form.error = Some(self.i18n.text("notification-paste-uri-first"));
            cx.notify();
            return;
        }

        self.apply_add_qr_text(uri, cx);
        cx.notify();
    }

    fn show_add_manual_mode(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = self.add_form.as_mut() {
            cancel_add_form_qr_scan(form);
            form.mode = AddFormMode::Manual;
            form.error = None;
            form.qr_status = None;
            form.scroll_handle
                .set_offset(point(gpui::Pixels::ZERO, gpui::Pixels::ZERO));
        }
        cx.notify();
    }

    fn show_add_qr_mode(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = self.add_form.as_mut() {
            if form.editing_id.is_some() {
                return;
            }
            form.mode = AddFormMode::ScanQr;
            form.error = None;
            form.qr_status = Some(self.i18n.text("notification-scan-paste-uri"));
            form.scroll_handle
                .set_offset(point(gpui::Pixels::ZERO, gpui::Pixels::ZERO));
        }
        cx.notify();
    }

    fn start_add_qr_camera_scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.add_form.as_mut() else {
            return;
        };
        if form.editing_id.is_some() {
            return;
        }

        cancel_add_form_qr_scan(form);
        form.mode = AddFormMode::ScanQr;
        form.scroll_handle
            .set_offset(point(gpui::Pixels::ZERO, gpui::Pixels::ZERO));
        let scan_id = form.qr_scan_id;
        let cancelled = Arc::new(AtomicBool::new(false));
        form.qr_cancel = Some(cancelled.clone());
        form.qr_scanning = true;
        form.qr_status = Some(self.i18n.text("notification-requesting-camera-access"));
        form.error = None;

        self.state.notification = Some(self.i18n.text("notification-scanning-camera"));
        self.notification_lifetime = NotificationLifetime::default();
        tracing::info!(scan_id, "starting add-code camera QR scan");

        let runtime = self.runtime.clone();
        let (result_sender, result_receiver) = futures::channel::oneshot::channel();
        let (event_sender, mut event_receiver) = tokio::sync::mpsc::unbounded_channel();
        runtime.spawn(async move {
            let result = scan_google_authenticator_qr_from_camera(
                CAMERA_SCAN_TIMEOUT,
                event_sender,
                cancelled,
            )
            .await;
            let _ = result_sender.send(result);
        });

        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                while let Some(event) = event_receiver.recv().await {
                    let _ = cx.update(|_, cx| {
                        view.update(cx, |view, cx| {
                            view.apply_add_qr_scan_event(scan_id, event, cx);
                        });
                    });
                }
            })
            .detach();

        let camera_channel_closed = self.i18n.text("notification-camera-channel-closed");
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = result_receiver.await.unwrap_or(Err(camera_channel_closed));
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| {
                        view.finish_add_qr_camera_scan(scan_id, result, cx);
                    });
                });
            })
            .detach();
        cx.notify();
    }

    fn cancel_add_qr_scan_from_ui(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = self.add_form.as_mut()
            && form.qr_scanning
        {
            tracing::debug!("cancelling add-code camera QR scan");
            cancel_add_form_qr_scan(form);
            form.mode = AddFormMode::ScanQr;
            form.qr_status = Some(self.i18n.text("notification-camera-scan-cancelled"));
            self.state.notification = Some(self.i18n.text("notification-camera-scan-cancelled"));
            self.notification_lifetime = NotificationLifetime::default();
        }
        cx.notify();
    }

    fn apply_add_qr_scan_event(
        &mut self,
        scan_id: u64,
        event: CameraScanEvent,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = self.add_form.as_mut() else {
            return;
        };
        if scan_id != form.qr_scan_id || form.mode != AddFormMode::ScanQr {
            return;
        }

        match event {
            CameraScanEvent::Status(status) => {
                let status = localize_camera_message(&status, &self.i18n);
                tracing::info!(scan_id, status = %status, "add-code camera QR scan status");
                form.qr_status = Some(status);
            }
            CameraScanEvent::Preview(preview) => {
                tracing::debug!(
                    scan_id,
                    width = preview.width,
                    height = preview.height,
                    "add-code camera QR scan preview received"
                );
                form.qr_preview = Some(Arc::new(Image::from_bytes(ImageFormat::Png, preview.png)));
            }
        }
        cx.notify();
    }

    fn finish_add_qr_camera_scan(
        &mut self,
        scan_id: u64,
        result: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = self.add_form.as_mut() else {
            return;
        };
        if scan_id != form.qr_scan_id || form.mode != AddFormMode::ScanQr {
            tracing::debug!(scan_id, "discarding stale add-code camera QR scan result");
            return;
        }

        form.qr_scanning = false;
        form.qr_cancel = None;

        let text = match result {
            Ok(text) => text,
            Err(error) => {
                let error = localize_camera_message(&error, &self.i18n);
                form.qr_status = Some(error.clone());
                form.error = Some(error.clone());
                self.state.notification = Some(error);
                self.notification_lifetime = NotificationLifetime::default();
                cx.notify();
                return;
            }
        };
        self.apply_add_qr_text(text, cx);
        cx.notify();
    }

    fn choose_add_qr_image(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = self.add_form.as_mut() else {
            return;
        };
        if form.editing_id.is_some() {
            return;
        }
        cancel_add_form_qr_scan(form);
        form.mode = AddFormMode::ScanQr;
        form.scroll_handle
            .set_offset(point(gpui::Pixels::ZERO, gpui::Pixels::ZERO));
        form.error = None;
        form.qr_status = Some(self.i18n.text("notification-choose-qr-image"));

        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(self.i18n.text("notification-open-qr-image").into()),
        });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = receiver.await;
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| match result {
                        Ok(Ok(Some(paths))) => {
                            if let Some(path) = paths.into_iter().next() {
                                view.apply_add_qr_image(path, cx);
                            }
                        }
                        Ok(Ok(None)) => {
                            cx.notify();
                        }
                        Ok(Err(err)) => {
                            if let Some(form) = view.add_form.as_mut() {
                                form.error = Some(view.i18n.text_with_str(
                                    "notification-file-picker-failed",
                                    "error",
                                    &err.to_string(),
                                ));
                            }
                            cx.notify();
                        }
                        Err(_) => {
                            if let Some(form) = view.add_form.as_mut() {
                                form.error = Some(view.i18n.text("notification-qr-dialog-closed"));
                            }
                            cx.notify();
                        }
                    });
                });
            })
            .detach();
        cx.notify();
    }

    fn apply_add_qr_image(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !import_source_has_valid_extension(ImportSource::Google, &path) {
            if let Some(form) = self.add_form.as_mut() {
                form.error = Some(self.i18n.text_with_str(
                    "notification-qr-image-wrong-extension",
                    "file",
                    &display_file_name(&path),
                ));
            }
            cx.notify();
            return;
        }

        match fs::read(&path)
            .map_err(|error| {
                self.i18n.text_with_two_str(
                    "notification-read-file-failed",
                    "file",
                    &display_file_name(&path),
                    "error",
                    &error.to_string(),
                )
            })
            .and_then(|bytes| scan_authenticator_qr_image(&bytes))
        {
            Ok(text) => {
                self.apply_add_qr_text(text, cx);
                cx.notify();
            }
            Err(error) => {
                let error = localize_camera_message(&error, &self.i18n);
                if let Some(form) = self.add_form.as_mut() {
                    form.error = Some(self.i18n.text_with_str(
                        "notification-read-qr-image-failed",
                        "error",
                        &error,
                    ));
                    form.qr_status = None;
                }
                cx.notify();
            }
        }
    }

    fn apply_add_qr_text(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(form) = self.add_form.as_mut() else {
            return;
        };
        let note = form.note.read(cx).text();
        match add_form_item_from_authenticator_uri(&text, note, &self.i18n) {
            Ok(item) => {
                populate_add_form_from_new_item(form, item, cx);
                form.mode = AddFormMode::ReviewQr;
                form.scroll_handle
                    .set_offset(point(gpui::Pixels::ZERO, gpui::Pixels::ZERO));
                form.qr_status = Some(self.i18n.text("notification-authenticator-data-review"));
                self.state.notification =
                    Some(self.i18n.text("notification-authenticator-data-read"));
                self.notification_lifetime = NotificationLifetime::default();
            }
            Err(error) => {
                form.error = Some(self.i18n.text_with_str(
                    "notification-could-not-use-authenticator-data",
                    "error",
                    &error,
                ));
                form.qr_status = None;
            }
        }
    }

    fn submit_add_form(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (editing_id, payload) = {
            let Some(form) = self.add_form.as_ref() else {
                return;
            };
            let editing_id = form.editing_id.clone();
            let values = AddFormValues {
                entry_type: form.entry_type,
                issuer: form.issuer.read(cx).text(),
                name: form.name.read(cx).text(),
                secret: form.secret.read(cx).text(),
                note: form.note.read(cx).text(),
                period: form.period,
                digits: form.digits,
                algorithm: form.algorithm,
            };
            let payload = match entry_form_payload_from_values(values, &self.i18n) {
                Ok(payload) => payload,
                Err(error) => {
                    if let Some(form) = self.add_form.as_mut() {
                        form.error = Some(error);
                    }
                    cx.notify();
                    return;
                }
            };
            (editing_id, payload)
        };

        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                let result = if let Some(id) = editing_id {
                    self.runtime
                        .block_on(service.update_item(&id, payload.into_item_update()))
                } else {
                    self.runtime
                        .block_on(service.add_item(payload.into_new_item()))
                };

                match result {
                    Ok(_) => {
                        self.cancel_add_qr_scan();
                        self.add_form = None;
                        self.reload_after_syncable_local_change(
                            self.i18n.text("notification-saved-local-entry"),
                            cx,
                        );
                    }
                    Err(err) => {
                        if let Some(form) = self.add_form.as_mut() {
                            form.error = Some(err.to_string());
                        }
                    }
                }
            }
            Ok(_) => {
                self.state.notification = Some(
                    self.i18n
                        .text("notification-unlock-or-initialize-storage-add"),
                )
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn request_delete(&mut self, id: String, cx: &mut Context<Self>) {
        self.pending_delete = Some(id);
        cx.notify();
    }

    fn confirm_delete(&mut self, id: String, cx: &mut Context<Self>) {
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                match self.runtime.block_on(service.delete_item(&id)) {
                    Ok(()) => {
                        self.pending_delete = None;
                        self.reload_after_syncable_local_change(
                            self.i18n.text("notification-deleted-local-entry"),
                            cx,
                        );
                    }
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                    }
                }
            }
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"))
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn request_local_reset(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pending_reset = true;
        cx.notify();
    }

    fn confirm_local_reset_value(&mut self, cx: &mut Context<Self>) {
        match self.service.as_mut() {
            Ok(service) => match self.runtime.block_on(service.reset_local_data()) {
                Ok(()) => {
                    let reset_from_locked_storage = matches!(self.state.status, AppStatus::Locked);
                    self.pending_reset = false;
                    self.loaded_items.clear();
                    self.selected_item_id = None;
                    self.state.search_query.clear();
                    self.search_input
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.unlock_password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.set_unlock_password_visible(false, cx);
                    self.lock_password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.lock_password_confirmation
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.import_password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.set_import_password_visible(false, cx);
                    self.cancel_import_camera_scan();
                    self.import_modal_step = ImportModalStep::SourcePicker;
                    self.import_pending_paths.clear();
                    self.import_feedback = None;
                    self.export_password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.export_password_confirmation
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.set_export_passwords_visible(false, cx);
                    let mut notification = self.i18n.text("notification-local-data-reset");
                    if reset_from_locked_storage {
                        notification = self.drop_proton_session_after_local_wipe(notification, cx);
                    }
                    self.biometric_unlock_busy = false;
                    self.refresh_security_state();
                    self.refresh_backup_state();
                    self.reload_current_items(notification);
                }
                Err(err) => {
                    self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                }
            },
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn move_item(
        &mut self,
        id: String,
        direction: MoveDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.state.search_query.trim().is_empty() {
            self.state.notification =
                Some(self.i18n.text("notification-clear-search-before-reorder"));
            cx.notify();
            return;
        }

        let ordered_ids = self.current_loaded_item_ids();
        if !ordered_ids.iter().any(|item_id| item_id == &id) {
            self.state.notification = Some(self.i18n.text("notification-entry-not-found"));
        } else if let Some(next_order) = ordered_ids_after_move(&ordered_ids, &id, direction) {
            self.commit_token_reorder(next_order, id, window, cx);
        } else {
            self.state.notification = Some(self.i18n.text("notification-entry-at-edge"));
        }
        cx.notify();
    }

    fn drop_token_on_target(
        &mut self,
        dragged_id: String,
        target_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.state.search_query.trim().is_empty() {
            self.state.notification =
                Some(self.i18n.text("notification-clear-search-before-reorder"));
            cx.notify();
            return;
        }

        let ordered_ids = self.current_loaded_item_ids();
        if !ordered_ids.iter().any(|item_id| item_id == &dragged_id)
            || !ordered_ids.iter().any(|item_id| item_id == &target_id)
        {
            self.state.notification = Some(self.i18n.text("notification-entry-not-found"));
        } else if let Some(next_order) =
            ordered_ids_after_drag_drop(&ordered_ids, &dragged_id, &target_id)
        {
            self.commit_token_reorder(next_order, dragged_id, window, cx);
        }
        cx.notify();
    }

    fn current_loaded_item_ids(&self) -> Vec<String> {
        self.loaded_items
            .iter()
            .map(|item| item.id.clone())
            .collect()
    }

    fn commit_token_reorder(
        &mut self,
        ordered_ids: Vec<String>,
        moved_item_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                match self.runtime.block_on(service.reorder_items(&ordered_ids)) {
                    Ok(()) => {
                        self.reload_after_local_change(
                            self.i18n.text("notification-entries-reordered"),
                        );
                        self.sync_proton_reorder_after_local_move(moved_item_id, window, cx);
                    }
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                    }
                }
            }
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"))
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
    }

    fn autoscroll_token_grid(
        &mut self,
        event: &gpui::DragMoveEvent<TokenDragInfo>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let delta = token_drag_autoscroll_delta(event.event.position.y, event.bounds);
        if delta == px(0.0) {
            return;
        }

        let max_y = self.token_grid_scroll_handle.max_offset().y;
        if max_y <= px(0.0) {
            return;
        }

        let offset = self.token_grid_scroll_handle.offset();
        let next_y = (offset.y + delta).clamp(-max_y, px(0.0));
        if next_y != offset.y {
            self.token_grid_scroll_handle
                .set_offset(point(offset.x, next_y));
            cx.notify();
        }
    }

    fn sync_proton_reorder_after_local_move(
        &mut self,
        _moved_item_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.proton_session.clone() else {
            return;
        };
        let service = match self.service.clone() {
            Ok(service) if service.is_ready() => service,
            _ => return,
        };

        let task = self.runtime.spawn(async move {
            let mut session = session;
            service
                .replay_pending_order_with_proton(&mut session)
                .await
                .map_err(|err| err.to_string())
        });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = match task.await {
                    Ok(result) => result,
                    Err(err) => Err(format!("Proton reorder task failed: {err}")),
                };
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| {
                        view.finish_proton_reorder(result, cx);
                    });
                });
            })
            .detach();
    }

    fn finish_proton_reorder(
        &mut self,
        result: Result<PendingOrderReplay, String>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(replay) if replay.remote_reorders > 0 && replay.retained_for_unsynced_items => {
                self.state.notification = Some(
                    self.i18n
                        .text("notification-entries-reordered-local-proton-queued"),
                );
            }
            Ok(replay) if replay.remote_reorders > 0 => {
                self.state.notification = Some(
                    self.i18n
                        .text("notification-entries-reordered-local-proton"),
                );
            }
            Ok(replay) if replay.retained_for_unsynced_items => {
                self.state.notification = Some(
                    self.i18n
                        .text("notification-entries-reordered-local-queued"),
                );
            }
            Ok(_) => {}
            Err(message) => {
                self.state.notification = Some(self.i18n.text_with_str(
                    "notification-reorder-proton-failed",
                    "message",
                    &message,
                ));
            }
        }
        cx.notify();
    }

    fn unlock_with_password(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_local_storage_unlock(cx);
    }

    fn drop_proton_session_after_local_wipe(
        &mut self,
        notification: String,
        cx: &mut Context<Self>,
    ) -> String {
        let had_local_session = self.proton_session.is_some();
        let session_user_id = self
            .proton_session
            .as_ref()
            .map(|session| session.user_id.raw().to_string());

        self.proton_session = None;
        self.proton_pending_second_factor = None;
        self.proton_key_unlock_required = false;
        self.proton_sync_queued = false;
        self.proton_auth_status = ProtonAuthStatus::SignedOut;
        self.proton_auth_feedback = None;
        self.proton_password
            .update(cx, |input, cx| input.set_text("", cx));
        self.proton_second_factor_code
            .update(cx, |input, cx| input.set_text("", cx));
        self.proton_key_password
            .update(cx, |input, cx| input.set_text("", cx));

        let sign_out_result = self.proton_session_service.sign_out();
        if let Some(user_id) = session_user_id.as_deref()
            && let Err(err) = self
                .proton_session_service
                .store()
                .delete_account_key_passphrases(user_id)
        {
            tracing::warn!(
                %err,
                "failed to clear Proton account key passphrases after local storage wipe"
            );
        }

        match sign_out_result {
            Ok(()) if had_local_session => {
                tracing::info!("cleared Proton session after local storage wipe");
                self.i18n.text_with_str(
                    "notification-proton-session-cleared",
                    "message",
                    &notification,
                )
            }
            Ok(()) => notification,
            Err(err) => {
                tracing::warn!(%err, "failed to clear Proton session after local storage wipe");
                self.i18n.text_with_two_str(
                    "notification-proton-session-clear-failed",
                    "message",
                    &notification,
                    "error",
                    &err.to_string(),
                )
            }
        }
    }

    fn submit_local_storage_unlock(&mut self, cx: &mut Context<Self>) {
        let password = self.unlock_password.read(cx).text();
        if password.is_empty() {
            self.state.notification = Some(self.i18n.text("notification-enter-app-lock-password"));
            self.autofocused_password_prompt = None;
            cx.notify();
            return;
        }

        let result = match self.service.as_mut() {
            Ok(service) => {
                let result = self
                    .runtime
                    .block_on(service.unlock_with_password(&password));
                Ok((
                    result,
                    service.failed_unlock_attempts(),
                    service.max_failed_unlock_attempts(),
                    service.startup_status().clone(),
                ))
            }
            Err(err) => Err(err.clone()),
        };

        match result {
            Ok((Ok(()), _, _, _)) => {
                self.unlock_password
                    .update(cx, |input, cx| input.set_text("", cx));
                self.set_unlock_password_visible(false, cx);
                self.refresh_security_state();
                self.refresh_backup_state();
                self.reload_current_items(self.i18n.text("notification-storage-unlocked"));
                self.request_automatic_proton_sync(
                    Some(self.i18n.text("notification-proton-sync-started")),
                    cx,
                );
            }
            Ok((Err(authenticator_app::AppError::TooManyFailedUnlockAttempts), _, _, _)) => {
                self.unlock_password
                    .update(cx, |input, cx| input.set_text("", cx));
                self.set_unlock_password_visible(false, cx);
                self.loaded_items.clear();
                self.state.search_query.clear();
                let notification = self.drop_proton_session_after_local_wipe(
                    self.i18n.text("notification-max-unlock-attempts-reset"),
                    cx,
                );
                self.biometric_unlock_busy = false;
                self.refresh_security_state();
                self.refresh_backup_state();
                self.reload_current_items(notification);
            }
            Ok((Err(err), attempts, max_attempts, startup_status)) => {
                self.state = AuthenticatorAppState::new(AppStatus::from(&startup_status));
                self.state.notification = Some(self.i18n.text_with_three_str(
                    "notification-unlock-failed",
                    "error",
                    &err.to_string(),
                    "attempts",
                    &attempts.to_string(),
                    "max",
                    &max_attempts.to_string(),
                ));
                self.autofocused_password_prompt = None;
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err)),
        }
        cx.notify();
    }

    fn start_enable_biometric_unlock(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.biometric_unlock_busy {
            return;
        }
        if self.storage_key_source != Some(StorageKeySource::Password) {
            self.state.notification = Some(
                self.i18n
                    .text("notification-biometric-requires-password-lock"),
            );
            cx.notify();
            return;
        }
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {}
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"));
                cx.notify();
                return;
            }
            Err(err) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone()));
                cx.notify();
                return;
            }
        }

        self.biometric_unlock_busy = true;
        self.state.notification = Some(self.i18n.text("notification-biometric-touch-reader"));
        self.notification_lifetime = NotificationLifetime::default();
        let task = self
            .runtime
            .spawn(async move { verify_fingerprint_for_unlock().await });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = task
                    .await
                    .map_err(|err| format!("fingerprint task failed: {err}"))
                    .and_then(|result| result);
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| {
                        view.finish_enable_biometric_unlock(result, cx);
                    });
                });
            })
            .detach();
        cx.notify();
    }

    fn finish_enable_biometric_unlock(
        &mut self,
        verification_result: Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        self.biometric_unlock_busy = false;
        match verification_result {
            Ok(()) => match self.service.as_mut() {
                Ok(service) if service.is_ready() => {
                    match self.runtime.block_on(service.enable_biometric_unlock()) {
                        Ok(()) => {
                            self.refresh_security_state();
                            self.state.notification =
                                Some(self.i18n.text("notification-biometric-enabled"));
                        }
                        Err(err) => {
                            self.state.notification = Some(self.i18n.text_with_str(
                                "notification-biometric-failed",
                                "error",
                                &compact_notification_error(&err.to_string(), &self.i18n),
                            ));
                        }
                    }
                }
                Ok(_) => {
                    self.state.notification = Some(self.i18n.text("notification-storage-not-ready"))
                }
                Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
            },
            Err(error) => {
                self.state.notification = Some(self.i18n.text_with_str(
                    "notification-biometric-failed",
                    "error",
                    &compact_notification_error(&error, &self.i18n),
                ));
            }
        }
        cx.notify();
    }

    fn disable_biometric_unlock(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.biometric_unlock_busy {
            return;
        }
        match self.service.as_mut() {
            Ok(service) if service.is_ready() => {
                match self.runtime.block_on(service.disable_biometric_unlock()) {
                    Ok(()) => {
                        self.refresh_security_state();
                        self.state.notification =
                            Some(self.i18n.text("notification-biometric-disabled"));
                    }
                    Err(err) => {
                        self.state.notification = Some(self.i18n.text_with_str(
                            "notification-biometric-failed",
                            "error",
                            &compact_notification_error(&err.to_string(), &self.i18n),
                        ));
                    }
                }
            }
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"))
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn unlock_with_biometric(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.biometric_unlock_busy {
            return;
        }
        if !self.biometric_unlock_enabled {
            self.state.notification = Some(self.i18n.text("notification-biometric-not-enabled"));
            cx.notify();
            return;
        }
        self.biometric_unlock_busy = true;
        self.state.notification = Some(self.i18n.text("notification-biometric-touch-reader"));
        self.notification_lifetime = NotificationLifetime::default();
        let task = self
            .runtime
            .spawn(async move { verify_fingerprint_for_unlock().await });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = task
                    .await
                    .map_err(|err| format!("fingerprint task failed: {err}"))
                    .and_then(|result| result);
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| {
                        view.finish_biometric_unlock(result, cx);
                    });
                });
            })
            .detach();
        cx.notify();
    }

    fn finish_biometric_unlock(
        &mut self,
        verification_result: Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        self.biometric_unlock_busy = false;
        match verification_result {
            Ok(()) => match self.service.as_mut() {
                Ok(service) => match self
                    .runtime
                    .block_on(service.unlock_with_biometric_secret())
                {
                    Ok(()) => {
                        self.unlock_password
                            .update(cx, |input, cx| input.set_text("", cx));
                        self.set_unlock_password_visible(false, cx);
                        self.refresh_security_state();
                        self.refresh_backup_state();
                        self.reload_current_items(
                            self.i18n.text("notification-biometric-unlocked"),
                        );
                        self.request_automatic_proton_sync(
                            Some(self.i18n.text("notification-proton-sync-started")),
                            cx,
                        );
                    }
                    Err(err) => {
                        self.refresh_security_state();
                        self.state.notification = Some(self.i18n.text_with_str(
                            "notification-biometric-failed",
                            "error",
                            &compact_notification_error(&err.to_string(), &self.i18n),
                        ));
                    }
                },
                Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
            },
            Err(error) => {
                self.state.notification = Some(self.i18n.text_with_str(
                    "notification-biometric-failed",
                    "error",
                    &compact_notification_error(&error, &self.i18n),
                ));
            }
        }
        cx.notify();
    }

    fn enable_password_lock(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let password = self.lock_password.read(cx).text();
        let confirmation = self.lock_password_confirmation.read(cx).text();

        if password.is_empty() {
            self.state.notification = Some(self.i18n.text("notification-enter-lock-password"));
            cx.notify();
            return;
        }
        if password != confirmation {
            self.state.notification = Some(
                self.i18n
                    .text("notification-password-confirmation-mismatch"),
            );
            cx.notify();
            return;
        }

        let result = match self.service.as_mut() {
            Ok(service) if service.is_ready() => self
                .runtime
                .block_on(service.enable_password_lock(&password)),
            Ok(_) => Err(authenticator_app::AppError::NotUnlocked),
            Err(err) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone()));
                cx.notify();
                return;
            }
        };

        match result {
            Ok(()) => {
                self.lock_password
                    .update(cx, |input, cx| input.set_text("", cx));
                self.lock_password_confirmation
                    .update(cx, |input, cx| input.set_text("", cx));
                self.lock_modal_open = false;
                self.refresh_security_state();
                self.state.notification =
                    Some(self.i18n.text("notification-password-lock-updated"));
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string())),
        }
        cx.notify();
    }

    fn disable_password_lock(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.storage_key_source != Some(StorageKeySource::Password) {
            cx.notify();
            return;
        }
        match self.service.as_mut() {
            Ok(service) if service.is_ready() => {
                match self.runtime.block_on(service.disable_password_lock()) {
                    Ok(()) => {
                        self.refresh_security_state();
                        self.state.notification =
                            Some(self.i18n.text("notification-app-lock-disabled"));
                    }
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                    }
                }
            }
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"))
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn secure_fallback_storage(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.service.as_mut() {
            Ok(service) if service.is_ready() => {
                match self.runtime.block_on(service.secure_fallback_storage()) {
                    Ok(()) => {
                        self.refresh_security_state();
                        self.state.notification =
                            Some(self.i18n.text("notification-storage-key-secured"));
                    }
                    Err(err) => {
                        self.state.notification = Some(self.i18n.text_with_str(
                            "notification-storage-key-secure-failed",
                            "error",
                            &err.to_string(),
                        ));
                    }
                }
            }
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"))
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn choose_import_file(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_import_dialog(window, cx);
    }

    fn choose_import_camera(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.import_source != ImportSource::Google {
            self.import_feedback = Some(self.i18n.text("import-camera-google-only"));
            cx.notify();
            return;
        }
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                let service = service.clone();
                self.cancel_import_camera_scan();
                let scan_id = self.import_camera_scan_id;
                let cancelled = Arc::new(AtomicBool::new(false));
                self.import_camera_cancel = Some(cancelled.clone());
                self.import_camera_scanning = true;
                self.import_camera_preview = None;
                self.import_feedback = Some(self.i18n.text("import-camera-point-google"));
                self.state.notification = Some(self.i18n.text("notification-scanning-camera"));
                self.notification_lifetime = NotificationLifetime::default();
                tracing::info!(
                    scan_id,
                    "starting Google Authenticator camera QR scan with preview"
                );

                let runtime = self.runtime.clone();
                let (result_sender, result_receiver) = futures::channel::oneshot::channel();
                let (event_sender, mut event_receiver) = tokio::sync::mpsc::unbounded_channel();
                runtime.spawn(async move {
                    let result = scan_google_authenticator_qr_from_camera(
                        CAMERA_SCAN_TIMEOUT,
                        event_sender,
                        cancelled,
                    )
                    .await;
                    let _ = result_sender.send(result);
                });

                let view = cx.entity();
                window
                    .spawn(cx, async move |cx| {
                        while let Some(event) = event_receiver.recv().await {
                            let _ = cx.update(|_, cx| {
                                view.update(cx, |view, cx| {
                                    view.apply_camera_scan_event(scan_id, event, cx);
                                });
                            });
                        }
                    })
                    .detach();

                let camera_channel_closed = self.i18n.text("notification-camera-channel-closed");
                let view = cx.entity();
                window
                    .spawn(cx, async move |cx| {
                        let result = result_receiver.await.unwrap_or(Err(camera_channel_closed));
                        let _ = cx.update(|_, cx| {
                            view.update(cx, |view, cx| {
                                view.finish_google_camera_scan(scan_id, service, result, cx);
                            });
                        });
                    })
                    .detach();
                cx.notify();
            }
            Ok(_) => {
                self.import_feedback = Some(self.i18n.text("notification-storage-not-ready"));
                cx.notify();
            }
            Err(err) => {
                self.import_feedback = Some(err.clone());
                cx.notify();
            }
        }
    }

    fn apply_camera_scan_event(
        &mut self,
        scan_id: u64,
        event: CameraScanEvent,
        cx: &mut Context<Self>,
    ) {
        if scan_id != self.import_camera_scan_id
            || !self.import_modal_open
            || self.import_source != ImportSource::Google
        {
            return;
        }

        match event {
            CameraScanEvent::Status(status) => {
                let status = localize_camera_message(&status, &self.i18n);
                tracing::info!(scan_id, status = %status, "camera QR scan status");
                self.import_feedback = Some(status);
            }
            CameraScanEvent::Preview(preview) => {
                tracing::debug!(
                    scan_id,
                    width = preview.width,
                    height = preview.height,
                    "camera QR scan preview received"
                );
                self.import_camera_preview =
                    Some(Arc::new(Image::from_bytes(ImageFormat::Png, preview.png)));
            }
        }
        cx.notify();
    }

    fn open_import_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.import_feedback = None;
        if !import_source_supported(self.import_source) {
            self.import_feedback = Some(self.i18n.text_with_str(
                "import-unsupported-source-file",
                "source",
                import_source_label(self.import_source),
            ));
            cx.notify();
            return;
        }
        let multiple = import_source_allows_multiple_files(self.import_source);
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple,
            prompt: Some(self.i18n.text("import-action-label").into()),
        });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = receiver.await;
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| match result {
                        Ok(Ok(Some(paths))) => {
                            view.import_from_paths(paths, None, cx);
                        }
                        Ok(Ok(None)) => {
                            cx.notify();
                        }
                        Ok(Err(err)) => {
                            view.import_feedback = Some(view.i18n.text_with_str(
                                "import-file-picker-failed",
                                "error",
                                &err.to_string(),
                            ));
                            cx.notify();
                        }
                        Err(_) => {
                            view.import_feedback = Some(view.i18n.text("import-dialog-closed"));
                            cx.notify();
                        }
                    });
                });
            })
            .detach();
    }

    fn finish_google_camera_scan(
        &mut self,
        scan_id: u64,
        service: LocalAuthenticatorService<AppSecretStore>,
        result: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        if scan_id != self.import_camera_scan_id {
            tracing::debug!(scan_id, "discarding stale camera QR scan result");
            return;
        }
        if !self.import_modal_open || self.import_source != ImportSource::Google {
            self.cancel_import_camera_scan();
            cx.notify();
            return;
        }
        self.import_camera_scanning = false;
        self.import_camera_cancel = None;

        let text = match result {
            Ok(text) => text,
            Err(error) => {
                let error = localize_camera_message(&error, &self.i18n);
                self.import_feedback = Some(error.clone());
                self.state.notification = Some(error);
                self.notification_lifetime = NotificationLifetime::default();
                cx.notify();
                return;
            }
        };

        let import_result = self.runtime.block_on(service.import_from_bytes(
            ImportProvider::GoogleAuthenticatorUri,
            text.as_bytes(),
            None,
        ));
        let mut report = ImportRunReport {
            files: 1,
            ..ImportRunReport::default()
        };
        match import_result {
            Ok(summary) => apply_import_summary_to_report(&mut report, summary),
            Err(err) => report.failed_files.push(import_failure_message(
                ImportSource::Google,
                &self.i18n.text("import-camera-scan-source"),
                &err.to_string(),
                &self.i18n,
            )),
        }

        let detail = import_run_detail(&report, &self.i18n);
        self.import_feedback = Some(detail.clone());
        let notification = import_result_notification(&report, &self.i18n);
        if report.imported > 0 {
            self.import_modal_open = false;
            self.import_modal_step = ImportModalStep::SourcePicker;
            self.import_feedback = None;
            self.import_pending_paths.clear();
            self.import_camera_preview = None;
            self.import_password
                .update(cx, |input, cx| input.set_text("", cx));
            self.set_import_password_visible(false, cx);
            self.reload_after_syncable_local_change(notification, cx);
            self.notification_lifetime = NotificationLifetime::default();
        } else {
            self.state.notification = Some(notification);
            self.notification_lifetime = NotificationLifetime::default();
        }
        cx.notify();
    }

    fn submit_import_password(&mut self, cx: &mut Context<Self>) {
        let password = self.import_password.read(cx).text();
        if password.is_empty() {
            self.import_feedback = Some(self.i18n.text("import-password-required-feedback"));
            cx.notify();
            return;
        }
        let paths = self.import_pending_paths.clone();
        if paths.is_empty() {
            self.import_feedback = Some(self.i18n.text("import-choose-file-again"));
            self.import_modal_step = ImportModalStep::Instructions;
            cx.notify();
            return;
        }
        self.import_from_paths(paths, Some(password), cx);
    }

    fn import_from_paths(
        &mut self,
        paths: Vec<PathBuf>,
        password: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            cx.notify();
            return;
        }
        let source = self.import_source;
        let has_password = password
            .as_deref()
            .is_some_and(|password| !password.is_empty());
        let mut report = ImportRunReport {
            files: paths.len(),
            ..ImportRunReport::default()
        };

        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                for path in paths {
                    let file_name = display_file_name(&path);
                    if let Some(error) = import_source_extension_error(source, &path, &self.i18n) {
                        report.failed_files.push(error);
                        continue;
                    }
                    let Some(provider) =
                        import_source_provider_for_path(source, &path, has_password)
                    else {
                        report.failed_files.push(self.i18n.text_with_two_str(
                            "import-provider-unsupported",
                            "file",
                            &file_name,
                            "source",
                            import_source_label(source),
                        ));
                        continue;
                    };
                    match fs::read(&path) {
                        Ok(bytes) => match self.runtime.block_on(service.import_from_bytes(
                            provider,
                            &bytes,
                            password.as_deref(),
                        )) {
                            Ok(summary) => {
                                apply_import_summary_to_report(&mut report, summary);
                            }
                            Err(err) => {
                                let error = err.to_string();
                                if has_password && import_error_bad_password(&error) {
                                    let message = self.i18n.text("import-wrong-password-feedback");
                                    self.import_feedback = Some(message.clone());
                                    self.state.notification = Some(message);
                                    self.notification_lifetime = NotificationLifetime::default();
                                    cx.notify();
                                    return;
                                }
                                if !has_password
                                    && import_error_needs_password(&error)
                                    && import_source_can_retry_with_password(source)
                                {
                                    self.import_modal_step = ImportModalStep::Password;
                                    self.import_pending_paths = vec![path];
                                    self.import_feedback = None;
                                    self.import_password
                                        .update(cx, |input, cx| input.set_text("", cx));
                                    self.set_import_password_visible(false, cx);
                                    cx.notify();
                                    return;
                                }
                                report.failed_files.push(import_failure_message(
                                    source, &file_name, &error, &self.i18n,
                                ));
                            }
                        },
                        Err(err) => report.failed_files.push(self.i18n.text_with_two_str(
                            "import-read-file-failed",
                            "file",
                            &file_name,
                            "error",
                            &err.to_string(),
                        )),
                    }
                }

                let detail = import_run_detail(&report, &self.i18n);
                self.import_feedback = Some(detail.clone());
                let notification = import_result_notification(&report, &self.i18n);
                if report.imported > 0 {
                    self.import_modal_open = false;
                    self.import_modal_step = ImportModalStep::SourcePicker;
                    self.import_feedback = None;
                    self.import_pending_paths.clear();
                    self.import_password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.set_import_password_visible(false, cx);
                    self.cancel_import_camera_scan();
                    self.reload_after_syncable_local_change(notification, cx);
                    self.notification_lifetime = NotificationLifetime::default();
                } else {
                    self.state.notification = Some(notification);
                    self.notification_lifetime = NotificationLifetime::default();
                }
            }
            Ok(_) => self.import_feedback = Some(self.i18n.text("notification-storage-not-ready")),
            Err(err) => self.import_feedback = Some(err.clone()),
        }
        cx.notify();
    }

    fn choose_export_path(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let password = self.export_password.read(cx).text();
        let confirmation = self.export_password_confirmation.read(cx).text();
        if password.is_empty() {
            self.state.notification = Some(self.i18n.text("export-enter-password-or-without"));
            cx.notify();
            return;
        }
        if password != confirmation {
            self.state.notification = Some(self.i18n.text("export-password-confirmation-mismatch"));
            cx.notify();
            return;
        }
        self.open_export_dialog(window, cx);
    }

    fn choose_export_without_password(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.export_password
            .update(cx, |input, cx| input.set_text("", cx));
        self.export_password_confirmation
            .update(cx, |input, cx| input.set_text("", cx));
        self.set_export_passwords_visible(false, cx);
        self.open_export_dialog(window, cx);
    }

    fn open_export_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let directory = default_dialog_dir();
        let receiver = cx.prompt_for_new_path(&directory, Some("baryon-export.json"));
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = receiver.await;
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| match result {
                        Ok(Ok(Some(path))) => view.export_to_path(path, cx),
                        Ok(Ok(None)) => {
                            cx.notify();
                        }
                        Ok(Err(err)) => {
                            view.state =
                                AuthenticatorAppState::new(AppStatus::Error(err.to_string()));
                            cx.notify();
                        }
                        Err(_) => {
                            view.state = AuthenticatorAppState::new(AppStatus::Error(
                                view.i18n.text("export-dialog-closed"),
                            ));
                            cx.notify();
                        }
                    });
                });
            })
            .detach();
    }

    fn export_to_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let password = self.export_password.read(cx).text();
        let password = (!password.is_empty()).then_some(password);

        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                match self
                    .runtime
                    .block_on(service.export_to_proton_json(password.as_deref()))
                {
                    Ok(json) => match fs::write(&path, json.as_bytes()) {
                        Ok(()) => {
                            self.export_modal_open = false;
                            self.export_password
                                .update(cx, |input, cx| input.set_text("", cx));
                            self.export_password_confirmation
                                .update(cx, |input, cx| input.set_text("", cx));
                            self.set_export_passwords_visible(false, cx);
                            self.state.notification = Some(self.i18n.text_with_str(
                                "export-success",
                                "file",
                                &display_file_name(&path),
                            ));
                        }
                        Err(err) => {
                            self.state = AuthenticatorAppState::new(AppStatus::Error(
                                self.i18n.text_with_str(
                                    "export-write-failed",
                                    "error",
                                    &err.to_string(),
                                ),
                            ));
                        }
                    },
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                    }
                }
            }
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"))
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn choose_backup_directory(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(self.i18n.text("backup-use-folder").into()),
        });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = receiver.await;
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| match result {
                        Ok(Ok(Some(paths))) => {
                            if let Some(path) = paths.into_iter().next() {
                                view.backup_directory = Some(path);
                                cx.notify();
                            }
                        }
                        Ok(Ok(None)) => {
                            cx.notify();
                        }
                        Ok(Err(err)) => {
                            view.state =
                                AuthenticatorAppState::new(AppStatus::Error(err.to_string()));
                            cx.notify();
                        }
                        Err(_) => {
                            view.state = AuthenticatorAppState::new(AppStatus::Error(
                                view.i18n.text("backup-dialog-closed"),
                            ));
                            cx.notify();
                        }
                    });
                });
            })
            .detach();
    }

    fn configure_automatic_backup(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(directory) = self.backup_directory.clone() else {
            self.state.notification = Some(self.i18n.text("backup-choose-folder-first"));
            cx.notify();
            return;
        };
        let password = self.backup_password.read(cx).text();
        let confirmation = self.backup_password_confirmation.read(cx).text();
        if password.is_empty() {
            self.state.notification = Some(self.i18n.text("backup-enter-password"));
            cx.notify();
            return;
        }
        if password != confirmation {
            self.state.notification = Some(self.i18n.text("backup-password-mismatch"));
            cx.notify();
            return;
        }
        let home_dir = match user_home_dir() {
            Ok(path) => path,
            Err(err) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(err));
                cx.notify();
                return;
            }
        };

        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                match self
                    .runtime
                    .block_on(service.configure_automatic_backup(&directory, &password, &home_dir))
                {
                    Ok(()) => {
                        self.backup_modal_open = false;
                        self.refresh_backup_state();
                        self.backup_password
                            .update(cx, |input, cx| input.set_text("", cx));
                        self.backup_password_confirmation
                            .update(cx, |input, cx| input.set_text("", cx));
                        self.state.notification =
                            Some(self.backup_notification(self.i18n.text("backup-configured")));
                    }
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                    }
                }
            }
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"))
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn disable_automatic_backup(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                match self.runtime.block_on(service.disable_automatic_backup()) {
                    Ok(()) => {
                        self.refresh_backup_state();
                        self.backup_modal_open = false;
                        self.backup_password
                            .update(cx, |input, cx| input.set_text("", cx));
                        self.backup_password_confirmation
                            .update(cx, |input, cx| input.set_text("", cx));
                        self.state.notification =
                            Some(self.i18n.text("backup-disabled-notification"));
                    }
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                    }
                }
            }
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"))
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn run_backup_now(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                match self.runtime.block_on(service.run_configured_backup()) {
                    Ok(Some(summary)) => {
                        self.refresh_backup_state();
                        self.state.notification = Some(self.i18n.text_with_two_str(
                            "backup-written",
                            "file",
                            &display_file_name(&summary.path),
                            "count",
                            &summary.pruned.len().to_string(),
                        ));
                    }
                    Ok(None) => {
                        self.state.notification =
                            Some(self.i18n.text("backup-not-configured-notification"))
                    }
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                    }
                }
            }
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"))
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn sign_in_proton(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_proton_sign_in(window, cx);
    }

    fn submit_proton_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let username = self.proton_username.read(cx).text().trim().to_string();
        let password = self.proton_password.read(cx).text();

        if username.is_empty() {
            self.state.notification = Some(self.i18n.text("notification-enter-proton-username"));
            cx.notify();
            return;
        }
        if password.is_empty() {
            self.state.notification = Some(self.i18n.text("notification-enter-proton-password"));
            cx.notify();
            return;
        }

        self.proton_auth_status = ProtonAuthStatus::Busy {
            message: self.i18n.text("notification-signing-in-proton"),
        };
        self.proton_auth_feedback = None;
        self.state.notification = Some(self.i18n.text("notification-signing-in-proton"));
        self.proton_password
            .update(cx, |input, cx| input.set_text("", cx));
        self.proton_second_factor_code
            .update(cx, |input, cx| input.set_text("", cx));

        let service = self.proton_session_service.clone();
        let login_username = username.clone();
        let task = self
            .runtime
            .spawn(async move { service.begin_login(login_username, &password).await });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = match task.await {
                    Ok(result) => result.map_err(|err| err.to_string()),
                    Err(err) => Err(format!("Proton sign-in task failed: {err}")),
                };
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| {
                        view.finish_proton_login(username, result, cx);
                    });
                });
            })
            .detach();
        cx.notify();
    }

    fn finish_proton_login(
        &mut self,
        username: String,
        result: Result<ProtonLoginOutcome, String>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(ProtonLoginOutcome::Ready { session }) => {
                let username = session.username.clone();
                self.proton_session = Some(session);
                self.proton_pending_second_factor = None;
                self.proton_key_unlock_required = false;
                self.proton_auth_status = ProtonAuthStatus::Authenticated { username };
                self.proton_auth_feedback = None;
                self.sync_modal_open = false;
                self.ready_tab = ReadyTab::Tokens;
                self.proton_second_factor_code
                    .update(cx, |input, cx| input.set_text("", cx));
                self.state.notification =
                    Some(self.i18n.text("notification-proton-session-stored"));
                self.start_proton_sync(cx);
            }
            Ok(ProtonLoginOutcome::NeedsSecondFactor { pending }) => {
                self.proton_session = None;
                self.proton_pending_second_factor = Some(pending);
                self.proton_key_unlock_required = false;
                self.proton_auth_status = ProtonAuthStatus::AwaitingSecondFactor { username };
                self.proton_auth_feedback = None;
                self.state.notification =
                    Some(self.i18n.text("notification-enter-proton-2fa-full"));
            }
            Err(message) => {
                self.proton_session = None;
                self.proton_pending_second_factor = None;
                self.proton_key_unlock_required = false;
                self.proton_auth_status = ProtonAuthStatus::Error {
                    message: message.clone(),
                };
                self.proton_auth_feedback = None;
                self.state.notification = Some(self.i18n.text_with_str(
                    "notification-proton-signin-failed",
                    "message",
                    &message,
                ));
            }
        }
        cx.notify();
    }

    fn verify_proton_second_factor(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_proton_second_factor(window, cx);
    }

    fn submit_proton_second_factor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut pending) = self.proton_pending_second_factor.take() else {
            self.state.notification =
                Some(self.i18n.text("notification-start-proton-signin-first"));
            cx.notify();
            return;
        };
        let code = self
            .proton_second_factor_code
            .read(cx)
            .text()
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect::<String>();
        if code.is_empty() {
            self.proton_pending_second_factor = Some(pending);
            let message = self.i18n.text("notification-enter-proton-2fa");
            self.proton_auth_feedback = Some(message.clone());
            self.state.notification = Some(message);
            cx.notify();
            return;
        }
        let username = match &self.proton_auth_status {
            ProtonAuthStatus::AwaitingSecondFactor { username } => username.clone(),
            _ => self.i18n.text("proton-account-fallback"),
        };

        self.proton_auth_status = ProtonAuthStatus::Busy {
            message: self.i18n.text("notification-verifying-proton-2fa"),
        };
        self.proton_auth_feedback = None;
        self.state.notification = Some(self.i18n.text("notification-verifying-proton-2fa"));

        let service = self.proton_session_service.clone();
        let task = self.runtime.spawn(async move {
            match service.complete_second_factor(&mut pending, code).await {
                Ok(session) => ProtonSecondFactorTaskResult::Ready(session),
                Err(err) => ProtonSecondFactorTaskResult::Failed {
                    pending,
                    username,
                    message: err.to_string(),
                },
            }
        });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = task
                    .await
                    .map_err(|err| format!("Proton 2FA task failed: {err}"));
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| {
                        view.finish_proton_second_factor(result, cx);
                    });
                });
            })
            .detach();
        cx.notify();
    }

    fn finish_proton_second_factor(
        &mut self,
        result: Result<ProtonSecondFactorTaskResult, String>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(ProtonSecondFactorTaskResult::Ready(session)) => {
                let username = session.username.clone();
                self.proton_session = Some(session);
                self.proton_pending_second_factor = None;
                self.proton_key_unlock_required = false;
                self.proton_auth_status = ProtonAuthStatus::Authenticated { username };
                self.proton_auth_feedback = None;
                self.sync_modal_open = false;
                self.ready_tab = ReadyTab::Tokens;
                self.proton_second_factor_code
                    .update(cx, |input, cx| input.set_text("", cx));
                self.state.notification = Some(self.i18n.text("notification-proton-2fa-accepted"));
                self.start_proton_sync(cx);
            }
            Ok(ProtonSecondFactorTaskResult::Failed {
                pending,
                username,
                message,
            }) => {
                let compact_error = compact_notification_error(&message, &self.i18n);
                tracing::warn!(
                    second_factor_accepted = pending.second_factor_was_accepted(),
                    error = %compact_error,
                    "Proton two-factor sign-in failed"
                );

                if pending.second_factor_was_accepted() {
                    let session = pending.into_session();
                    let username = session.username.clone();
                    self.proton_session = Some(session);
                    self.proton_pending_second_factor = None;
                    self.proton_key_unlock_required = requires_proton_key_unlock(&message);
                    self.proton_auth_status = ProtonAuthStatus::Authenticated { username };
                    let feedback = if self.proton_key_unlock_required {
                        proton_key_unlock_failure_notification(&message, &self.i18n)
                    } else {
                        self.i18n.text_with_str(
                            "notification-proton-2fa-accepted-setup-failed",
                            "message",
                            &compact_error,
                        )
                    };
                    self.proton_auth_feedback = Some(feedback.clone());
                    self.state.notification = Some(feedback);
                } else {
                    self.proton_session = None;
                    self.proton_pending_second_factor = Some(pending);
                    self.proton_key_unlock_required = false;
                    self.proton_auth_status = ProtonAuthStatus::AwaitingSecondFactor { username };
                    let feedback = self.i18n.text_with_str(
                        "notification-proton-2fa-failed",
                        "message",
                        &compact_error,
                    );
                    self.proton_auth_feedback = Some(feedback.clone());
                    self.state.notification = Some(feedback);
                }
            }
            Err(message) => {
                self.proton_session = None;
                self.proton_pending_second_factor = None;
                self.proton_key_unlock_required = false;
                self.proton_auth_status = ProtonAuthStatus::Error {
                    message: message.clone(),
                };
                self.proton_auth_feedback = None;
                self.state.notification = Some(message);
            }
        }
        cx.notify();
    }

    fn cancel_proton_second_factor(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.proton_pending_second_factor = None;
        self.proton_key_unlock_required = false;
        self.proton_auth_status = ProtonAuthStatus::SignedOut;
        self.proton_auth_feedback = None;
        self.proton_second_factor_code
            .update(cx, |input, cx| input.set_text("", cx));
        self.state.notification = Some(self.i18n.text("notification-proton-signin-cancelled"));
        cx.notify();
    }

    fn toggle_proton_sync(
        &mut self,
        event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.proton_sync_in_progress
            || matches!(self.proton_auth_status, ProtonAuthStatus::Busy { .. })
        {
            self.state.notification = Some(self.i18n.text("notification-device-sync-busy"));
            cx.notify();
            return;
        }

        match self.proton_auth_status {
            ProtonAuthStatus::SignedOut | ProtonAuthStatus::AwaitingSecondFactor { .. } => {
                self.open_sync_modal(event, window, cx)
            }
            ProtonAuthStatus::Authenticated { .. } => self.sign_out_proton(event, window, cx),
            ProtonAuthStatus::Error { .. } if self.proton_session.is_some() => {
                self.sign_out_proton(event, window, cx)
            }
            ProtonAuthStatus::Error { .. } => self.open_sync_modal(event, window, cx),
            ProtonAuthStatus::Busy { .. } => {}
        }
    }

    fn sign_out_proton(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let service = match self.service.clone() {
            Ok(service) if service.is_ready() => service,
            Ok(_) => {
                self.state.notification = Some(
                    self.i18n
                        .text("notification-unlock-storage-before-disabling-sync"),
                );
                cx.notify();
                return;
            }
            Err(err) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(err));
                cx.notify();
                return;
            }
        };

        self.proton_pending_second_factor = None;
        self.proton_key_unlock_required = false;
        self.proton_sync_queued = false;
        self.proton_auth_feedback = None;
        self.proton_auth_status = ProtonAuthStatus::Busy {
            message: self.i18n.text("notification-sync-disabled"),
        };
        self.state.notification = Some(self.i18n.text("notification-sync-disabled"));
        self.proton_second_factor_code
            .update(cx, |input, cx| input.set_text("", cx));

        let session_service = self.proton_session_service.clone();
        let session = self.proton_session.clone();
        let task = self.runtime.spawn(async move {
            let mut report = ProtonSyncDisableReport::default();
            if let Some(mut session) = session {
                report.final_sync_attempted = true;
                report.final_sync_completed = service.sync_with_proton(&mut session).await.is_ok();
                report.remote_sign_out_completed =
                    session.end_from_session().await.unwrap_or(false);
            }
            service
                .disconnect_proton_sync_state()
                .await
                .map_err(|err| format!("failed to clear local Proton sync state: {err}"))?;
            session_service
                .sign_out()
                .map_err(|err| format!("failed to remove Proton session: {err}"))?;
            Ok::<_, String>(report)
        });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = match task.await {
                    Ok(result) => result,
                    Err(err) => Err(format!("Proton sync-disable task failed: {err}")),
                };
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| {
                        view.finish_proton_sign_out(result, cx);
                    });
                });
            })
            .detach();
        cx.notify();
    }

    fn local_service_ready(&self) -> bool {
        matches!(self.service.as_ref(), Ok(service) if service.is_ready())
    }

    fn request_automatic_proton_sync(
        &mut self,
        started_notification: Option<String>,
        cx: &mut Context<Self>,
    ) {
        match auto_proton_sync_action(
            self.proton_session.is_some(),
            self.local_service_ready(),
            self.proton_sync_in_progress,
        ) {
            AutoProtonSyncAction::Skip => {
                tracing::debug!(
                    has_session = self.proton_session.is_some(),
                    storage_ready = self.local_service_ready(),
                    "automatic Proton Authenticator sync skipped"
                );
            }
            AutoProtonSyncAction::Start => {
                self.start_proton_sync_with_notification(started_notification, cx);
            }
            AutoProtonSyncAction::Queue => {
                self.proton_sync_queued = true;
                tracing::debug!("automatic Proton Authenticator sync queued");
            }
        }
    }

    fn start_proton_sync(&mut self, cx: &mut Context<Self>) {
        self.start_proton_sync_with_notification(
            Some(self.i18n.text("notification-proton-sync-started")),
            cx,
        );
    }

    fn start_proton_sync_with_notification(
        &mut self,
        started_notification: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.proton_sync_in_progress {
            self.state.notification =
                Some(self.i18n.text("notification-proton-sync-already-running"));
            return;
        }
        let Some(session) = self.proton_session.clone() else {
            self.state.notification =
                Some(self.i18n.text("notification-sign-in-proton-before-syncing"));
            return;
        };
        let service = match self.service.clone() {
            Ok(service) if service.is_ready() => service,
            Ok(_) => {
                self.state.notification =
                    Some(self.i18n.text("notification-unlock-storage-before-syncing"));
                return;
            }
            Err(err) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(err));
                return;
            }
        };

        self.proton_sync_in_progress = true;
        self.state.status = AppStatus::Syncing;
        if let Some(notification) = started_notification {
            self.state.notification = Some(notification);
        }
        tracing::info!("starting Proton Authenticator sync");

        let task = self.runtime.spawn(async move {
            let mut session = session;
            service.sync_with_proton(&mut session).await
        });
        cx.spawn(async move |view: WeakEntity<RootView>, cx: &mut AsyncApp| {
            let result = match task.await {
                Ok(result) => result.map_err(ProtonSyncTaskError::Sync),
                Err(err) => Err(ProtonSyncTaskError::Task(format!(
                    "Proton sync task failed: {err}"
                ))),
            };
            let _ = view.update(cx, |view, cx| {
                view.finish_proton_sync(result, cx);
            });
        })
        .detach();
    }

    fn sync_proton_now(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_proton_sync(cx);
        cx.notify();
    }

    fn finish_proton_sync(
        &mut self,
        result: Result<SyncSummary, ProtonSyncTaskError>,
        cx: &mut Context<Self>,
    ) {
        self.proton_sync_in_progress = false;
        let run_queued_sync = match result {
            Ok(summary) => {
                tracing::info!(
                    remote_keys_created = summary.remote_keys_created,
                    skipped_remote_keys = summary.skipped_remote_keys,
                    fetched_remote_entries = summary.fetched_remote_entries,
                    skipped_remote_entries = summary.skipped_remote_entries,
                    duplicate_remote_entries = summary.duplicate_remote_entries,
                    local_upserts = summary.local_upserts,
                    local_deletes = summary.local_deletes,
                    remote_creates = summary.remote_creates,
                    remote_updates = summary.remote_updates,
                    remote_deletes = summary.remote_deletes,
                    remote_reorders = summary.remote_reorders,
                    pending_order_retained = summary.pending_order_retained,
                    "Proton Authenticator sync completed"
                );
                if let Some(session) = self.proton_session.as_ref() {
                    self.proton_auth_status = ProtonAuthStatus::Authenticated {
                        username: session.username.clone(),
                    };
                }
                self.proton_auth_feedback = None;
                self.proton_key_unlock_required = false;
                self.sync_modal_open = false;
                self.ready_tab = ReadyTab::Tokens;
                self.reload_current_items(sync_summary_message(&summary, &self.i18n));
                true
            }
            Err(error) => {
                let message = error.to_string();
                tracing::warn!(error = %message, "Proton Authenticator sync failed");
                if error.requires_reauthentication() {
                    if let Some(session) = self.proton_session.as_ref() {
                        self.proton_username
                            .update(cx, |input, cx| input.set_text(&session.username, cx));
                    }

                    let feedback = self.i18n.text("notification-proton-session-restore-failed");
                    let feedback = match self.proton_session_service.forget_expired_session() {
                        Ok(()) => feedback,
                        Err(err) => {
                            tracing::warn!(
                                %err,
                                "failed to remove expired Proton session credentials"
                            );
                            self.i18n.text_with_two_str(
                                "notification-proton-session-clear-failed",
                                "message",
                                &feedback,
                                "error",
                                &compact_notification_error(&err.to_string(), &self.i18n),
                            )
                        }
                    };

                    self.proton_session = None;
                    self.proton_pending_second_factor = None;
                    self.proton_key_unlock_required = false;
                    self.proton_sync_queued = false;
                    self.proton_auth_status = ProtonAuthStatus::Error {
                        message: feedback.clone(),
                    };
                    self.proton_auth_feedback = None;
                    self.sync_modal_open = true;
                    self.ready_tab = ReadyTab::Settings;
                    self.proton_password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.proton_second_factor_code
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.proton_key_password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.refresh_codes(Some(feedback));
                } else if requires_proton_key_unlock(&message) {
                    self.proton_key_unlock_required = true;
                    self.sync_modal_open = true;
                    self.ready_tab = ReadyTab::Settings;
                    self.proton_key_password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.refresh_codes(Some(
                        self.i18n.text("notification-sync-key-unlock-required"),
                    ));
                } else {
                    self.refresh_codes(Some(self.i18n.text_with_str(
                        "notification-proton-sync-failed",
                        "message",
                        &message,
                    )));
                }
                false
            }
        };

        if self.proton_sync_queued {
            self.proton_sync_queued = false;
            if run_queued_sync {
                self.request_automatic_proton_sync(None, cx);
            }
        }
        cx.notify();
    }

    fn unlock_proton_keys(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_proton_key_unlock(window, cx);
    }

    fn submit_proton_key_unlock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut session) = self.proton_session.clone() else {
            self.state.notification = Some(
                self.i18n
                    .text("notification-sign-in-proton-before-unlocking-keys"),
            );
            cx.notify();
            return;
        };
        let password = self.proton_key_password.read(cx).text();
        if password.is_empty() {
            self.state.notification = Some(
                self.i18n
                    .text("notification-enter-proton-password-unlock-keys"),
            );
            self.autofocused_password_prompt = None;
            cx.notify();
            return;
        }

        self.proton_auth_status = ProtonAuthStatus::Busy {
            message: self.i18n.text("notification-unlocking-proton-keys"),
        };
        self.proton_auth_feedback = None;
        self.state.notification = Some(self.i18n.text("notification-unlocking-proton-keys"));
        self.proton_key_password
            .update(cx, |input, cx| input.set_text("", cx));

        let service = self.proton_session_service.clone();
        let task = self.runtime.spawn(async move {
            service
                .unlock_account_keys(&mut session, &password)
                .await
                .map(|_| session)
                .map_err(|err| err.to_string())
        });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = match task.await {
                    Ok(result) => result,
                    Err(err) => Err(format!("Proton key-unlock task failed: {err}")),
                };
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| {
                        view.finish_proton_key_unlock(result, cx);
                    });
                });
            })
            .detach();
        cx.notify();
    }

    fn finish_proton_key_unlock(
        &mut self,
        result: Result<ProtonAPISession, String>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(session) => {
                let username = session.username.clone();
                self.proton_session = Some(session);
                self.proton_key_unlock_required = false;
                self.proton_auth_status = ProtonAuthStatus::Authenticated { username };
                self.proton_auth_feedback = None;
                self.state.notification = Some(self.i18n.text("notification-proton-keys-unlocked"));
                self.start_proton_sync(cx);
            }
            Err(message) => {
                tracing::warn!("Proton key unlock failed: {message}");
                let username = self
                    .proton_session
                    .as_ref()
                    .map(|session| session.username.clone())
                    .unwrap_or_else(|| self.i18n.text("proton-account-fallback"));
                self.proton_key_unlock_required = true;
                self.proton_auth_status = ProtonAuthStatus::Authenticated { username };
                let feedback = proton_key_unlock_failure_notification(&message, &self.i18n);
                self.proton_auth_feedback = Some(feedback.clone());
                self.state.notification = Some(feedback);
                self.autofocused_password_prompt = None;
            }
        }
        cx.notify();
    }

    fn finish_proton_sign_out(
        &mut self,
        result: Result<ProtonSyncDisableReport, String>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(report) => {
                self.proton_session = None;
                self.proton_pending_second_factor = None;
                self.proton_key_unlock_required = false;
                self.proton_auth_status = ProtonAuthStatus::SignedOut;
                self.proton_auth_feedback = None;
                self.sync_modal_open = false;
                let mut parts = vec![self.i18n.text("notification-sync-disabled")];
                if report.final_sync_attempted && !report.final_sync_completed {
                    parts.push(self.i18n.text("notification-final-sync-did-not-complete"));
                }
                if report.final_sync_attempted && !report.remote_sign_out_completed {
                    parts.push(
                        self.i18n
                            .text("notification-remote-session-revoke-did-not-complete"),
                    );
                }
                self.reload_current_items(format!("{}.", parts.join("; ")));
            }
            Err(message) => {
                self.proton_auth_status = ProtonAuthStatus::Error {
                    message: message.clone(),
                };
                self.refresh_codes(Some(self.i18n.text_with_str(
                    "notification-disable-sync-failed",
                    "message",
                    &message,
                )));
            }
        }
        cx.notify();
    }

    fn copy_code_to_clipboard(&mut self, code: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
        cx.write_to_primary(ClipboardItem::new_string(code));
        self.copied_code(cx);
    }

    fn copied_code(&mut self, cx: &mut Context<Self>) {
        self.notification_lifetime = NotificationLifetime::default();
        self.state.notification = Some(self.i18n.text("notification-code-copied"));
        cx.notify();
    }
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let ui_font_family =
            preferred_ui_font_family_for_language(self.language, &self.available_font_names);
        self.focus_password_prompt_if_needed(window, cx);
        let sync_modal = self.sync_modal_open.then(|| {
            sync_auth_modal(
                theme,
                ProtonSyncPanelProps {
                    status: &self.proton_auth_status,
                    has_session: self.proton_session.is_some(),
                    sync_in_progress: self.proton_sync_in_progress,
                    key_unlock_required: self.proton_key_unlock_required,
                    feedback: self.proton_auth_feedback.as_deref(),
                    username: self.proton_username.clone(),
                    password: self.proton_password.clone(),
                    second_factor_code: self.proton_second_factor_code.clone(),
                    key_password: self.proton_key_password.clone(),
                },
                &self.i18n,
                cx,
            )
            .into_any_element()
        });
        let import_modal = self.import_modal_open.then(|| {
            import_modal(
                theme,
                self.import_source,
                self.import_modal_step,
                self.import_feedback.as_deref(),
                self.import_password.clone(),
                self.import_password_visible,
                self.import_camera_scanning,
                self.import_camera_preview.clone(),
                &self.i18n,
                cx,
            )
            .into_any_element()
        });
        let export_modal = self.export_modal_open.then(|| {
            export_modal(
                theme,
                self.export_password.clone(),
                self.export_password_confirmation.clone(),
                self.export_passwords_visible,
                &self.i18n,
                cx,
            )
            .into_any_element()
        });
        let backup_modal = self.backup_modal_open.then(|| {
            backup_modal(
                theme,
                self.backup_password.clone(),
                self.backup_password_confirmation.clone(),
                self.backup_directory.clone(),
                &self.i18n,
                cx,
            )
            .into_any_element()
        });
        let lock_modal = self.lock_modal_open.then(|| {
            lock_modal(
                theme,
                self.lock_password.clone(),
                self.lock_password_confirmation.clone(),
                &self.i18n,
                cx,
            )
            .into_any_element()
        });
        let add_modal = self
            .add_form
            .as_ref()
            .map(|form| add_form_modal(theme, form, &self.i18n, cx).into_any_element());

        let content: AnyElement = match &self.state.status {
            AppStatus::NeedsFallbackConsent { reason } => centered_screen(
                fallback_consent(theme, reason.clone(), &self.i18n, cx).into_any_element(),
            )
            .into_any_element(),
            AppStatus::Error(message) => centered_screen(
                fatal_error_panel(theme, message.clone(), &self.i18n, cx).into_any_element(),
            )
            .into_any_element(),
            AppStatus::Locked => {
                let (failed_attempts, max_attempts) = self
                    .service
                    .as_ref()
                    .map(|service| {
                        (
                            service.failed_unlock_attempts(),
                            service.max_failed_unlock_attempts(),
                        )
                    })
                    .unwrap_or((0, 0));
                centered_screen(
                    unlock_panel(
                        theme,
                        self.unlock_password.clone(),
                        self.unlock_password_visible,
                        failed_attempts,
                        max_attempts,
                        self.biometric_unlock_enabled,
                        self.biometric_unlock_busy,
                        &self.i18n,
                        cx,
                    )
                    .into_any_element(),
                )
                .into_any_element()
            }
            _ => {
                let language_select = self.language_select_state(window, cx);
                let theme_mode_select = self.theme_mode_select_state(window, cx);
                let digit_style_select = self.digit_style_select_state(window, cx);
                main_content(
                    theme,
                    MainContentProps {
                        state: &self.state,
                        search_input: self.search_input.clone(),
                        token_grid_scroll_handle: self.token_grid_scroll_handle.clone(),
                        proton_status: &self.proton_auth_status,
                        sync_in_progress: self.proton_sync_in_progress,
                        sync_enabled: proton_sync_toggle_checked(
                            &self.proton_auth_status,
                            self.proton_session.is_some(),
                        ),
                        selected_item_id: self.selected_item_id.as_deref(),
                        hide_codes: self.hide_codes,
                        digit_style: self.digit_style,
                        animate_codes: self.animate_codes,
                        active_tab: self.ready_tab,
                        i18n: &self.i18n,
                        settings: SettingsPageProps {
                            proton: ProtonSyncPanelProps {
                                status: &self.proton_auth_status,
                                has_session: self.proton_session.is_some(),
                                sync_in_progress: self.proton_sync_in_progress,
                                key_unlock_required: self.proton_key_unlock_required,
                                feedback: self.proton_auth_feedback.as_deref(),
                                username: self.proton_username.clone(),
                                password: self.proton_password.clone(),
                                second_factor_code: self.proton_second_factor_code.clone(),
                                key_password: self.proton_key_password.clone(),
                            },
                            backup_directory: self.backup_directory.clone(),
                            last_backup_epoch: self.last_backup_epoch,
                            storage_key_source: self.storage_key_source,
                            biometric_unlock_enabled: self.biometric_unlock_enabled,
                            biometric_unlock_busy: self.biometric_unlock_busy,
                            theme_mode: self.theme_mode,
                            hide_codes: self.hide_codes,
                            privacy_hide_inactive: self.privacy_hide_inactive,
                            digit_style: self.digit_style,
                            animate_codes: self.animate_codes,
                            language: self.language,
                            language_select,
                            theme_mode_select,
                            digit_style_select,
                            i18n: &self.i18n,
                            scroll_handle: self.settings_scroll_handle.clone(),
                        },
                    },
                    cx,
                )
                .into_any_element()
            }
        };
        self.sync_notification_layer(window, cx);
        self.sync_component_dialog_layer(window, cx);
        let component_dialog_layer = ComponentRoot::render_dialog_layer(window, cx);
        let component_notification_layer = ComponentRoot::render_notification_layer(window, cx);
        let privacy_overlay = privacy_overlay_visible(
            self.privacy_hide_inactive,
            self.window_active,
            &self.state.status,
        )
        .then(|| privacy_protection_overlay(theme, &self.i18n).into_any_element());

        div()
            .size_full()
            .relative()
            .id("root")
            .key_context(BARYON_ROOT_CONTEXT)
            .when_some(ui_font_family, |this, font_family| {
                this.font_family(font_family)
            })
            .on_action(cx.listener(Self::shortcut_new_entry))
            .on_action(cx.listener(Self::shortcut_focus_search))
            .on_action(cx.listener(Self::shortcut_open_settings))
            .on_action(cx.listener(Self::shortcut_open_import))
            .on_action(cx.listener(Self::shortcut_open_export))
            .on_action(cx.listener(Self::shortcut_copy_selected_token))
            .on_action(cx.listener(Self::shortcut_delete_selected_token))
            .on_action(cx.listener(Self::shortcut_cancel))
            .on_action(cx.listener(Self::shortcut_submit_active_form))
            .on_action(cx.listener(Self::shortcut_focus_next_field))
            .on_action(cx.listener(Self::shortcut_focus_previous_field))
            .bg(theme.background)
            .text_color(theme.text)
            .flex()
            .flex_col()
            .child(content)
            .children(sync_modal)
            .children(import_modal)
            .children(export_modal)
            .children(backup_modal)
            .children(lock_modal)
            .children(add_modal)
            .children(component_dialog_layer)
            .children(component_notification_layer)
            .children(privacy_overlay)
    }
}

struct MainContentProps<'a> {
    state: &'a AuthenticatorAppState,
    search_input: Entity<TextInput>,
    token_grid_scroll_handle: ScrollHandle,
    proton_status: &'a ProtonAuthStatus,
    sync_in_progress: bool,
    sync_enabled: bool,
    selected_item_id: Option<&'a str>,
    hide_codes: bool,
    digit_style: DigitStyle,
    animate_codes: bool,
    active_tab: ReadyTab,
    i18n: &'a I18n,
    settings: SettingsPageProps<'a>,
}

struct SettingsPageProps<'a> {
    proton: ProtonSyncPanelProps<'a>,
    backup_directory: Option<PathBuf>,
    last_backup_epoch: Option<i64>,
    storage_key_source: Option<StorageKeySource>,
    biometric_unlock_enabled: bool,
    biometric_unlock_busy: bool,
    theme_mode: ThemeMode,
    hide_codes: bool,
    privacy_hide_inactive: bool,
    digit_style: DigitStyle,
    animate_codes: bool,
    language: LanguagePreference,
    language_select: Entity<SelectState<Vec<LanguageSelectItem>>>,
    theme_mode_select: Entity<SelectState<Vec<ThemeModeSelectItem>>>,
    digit_style_select: Entity<SelectState<Vec<DigitStyleSelectItem>>>,
    i18n: &'a I18n,
    scroll_handle: ScrollHandle,
}

struct ProtonSyncPanelProps<'a> {
    status: &'a ProtonAuthStatus,
    has_session: bool,
    sync_in_progress: bool,
    key_unlock_required: bool,
    feedback: Option<&'a str>,
    username: Entity<TextInput>,
    password: Entity<TextInput>,
    second_factor_code: Entity<TextInput>,
    key_password: Entity<TextInput>,
}

fn main_content(
    theme: Theme,
    props: MainContentProps<'_>,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let active_content = match props.active_tab {
        ReadyTab::Tokens => tokens_page(theme, &props, cx).into_any_element(),
        ReadyTab::Settings => settings_page(theme, &props.settings, cx).into_any_element(),
    };

    div()
        .size_full()
        .flex()
        .child(left_sidebar(theme, props.active_tab, props.i18n, cx))
        .child(div().flex_1().min_w_0().size_full().child(active_content))
}

fn left_sidebar(
    theme: Theme,
    active_tab: ReadyTab,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    div()
        .id("left-sidebar")
        .w(px(READY_SIDEBAR_WIDTH))
        .h_full()
        .flex_shrink_0()
        .border_r_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .p(px(6.0))
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .child(sidebar_button(
            theme,
            i18n.text("nav-codes"),
            ReadyTab::Tokens.label(),
            LucideIcon::KeyRound,
            active_tab == ReadyTab::Tokens,
            cx.listener(RootView::select_tokens),
        ))
        .child(sidebar_button(
            theme,
            i18n.text("nav-settings"),
            ReadyTab::Settings.label(),
            LucideIcon::Settings,
            active_tab == ReadyTab::Settings,
            cx.listener(RootView::select_settings),
        ))
}

fn tokens_page(
    theme: Theme,
    props: &MainContentProps<'_>,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let has_items = !props.state.items.is_empty();
    let search_active = !props.state.search_query.is_empty();
    let drag_enabled =
        has_items && props.state.items.len() > 1 && !search_active && !props.sync_in_progress;
    let cards = props
        .state
        .items
        .iter()
        .map(|item| {
            let selected = props.selected_item_id.is_some_and(|id| id == item.id);
            item_card(
                theme,
                TokenCardProps {
                    item,
                    selected,
                    hide_codes: props.hide_codes,
                    digit_style: props.digit_style,
                    animate_codes: props.animate_codes,
                    search_query: &props.state.search_query,
                    i18n: props.i18n,
                    drag_enabled,
                    syncing: item_sync_indicator_enabled(
                        props.sync_enabled,
                        item.has_sync_metadata,
                    ),
                },
                cx,
            )
            .into_any_element()
        })
        .collect::<Vec<_>>();
    let nav_status = nav_sync_status(props.proton_status, props.sync_in_progress, props.i18n);

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap_2()
                .px(px(24.0))
                .py(px(16.0))
                .child(primary_button_with_id(
                    "add-token",
                    props.i18n.text("action-add"),
                    cx.listener(RootView::open_add_form),
                ))
                .child(
                    div()
                        .flex_1()
                        .max_w(px(420.0))
                        .min_w_0()
                        .child(props.search_input.clone()),
                )
                .children(search_active.then(|| {
                    icon_button(
                        theme,
                        LucideIcon::X,
                        props.i18n.text("action-clear-search"),
                        cx.listener(RootView::clear_search),
                    )
                }))
                .children(nav_status.map(|status| {
                    div()
                        .text_color(theme.muted_text)
                        .text_size(px(13.0))
                        .whitespace_nowrap()
                        .child(status)
                })),
        )
        .when(!has_items, |this| {
            this.child(empty_state_panel(theme, search_active, props.i18n, cx))
        })
        .when(has_items, |this| {
            this.child(
                div()
                    .id("items-grid")
                    .flex_1()
                    .overflow_y_scroll()
                    .track_scroll(&props.token_grid_scroll_handle)
                    .on_drag_move(cx.listener(RootView::autoscroll_token_grid))
                    .scrollbar_width(px(TOKEN_GRID_SCROLLBAR_WIDTH))
                    .pl(px(TOKEN_GRID_LEFT_PADDING))
                    .pr(px(TOKEN_GRID_RIGHT_PADDING))
                    .pb(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .gap(px(TOKEN_GRID_GAP))
                            .children(cards),
                    ),
            )
        })
}

fn nav_sync_status(
    status: &ProtonAuthStatus,
    sync_in_progress: bool,
    i18n: &I18n,
) -> Option<String> {
    if sync_in_progress {
        return Some(i18n.text("status-syncing"));
    }

    match status {
        ProtonAuthStatus::Authenticated { .. } => Some(i18n.text("status-connected")),
        ProtonAuthStatus::AwaitingSecondFactor { .. } => Some(i18n.text("status-2fa-required")),
        ProtonAuthStatus::Error { .. } => Some(i18n.text("status-sync-error")),
        ProtonAuthStatus::Busy { message } => Some(message.clone()),
        ProtonAuthStatus::SignedOut => None,
    }
}

fn empty_state_panel(
    theme: Theme,
    search_active: bool,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let title = if search_active {
        i18n.text("empty-search-title")
    } else {
        i18n.text("empty-vault-title")
    };
    let message = if search_active {
        i18n.text("empty-search-message")
    } else {
        i18n.text("empty-vault-message")
    };

    div().flex_1().flex().items_center().justify_center().child(
        div()
            .w(px(360.0))
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .text_color(theme.text)
            .children((!search_active).then(|| baryon_app_icon(64.0, 0.88)))
            .child(div().text_xl().child(title))
            .child(div().text_color(theme.muted_text).child(message))
            .when(!search_active, |this| {
                this.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(primary_button_with_id(
                            "empty-create-new-code",
                            i18n.text("action-create-new-code"),
                            cx.listener(RootView::open_add_form),
                        ))
                        .child(secondary_button_with_id(
                            "empty-import",
                            i18n.text("action-import"),
                            cx.listener(RootView::open_import_modal),
                        )),
                )
            }),
    )
}

fn centered_screen(panel: AnyElement) -> impl IntoElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .child(panel)
}

fn privacy_overlay_visible(enabled: bool, window_active: bool, status: &AppStatus) -> bool {
    enabled
        && !window_active
        && matches!(
            status,
            AppStatus::Locked | AppStatus::Ready | AppStatus::Syncing
        )
}

fn privacy_protection_overlay(theme: Theme, i18n: &I18n) -> impl IntoElement {
    div()
        .id("privacy-protection-overlay")
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .bg(theme.background)
        .text_color(theme.text)
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .child(
            div()
                .max_w(px(360.0))
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .text_center()
                .child(
                    div()
                        .text_color(theme.muted_text)
                        .child(lucide_icon(LucideIcon::EyeOff, 24.0)),
                )
                .child(div().text_lg().child(i18n.text("privacy-overlay-title")))
                .child(
                    div()
                        .text_color(theme.muted_text)
                        .line_height(px(20.0))
                        .child(i18n.text("privacy-overlay-message")),
                ),
        )
}

fn settings_page(
    theme: Theme,
    props: &SettingsPageProps<'_>,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let i18n = props.i18n;
    let theme_detail = i18n.text_with_str(
        "settings-current-value",
        "value",
        &theme_mode_label(props.theme_mode, i18n),
    );
    let digit_detail = i18n.text_with_str(
        "settings-current-value",
        "value",
        &digit_style_label(props.digit_style, i18n),
    );
    let language_detail = i18n.text_with_str(
        "settings-language-detail",
        "value",
        &language_preference_label(props.language, i18n),
    );
    let backup_directory = props
        .backup_directory
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| i18n.text("settings-no-backup-folder"));
    let backup_detail = backup_settings_detail(
        props.backup_directory.as_ref(),
        props.last_backup_epoch,
        unix_now() as i64,
        i18n,
    );
    let mut backup_rows = vec![
        settings_row(
            theme,
            i18n.text("settings-automatic-backups"),
            backup_detail,
            settings_switch(
                "automatic-backup-toggle",
                props.backup_directory.is_some(),
                false,
                cx.listener(RootView::toggle_automatic_backup),
            )
            .into_any_element(),
        )
        .into_any_element(),
    ];
    if props.backup_directory.is_some() {
        backup_rows.push(
            settings_row(
                theme,
                i18n.text("settings-backup-folder"),
                backup_directory,
                secondary_button_with_id(
                    "backup-folder-change",
                    i18n.text("action-change"),
                    cx.listener(RootView::open_backup_modal),
                )
                .into_any_element(),
            )
            .into_any_element(),
        );
    }

    let scroll_content = div()
        .id("settings-page-scroll")
        .size_full()
        .overflow_y_scroll()
        .scrollbar_width(px(8.0))
        .track_scroll(&props.scroll_handle)
        .child(
            div()
                .w_full()
                .max_w(px(900.0))
                .p(px(24.0))
                .pr(px(32.0))
                .flex()
                .flex_col()
                .gap_3()
                .child(div().text_xl().child(i18n.text("settings-title")))
                .children(
                    (props.storage_key_source == Some(StorageKeySource::Fallback))
                        .then(|| fallback_storage_warning(theme, i18n, cx).into_any_element()),
                )
                .child(settings_section(
                    theme,
                    i18n.text("settings-security"),
                    vec![
                        sync_settings_row(theme, &props.proton, i18n, cx).into_any_element(),
                        settings_row(
                            theme,
                            i18n.text("settings-app-lock"),
                            app_lock_detail(props.storage_key_source, i18n),
                            app_lock_selector(theme, props.storage_key_source, i18n, cx)
                                .into_any_element(),
                        )
                        .into_any_element(),
                        biometric_unlock_row(
                            theme,
                            props.storage_key_source,
                            props.biometric_unlock_enabled,
                            props.biometric_unlock_busy,
                            i18n,
                            cx,
                        )
                        .into_any_element(),
                        settings_row(
                            theme,
                            i18n.text("settings-hide-codes"),
                            i18n.text("settings-hide-codes-detail"),
                            settings_switch(
                                "hide-codes-toggle",
                                props.hide_codes,
                                false,
                                cx.listener(RootView::toggle_hide_codes),
                            )
                            .into_any_element(),
                        )
                        .into_any_element(),
                        settings_row(
                            theme,
                            i18n.text("settings-privacy-protection"),
                            i18n.text("settings-privacy-protection-detail"),
                            settings_switch(
                                "privacy-hide-inactive-toggle",
                                props.privacy_hide_inactive,
                                false,
                                cx.listener(RootView::toggle_privacy_hide_inactive),
                            )
                            .into_any_element(),
                        )
                        .into_any_element(),
                    ],
                ))
                .child(settings_section(
                    theme,
                    i18n.text("settings-backups"),
                    backup_rows,
                ))
                .child(settings_section(
                    theme,
                    i18n.text("settings-appearance"),
                    vec![
                        settings_row(
                            theme,
                            i18n.text("settings-language"),
                            language_detail,
                            language_selector(props.language_select.clone()).into_any_element(),
                        )
                        .into_any_element(),
                        settings_row(
                            theme,
                            i18n.text("settings-theme"),
                            theme_detail,
                            theme_mode_selector(props.theme_mode_select.clone()).into_any_element(),
                        )
                        .into_any_element(),
                        settings_row(
                            theme,
                            i18n.text("settings-digit-style"),
                            digit_detail,
                            digit_style_selector(props.digit_style_select.clone())
                                .into_any_element(),
                        )
                        .into_any_element(),
                        settings_row(
                            theme,
                            i18n.text("settings-animate-code-change"),
                            i18n.text("settings-animate-code-change-detail"),
                            settings_switch(
                                "animate-codes-toggle",
                                props.animate_codes,
                                false,
                                cx.listener(RootView::toggle_animate_codes),
                            )
                            .into_any_element(),
                        )
                        .into_any_element(),
                    ],
                ))
                .child(settings_section(
                    theme,
                    i18n.text("settings-manage-data"),
                    vec![
                        settings_row(
                            theme,
                            i18n.text("action-import"),
                            i18n.text("settings-import-detail"),
                            primary_button_with_id(
                                "settings-import",
                                i18n.text("action-import"),
                                cx.listener(RootView::open_import_modal),
                            )
                            .into_any_element(),
                        )
                        .into_any_element(),
                        settings_row(
                            theme,
                            i18n.text("action-export"),
                            i18n.text("settings-export-detail"),
                            primary_button_with_id(
                                "settings-export",
                                i18n.text("action-export"),
                                cx.listener(RootView::open_export_modal),
                            )
                            .into_any_element(),
                        )
                        .into_any_element(),
                        settings_row(
                            theme,
                            i18n.text("settings-reset-local-data"),
                            i18n.text("settings-reset-local-data-detail"),
                            danger_button_with_id(
                                "settings-reset",
                                i18n.text("action-reset"),
                                cx.listener(RootView::request_local_reset),
                            )
                            .into_any_element(),
                        )
                        .into_any_element(),
                    ],
                ))
                .child(settings_section(
                    theme,
                    i18n.text("settings-support"),
                    vec![
                        settings_row(
                            theme,
                            i18n.text("settings-how-to-use"),
                            i18n.text("settings-how-to-use-detail"),
                            secondary_button_with_id(
                                "support-how-to-use-open",
                                i18n.text("action-open"),
                                cx.listener(RootView::open_how_to_use),
                            )
                            .into_any_element(),
                        )
                        .into_any_element(),
                        settings_row(
                            theme,
                            i18n.text("settings-report-issue"),
                            i18n.text("settings-report-issue-detail"),
                            secondary_button_with_id(
                                "support-report-issue-open",
                                i18n.text("action-open"),
                                cx.listener(RootView::open_report_issue),
                            )
                            .into_any_element(),
                        )
                        .into_any_element(),
                        settings_row(
                            theme,
                            i18n.text("settings-view-logs"),
                            i18n.text("settings-view-logs-detail"),
                            secondary_button_with_id(
                                "support-view-logs-open",
                                i18n.text("action-open"),
                                cx.listener(RootView::open_logs_folder),
                            )
                            .into_any_element(),
                        )
                        .into_any_element(),
                    ],
                ))
                .child(about_baryon_section(theme, i18n)),
        );

    div()
        .size_full()
        .relative()
        .child(scroll_content)
        .child(settings_scrollbar(theme, &props.scroll_handle).into_any_element())
}

fn about_baryon_section(theme: Theme, i18n: &I18n) -> impl IntoElement {
    settings_section(
        theme,
        i18n.text("settings-about"),
        vec![
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_3()
                .child(baryon_app_icon(44.0, 1.0))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child("Baryon")
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(theme.muted_text)
                                .child(about_baryon_version_label(i18n)),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(theme.muted_text)
                                .child(about_baryon_unofficial_note(i18n)),
                        ),
                )
                .into_any_element(),
        ],
    )
}

fn about_baryon_version_label(i18n: &I18n) -> String {
    i18n.text_with_str("about-version", "version", env!("CARGO_PKG_VERSION"))
}

fn about_baryon_unofficial_note(i18n: &I18n) -> String {
    i18n.text("about-note")
}

fn settings_scrollbar(theme: Theme, handle: &ScrollHandle) -> impl IntoElement {
    let max_y = handle.max_offset().y;
    let viewport_h = handle.bounds().size.height;
    if max_y <= px(1.0) || viewport_h <= px(1.0) {
        return div().hidden();
    }

    let track_h = viewport_h;
    let content_h = viewport_h + max_y;
    let thumb_ratio = (viewport_h / content_h).clamp(0.18, 1.0);
    let thumb_h = track_h * thumb_ratio;
    let scrolled = gpui::Pixels::ZERO - handle.offset().y;
    let offset_ratio = (scrolled / max_y).clamp(0.0, 1.0);
    let top = (track_h - thumb_h) * offset_ratio;

    div()
        .absolute()
        .right(px(6.0))
        .top_0()
        .bottom_0()
        .w(px(4.0))
        .child(
            div()
                .absolute()
                .top(top)
                .right_0()
                .w(px(4.0))
                .h(thumb_h)
                .rounded_md()
                .bg(theme.border),
        )
}

fn sync_settings_row(
    theme: Theme,
    props: &ProtonSyncPanelProps<'_>,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let detail = match props.status {
        ProtonAuthStatus::SignedOut => i18n.text("settings-sync-disabled"),
        ProtonAuthStatus::Busy { message } => message.clone(),
        ProtonAuthStatus::AwaitingSecondFactor { .. } => {
            i18n.text("settings-sync-two-factor-required")
        }
        ProtonAuthStatus::Authenticated { username } => {
            i18n.text_with_str("settings-sync-enabled-for", "username", username)
        }
        ProtonAuthStatus::Error { .. } if props.has_session => {
            i18n.text("settings-sync-enabled-unavailable")
        }
        ProtonAuthStatus::Error { .. } => i18n.text("settings-sync-disabled"),
    };
    let control = div()
        .flex()
        .items_center()
        .gap_2()
        .children(
            proton_sync_now_visible(props.status, props.has_session, props.sync_in_progress).then(
                || {
                    secondary_button_with_id(
                        "proton-sync-now",
                        i18n.text("sync-now"),
                        cx.listener(RootView::sync_proton_now),
                    )
                },
            ),
        )
        .child(settings_switch(
            "proton-sync-toggle",
            proton_sync_toggle_checked(props.status, props.has_session),
            proton_sync_toggle_loading(props.status, props.sync_in_progress),
            cx.listener(RootView::toggle_proton_sync),
        ))
        .into_any_element();

    settings_row(
        theme,
        i18n.text("settings-sync-between-devices"),
        detail,
        control,
    )
}

fn fallback_storage_warning(
    theme: Theme,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    div()
        .rounded_md()
        .border_1()
        .border_color(theme.danger)
        .bg(theme.background)
        .p(px(12.0))
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(i18n.text("settings-storage-key-local-title"))
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(theme.muted_text)
                        .child(i18n.text("settings-storage-key-local-detail")),
                ),
        )
        .child(secondary_button_with_id(
            "secure-fallback-storage",
            i18n.text("action-secure-now"),
            cx.listener(RootView::secure_fallback_storage),
        ))
}

fn app_lock_detail(source: Option<StorageKeySource>, i18n: &I18n) -> String {
    match source {
        Some(StorageKeySource::Password) => i18n.text("settings-app-lock-password"),
        Some(StorageKeySource::Fallback) => i18n.text("settings-app-lock-fallback"),
        Some(StorageKeySource::Keyring) => i18n.text("settings-app-lock-keyring"),
        None => i18n.text("settings-app-lock-unavailable"),
    }
}

fn app_lock_selector(
    theme: Theme,
    source: Option<StorageKeySource>,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let password_enabled = source == Some(StorageKeySource::Password);

    div()
        .flex()
        .gap_1()
        .child(choice_button_with_id(
            theme,
            "app-lock-none",
            i18n.text("settings-none"),
            !password_enabled,
            cx.listener(RootView::disable_password_lock),
        ))
        .child(choice_button_with_id(
            theme,
            "app-lock-password",
            if password_enabled {
                i18n.text("settings-change-password")
            } else {
                i18n.text("settings-password")
            },
            password_enabled,
            cx.listener(RootView::open_lock_modal),
        ))
}

fn biometric_unlock_row(
    theme: Theme,
    source: Option<StorageKeySource>,
    enabled: bool,
    busy: bool,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let detail = biometric_unlock_detail(source, enabled, i18n);
    let warning = i18n.text("settings-biometric-unlock-warning");
    let control = biometric_unlock_selector(theme, source, enabled, busy, i18n, cx);

    div()
        .flex()
        .justify_between()
        .items_center()
        .gap_4()
        .px_3()
        .py_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(14.0))
                        .line_height(px(20.0))
                        .text_color(theme.text)
                        .child(i18n.text("settings-biometric-unlock")),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .text_color(settings_description_color(theme))
                        .whitespace_normal()
                        .child(detail),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .text_color(settings_description_color(theme))
                        .whitespace_normal()
                        .child(warning),
                ),
        )
        .child(div().flex_shrink_0().child(control))
}

fn biometric_unlock_detail(source: Option<StorageKeySource>, enabled: bool, i18n: &I18n) -> String {
    if source != Some(StorageKeySource::Password) {
        return i18n.text("settings-biometric-unlock-needs-password");
    }
    if enabled {
        i18n.text("settings-biometric-unlock-enabled")
    } else {
        i18n.text("settings-biometric-unlock-disabled")
    }
}

fn biometric_unlock_selector(
    theme: Theme,
    source: Option<StorageKeySource>,
    enabled: bool,
    busy: bool,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> AnyElement {
    if busy {
        return disabled_button(theme, i18n.text("biometric-waiting")).into_any_element();
    }
    if source != Some(StorageKeySource::Password) {
        return disabled_button(theme, i18n.text("action-enable")).into_any_element();
    }
    if enabled {
        secondary_button_with_id(
            "biometric-unlock-disable",
            i18n.text("action-disable"),
            cx.listener(RootView::disable_biometric_unlock),
        )
        .into_any_element()
    } else {
        secondary_button_with_id(
            "biometric-unlock-enable",
            i18n.text("action-enable"),
            cx.listener(RootView::start_enable_biometric_unlock),
        )
        .into_any_element()
    }
}

fn backup_settings_detail(
    directory: Option<&PathBuf>,
    last_backup_epoch: Option<i64>,
    now_epoch: i64,
    i18n: &I18n,
) -> String {
    let retention = i18n.text("settings-backup-retention");
    match directory {
        Some(path) => match last_backup_epoch {
            Some(epoch) => i18n.text_with_three_str(
                "settings-backup-enabled-with-date",
                "path",
                &path.display().to_string(),
                "date",
                &last_backup_relative_label(epoch, now_epoch, i18n),
                "retention",
                &retention,
            ),
            None => i18n.text_with_two_str(
                "settings-backup-enabled",
                "path",
                &path.display().to_string(),
                "retention",
                &retention,
            ),
        },
        None => i18n.text_with_str("settings-backup-not-configured", "retention", &retention),
    }
}

fn last_backup_relative_label(epoch: i64, now_epoch: i64, i18n: &I18n) -> String {
    let elapsed = now_epoch.saturating_sub(epoch);
    let days = elapsed / 86_400;
    match days {
        0 => i18n.text("settings-last-backup-today"),
        1 => i18n.text("settings-last-backup-yesterday"),
        days => i18n.text_with_number("settings-last-backup-days", "days", days),
    }
}

fn settings_section(
    theme: Theme,
    title: impl Into<SharedString>,
    rows: Vec<AnyElement>,
) -> impl IntoElement {
    let row_count = rows.len();
    let title = title.into();

    GroupBox::new()
        .outline()
        .title(
            div()
                .text_size(px(15.0))
                .line_height(px(20.0))
                .text_color(theme.text)
                .child(title),
        )
        .content_style(gpui::StyleRefinement::default().p_0())
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .children(rows.into_iter().enumerate().map(|(index, row)| {
                    div()
                        .when(settings_row_has_separator(index, row_count), |this| {
                            this.border_b_1().border_color(theme.border)
                        })
                        .child(row)
                })),
        )
}

fn settings_row_has_separator(index: usize, row_count: usize) -> bool {
    index + 1 < row_count
}

fn settings_row(
    theme: Theme,
    label: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    control: AnyElement,
) -> impl IntoElement {
    let label = label.into();
    let detail = detail.into();

    div()
        .flex()
        .justify_between()
        .items_center()
        .gap_4()
        .px_3()
        .py_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(14.0))
                        .line_height(px(20.0))
                        .text_color(theme.text)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .text_color(settings_description_color(theme))
                        .whitespace_normal()
                        .child(detail),
                ),
        )
        .child(div().flex_shrink_0().child(control))
}

fn settings_description_color(theme: Theme) -> Hsla {
    if theme_is_light(theme) {
        theme.muted_text.blend(Hsla::white().opacity(0.22))
    } else {
        theme.muted_text
    }
}

fn preferred_ui_font_family_for_language(
    language: LanguagePreference,
    available_font_names: &[String],
) -> Option<SharedString> {
    let candidates = match language.resolved() {
        LanguagePreference::Japanese => JAPANESE_UI_FONT_FAMILIES,
        LanguagePreference::ChineseSimplified => CHINESE_SIMPLIFIED_UI_FONT_FAMILIES,
        LanguagePreference::ChineseTraditional => CHINESE_TRADITIONAL_UI_FONT_FAMILIES,
        _ => return None,
    };

    candidates.iter().find_map(|candidate| {
        available_font_names
            .iter()
            .any(|family| family == candidate)
            .then(|| SharedString::from(*candidate))
    })
}

fn fallback_consent(
    theme: Theme,
    reason: String,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    div()
        .rounded_md()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.danger)
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap_3()
        .child(div().text_xl().child(i18n.text("fallback-title")))
        .child(div().text_color(theme.muted_text).child(reason))
        .child(i18n.text("fallback-message"))
        .child(primary_button(
            i18n.text("fallback-accept"),
            cx.listener(RootView::accept_fallback),
        ))
}

fn fatal_error_panel(
    theme: Theme,
    message: String,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    div()
        .rounded_md()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.border)
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_xl().child(i18n.text("fatal-title")))
        .child(div().text_color(theme.muted_text).child(message))
        .child(
            div()
                .text_size(px(13.0))
                .text_color(theme.muted_text)
                .child(i18n.text("fatal-help")),
        )
        .child(div().flex().justify_end().child(secondary_button(
            i18n.text("settings-view-logs"),
            cx.listener(RootView::open_logs_folder),
        )))
}

struct TokenCardProps<'a> {
    item: &'a AuthenticatorItemViewModel,
    selected: bool,
    hide_codes: bool,
    digit_style: DigitStyle,
    animate_codes: bool,
    search_query: &'a str,
    i18n: &'a I18n,
    drag_enabled: bool,
    syncing: bool,
}

fn item_card(
    theme: Theme,
    props: TokenCardProps<'_>,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let item = props.item;
    let copy_code = item.current_code.clone();
    let click_select_id = item.id.clone();
    let right_click_id = item.id.clone();
    let context_menu_id = item.id.clone();
    let context_menu_labels = ItemActionMenuLabels::new(props.i18n);
    let context_menu_view = cx.entity();
    let drop_target_for_style = item.id.clone();
    let drop_target_for_drop = item.id.clone();
    let drag_info = TokenDragInfo {
        id: item.id.clone(),
        display_name: item_display_name(&item.issuer, &item.name),
    };
    let drag_preview_theme = theme;
    let countdown_ratio = if item.period == 0 {
        0.0
    } else {
        item.remaining_seconds as f32 / item.period as f32
    };

    div()
        .id(SharedString::from(format!("item-{}", item.id)))
        .relative()
        .flex_auto()
        .flex_basis(px(TOKEN_CARD_BASIS))
        .min_w(px(TOKEN_CARD_MIN_WIDTH))
        .max_w(px(TOKEN_CARD_MAX_WIDTH))
        .h(px(130.0))
        .rounded(px(18.0))
        .bg(theme.panel)
        .border_1()
        .border_color(if props.selected {
            theme.accent
        } else {
            theme.border
        })
        .p(px(16.0))
        .flex()
        .flex_col()
        .overflow_hidden()
        .cursor_pointer()
        .hover(move |style| style.bg(theme.panel_hover))
        .when(props.drag_enabled, |this| {
            this.drag_over::<TokenDragInfo>(move |style, info, _, _| {
                if info.id == drop_target_for_style {
                    style.opacity(0.72)
                } else {
                    style.bg(theme.panel_hover).border_color(theme.accent)
                }
            })
            .on_drop(cx.listener(move |this, info: &TokenDragInfo, window, cx| {
                cx.stop_propagation();
                this.drop_token_on_target(
                    info.id.clone(),
                    drop_target_for_drop.clone(),
                    window,
                    cx,
                );
            }))
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.selected_item_id = Some(click_select_id.clone());
            this.copy_code_to_clipboard(copy_code.clone(), cx);
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, _, cx| {
                this.selected_item_id = Some(right_click_id.clone());
                cx.notify();
            }),
        )
        .child(
            div()
                .flex()
                .items_start()
                .gap_2()
                .children(
                    props
                        .drag_enabled
                        .then(|| token_drag_handle(theme, drag_info.clone(), drag_preview_theme)),
                )
                .child(otp_logo(theme, &item.issuer, props.syncing))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().truncate().child(highlighted_text(
                            &item.issuer,
                            props.search_query,
                            theme,
                        )))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(theme.muted_text)
                                .truncate()
                                .child(highlighted_text(&item.name, props.search_query, theme)),
                        ),
                )
                .child(item_actions_button(&item.id, props.i18n, cx))
                .child(div().flex_shrink_0().child(countdown_donut(
                    theme,
                    countdown_ratio,
                    item.remaining_seconds,
                ))),
        )
        .child(
            div()
                .h(px(1.0))
                .bg(theme.border)
                .mt(px(8.0))
                .mb(px(8.0))
                .mx(px(-16.0)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(36.0))
                        .line_height(px(40.0))
                        .truncate()
                        .child(code_display(
                            &item.current_code,
                            props.hide_codes,
                            props.digit_style,
                            theme,
                            true,
                            props.animate_codes,
                        )),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .line_height(px(16.0))
                                .text_color(theme.muted_text)
                                .child(props.i18n.text("token-next-code-label")),
                        )
                        .child(
                            div()
                                .text_size(px(15.0))
                                .line_height(px(20.0))
                                .whitespace_nowrap()
                                .child(code_display(
                                    &item.next_code,
                                    props.hide_codes,
                                    DigitStyle::Plain,
                                    theme,
                                    false,
                                    false,
                                )),
                        ),
                ),
        )
        .context_menu(move |menu, window, _| {
            populate_item_action_menu(
                menu,
                context_menu_view.clone(),
                context_menu_id.clone(),
                context_menu_labels.clone(),
                window,
            )
        })
}

fn token_drag_handle(
    theme: Theme,
    drag_info: TokenDragInfo,
    drag_preview_theme: Theme,
) -> impl IntoElement {
    div()
        .id(SharedString::from(format!(
            "item-drag-handle-{}",
            drag_info.id
        )))
        .w(px(22.0))
        .h(px(36.0))
        .flex_shrink_0()
        .rounded_md()
        .flex()
        .items_center()
        .justify_center()
        .text_color(theme.muted_text)
        .cursor_move()
        .hover(move |style| style.bg(theme.panel_hover).text_color(theme.text))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .on_drag(drag_info, move |info, position, _, cx| {
            cx.new(|_| {
                TokenDragPreview::new(info.display_name.clone(), position, drag_preview_theme)
            })
        })
        .child(lucide_icon(LucideIcon::GripVertical, 16.0))
}

fn otp_logo(theme: Theme, issuer: &str, syncing: bool) -> impl IntoElement {
    let fallback = issuer_initials(issuer);
    let content = issuer_icon_url(issuer)
        .map(|url| {
            let loading_fallback = fallback.clone();
            let error_fallback = fallback.clone();
            img(url)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .with_loading(move || issuer_fallback_logo(theme, loading_fallback.clone()))
                .with_fallback(move || issuer_fallback_logo(theme, error_fallback.clone()))
                .into_any_element()
        })
        .unwrap_or_else(|| issuer_fallback_logo(theme, fallback));

    div()
        .relative()
        .w(px(36.0))
        .h(px(36.0))
        .flex_shrink_0()
        .child(
            div()
                .size_full()
                .rounded(px(8.0))
                .bg(theme.panel_hover)
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .child(content),
        )
        .children(syncing.then(|| sync_logo_indicator(theme)))
}

fn issuer_fallback_logo(theme: Theme, fallback: String) -> AnyElement {
    let slice_height = ISSUER_FALLBACK_LOGO_SIZE / ISSUER_FALLBACK_GRADIENT_SLICES as f32;
    let light_theme = theme_is_light(theme);

    div()
        .size_full()
        .relative()
        .overflow_hidden()
        .rounded(px(8.0))
        .bg(issuer_fallback_background(theme))
        .when(light_theme, |this| {
            this.border_1().border_color(issuer_fallback_border(theme))
        })
        .children((0..ISSUER_FALLBACK_GRADIENT_SLICES).map(|index| {
            let top = slice_height * index as f32;
            let color = issuer_fallback_gradient_color(theme, index);
            let fallback = fallback.clone();

            div()
                .absolute()
                .top(px(top))
                .left_0()
                .right_0()
                .h(px(slice_height + 0.5))
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .top(px(-top))
                        .left_0()
                        .w_full()
                        .h(px(ISSUER_FALLBACK_LOGO_SIZE))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(24.0))
                        .line_height(px(28.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(color)
                        .child(fallback),
                )
        }))
        .into_any_element()
}

fn issuer_fallback_background(theme: Theme) -> Hsla {
    if theme_is_light(theme) {
        rgb(0xe9e2f6).into()
    } else {
        theme.panel_hover
    }
}

fn issuer_fallback_border(theme: Theme) -> Hsla {
    if theme_is_light(theme) {
        rgb(0xd6cbed).into()
    } else {
        theme.border
    }
}

fn issuer_fallback_gradient_color(theme: Theme, index: usize) -> Hsla {
    let top = theme.accent;
    let bottom = issuer_fallback_warm_bottom();

    if index == 0 {
        return top;
    }
    if index + 1 >= ISSUER_FALLBACK_GRADIENT_SLICES {
        return bottom;
    }

    let t = index as f32 / (ISSUER_FALLBACK_GRADIENT_SLICES - 1) as f32;
    interpolate_rgba(top.into(), bottom.into(), t).into()
}

fn issuer_fallback_warm_bottom() -> Hsla {
    rgb(ISSUER_FALLBACK_WARM_BOTTOM_HEX).into()
}

fn interpolate_rgba(start: Rgba, end: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba {
        r: start.r + (end.r - start.r) * t,
        g: start.g + (end.g - start.g) * t,
        b: start.b + (end.b - start.b) * t,
        a: start.a + (end.a - start.a) * t,
    }
}

fn sync_logo_indicator(theme: Theme) -> AnyElement {
    div()
        .absolute()
        .top(px(-4.0))
        .right(px(-4.0))
        .w(px(14.0))
        .h(px(14.0))
        .rounded_full()
        .bg(theme.background)
        .border_1()
        .border_color(theme.accent)
        .child(
            div()
                .m(px(3.0))
                .size(px(6.0))
                .rounded_full()
                .bg(theme.accent),
        )
        .into_any_element()
}

fn countdown_donut(theme: Theme, fill_ratio: f32, remaining_seconds: u16) -> impl IntoElement {
    let ratio = fill_ratio.clamp(0.0, 1.0);
    let filled = theme.accent;
    let empty = theme.border;

    div()
        .relative()
        .w(px(32.0))
        .h(px(32.0))
        .child(
            canvas(
                move |bounds, _, _| bounds,
                move |bounds, _, window, _| {
                    let center = point(
                        bounds.left() + bounds.size.width / 2.0,
                        bounds.top() + bounds.size.height / 2.0,
                    );
                    let radius = bounds.size.width.min(bounds.size.height) / 2.0 - px(3.0);
                    let stroke_width = px(3.0);

                    for (start, end, color) in
                        [(-90.0_f32, 90.0_f32, empty), (90.0_f32, 270.0_f32, empty)]
                    {
                        let mut path = PathBuilder::stroke(stroke_width);
                        append_arc(&mut path, center, radius, start, end);
                        if let Ok(path) = path.build() {
                            window.paint_path(path, color);
                        }
                    }

                    if ratio > 0.0 {
                        let start = -90.0_f32;
                        let end = start + 360.0 * ratio;
                        let split = if end - start > 180.0 {
                            Some(start + 180.0)
                        } else {
                            None
                        };
                        let mut path = PathBuilder::stroke(stroke_width);
                        match split {
                            Some(mid) => {
                                append_arc(&mut path, center, radius, start, mid);
                                append_arc(&mut path, center, radius, mid, end);
                            }
                            None => append_arc(&mut path, center, radius, start, end),
                        }
                        if let Ok(path) = path.build() {
                            window.paint_path(path, filled);
                        }
                    }
                },
            )
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bottom_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(10.0))
                .line_height(px(12.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(countdown_label(remaining_seconds)),
        )
}

fn countdown_label(remaining_seconds: u16) -> String {
    remaining_seconds.to_string()
}

fn append_arc(
    path: &mut PathBuilder,
    center: gpui::Point<gpui::Pixels>,
    radius: gpui::Pixels,
    start_degrees: f32,
    end_degrees: f32,
) {
    let start = point_on_circle(center, radius, start_degrees);
    let end = point_on_circle(center, radius, end_degrees);
    path.move_to(start);
    path.arc_to(
        point(radius, radius),
        px(0.0),
        (end_degrees - start_degrees).abs() > 180.0,
        true,
        end,
    );
}

fn point_on_circle(
    center: gpui::Point<gpui::Pixels>,
    radius: gpui::Pixels,
    degrees: f32,
) -> gpui::Point<gpui::Pixels> {
    let radians = degrees.to_radians();
    point(
        center.x + radius * radians.cos(),
        center.y + radius * radians.sin(),
    )
}

#[derive(Clone)]
struct ItemActionMenuLabels {
    edit: String,
    move_up: String,
    move_down: String,
    delete: String,
}

impl ItemActionMenuLabels {
    fn new(i18n: &I18n) -> Self {
        Self {
            edit: i18n.text("action-edit"),
            move_up: i18n.text("action-move-up"),
            move_down: i18n.text("action-move-down"),
            delete: i18n.text("action-delete"),
        }
    }
}

fn item_actions_button(item_id: &str, i18n: &I18n, cx: &mut Context<RootView>) -> impl IntoElement {
    let view = cx.entity();
    let menu_item_id = item_id.to_string();
    let labels = ItemActionMenuLabels::new(i18n);

    ComponentButton::new(SharedString::from(format!("item-actions-{item_id}")))
        .ghost()
        .w(px(28.0))
        .h(px(28.0))
        .p(px(0.0))
        .rounded(px(6.0))
        .tooltip(i18n.text("action-more"))
        .child(lucide_icon(LucideIcon::Ellipsis, 16.0))
        .on_click(|_, _, cx| cx.stop_propagation())
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, _| {
            populate_item_action_menu(
                menu,
                view.clone(),
                menu_item_id.clone(),
                labels.clone(),
                window,
            )
        })
}

fn populate_item_action_menu(
    menu: PopupMenu,
    view: Entity<RootView>,
    item_id: String,
    labels: ItemActionMenuLabels,
    window: &mut Window,
) -> PopupMenu {
    let edit_id = item_id.clone();
    let edit = PopupMenuItem::new(labels.edit).on_click(
        window.listener_for(&view, move |this, _, _, cx| {
            this.open_edit_form(edit_id.clone(), cx)
        }),
    );

    let move_up_id = item_id.clone();
    let move_up = PopupMenuItem::new(labels.move_up).on_click(window.listener_for(
        &view,
        move |this, _, window, cx| {
            this.move_item(move_up_id.clone(), MoveDirection::Up, window, cx)
        },
    ));

    let move_down_id = item_id.clone();
    let move_down = PopupMenuItem::new(labels.move_down).on_click(window.listener_for(
        &view,
        move |this, _, window, cx| {
            this.move_item(move_down_id.clone(), MoveDirection::Down, window, cx)
        },
    ));

    let delete = PopupMenuItem::new(labels.delete).on_click(
        window.listener_for(&view, move |this, _, _, cx| {
            this.request_delete(item_id.clone(), cx)
        }),
    );

    menu.min_w(px(156.0))
        .item(edit)
        .item(move_up)
        .item(move_down)
        .separator()
        .item(delete)
}

fn code_display(
    code: &str,
    hide_codes: bool,
    digit_style: DigitStyle,
    theme: Theme,
    large: bool,
    animate: bool,
) -> AnyElement {
    let element = match digit_style {
        DigitStyle::Plain => div()
            .text_color(theme.text)
            .child(format_code(code, hide_codes))
            .into_any_element(),
        DigitStyle::Boxed => {
            let compact = compact_code(code, hide_codes);
            div()
                .flex()
                .gap_1()
                .children(compact.chars().map(|ch| {
                    div()
                        .min_w(if large { px(28.0) } else { px(14.0) })
                        .h(if large { px(38.0) } else { px(20.0) })
                        .rounded_md()
                        .border_1()
                        .border_color(theme.border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(theme.text)
                        .child(ch.to_string())
                }))
                .into_any_element()
        }
    };

    let wrapper = div().child(element);
    if animate && !hide_codes {
        wrapper
            .with_animation(
                SharedString::from(format!("code-fade-{code}")),
                Animation::new(Duration::from_millis(500)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta),
            )
            .into_any_element()
    } else {
        wrapper.into_any_element()
    }
}

fn compact_code(code: &str, hide_codes: bool) -> String {
    code.chars()
        .filter(|ch| !ch.is_whitespace())
        .map(|ch| if hide_codes { '·' } else { ch })
        .collect()
}

fn item_display_name(issuer: &str, name: &str) -> String {
    match (issuer.trim(), name.trim()) {
        ("", "") => "code".to_string(),
        ("", name) => name.to_string(),
        (issuer, "") => issuer.to_string(),
        (issuer, name) => format!("{issuer} / {name}"),
    }
}

fn format_code(code: &str, hide_codes: bool) -> String {
    let compact = compact_code(code, hide_codes);
    let chars = compact.chars().collect::<Vec<_>>();
    if chars.is_empty() {
        return "-".to_string();
    }
    let group_size = if chars.len() > 4 && chars.len() % 4 == 0 {
        4
    } else if chars.len() % 3 == 0 {
        3
    } else {
        chars.len()
    };
    chars
        .chunks(group_size)
        .map(|chunk| chunk.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

fn highlighted_text(text: &str, query: &str, theme: Theme) -> AnyElement {
    let query = query.trim();
    if query.is_empty() {
        return div().child(text.to_string()).into_any_element();
    }

    let lower_text = text.to_lowercase();
    let lower_query = query.to_lowercase();
    let Some(start) = lower_text.find(&lower_query) else {
        return div().child(text.to_string()).into_any_element();
    };
    if !text.is_char_boundary(start) {
        return div().child(text.to_string()).into_any_element();
    }
    let end = start + lower_query.len();
    if end > text.len() || !text.is_char_boundary(end) {
        return div().child(text.to_string()).into_any_element();
    }

    div()
        .flex()
        .child(text[..start].to_string())
        .child(
            div()
                .bg(theme.accent)
                .text_color(rgb(0xffffff))
                .child(text[start..end].to_string()),
        )
        .child(text[end..].to_string())
        .into_any_element()
}

#[cfg(test)]
mod tests;
