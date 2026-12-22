use super::exports::ExportProtection;
use super::{
    ActiveModal, ActiveModalKind, AppSecretStore, AutoProtonSyncAction, BARYON_APP_ICON_PNG,
    BARYON_ISSUES_URL, BARYON_PROJECT_URL, CameraScanError, CameraScanStatus,
    ComponentDialogRequest, DEFAULT_WINDOW_WIDTH, DatabaseInstanceLock, DigitStyle,
    IMPORT_SOURCE_ORDER, ISSUER_FALLBACK_GRADIENT_SLICES, ISSUER_FALLBACK_WARM_BOTTOM_HEX,
    ImportFailureReason, ImportRunReport, ImportSource, NOTIFICATION_VISIBLE_TICKS,
    NotificationLifetime, PROTON_SIGNUP_URL, ProtonAuthStatus, ProtonKeyFailureKind,
    READY_SIDEBAR_WIDTH, ReadyTab, RootView, TOKEN_CARD_BASIS, TOKEN_DRAG_AUTOSCROLL_STEP,
    TOKEN_GRID_GAP, TOKEN_GRID_LEFT_PADDING, TOKEN_GRID_RIGHT_PADDING, TOKEN_GRID_SCROLLBAR_WIDTH,
    about_baryon_unofficial_note, about_baryon_version_label, add_form_item_from_authenticator_uri,
    app_lock_detail, auto_proton_sync_action, backup_settings_detail, bool_from_setting,
    bool_setting_value, compact_notification_error, countdown_label, database_filename,
    import_failure_message, import_result_notification, import_run_detail,
    import_source_allows_multiple_files, import_source_can_retry_with_password,
    import_source_extension_error, import_source_file_hint, import_source_has_valid_extension,
    import_source_instruction, import_source_label, import_source_provider_for_path,
    import_source_supported, inferred_user_legacy_keyring_service_name, interpolate_rgba,
    issuer_fallback_background, issuer_fallback_border, issuer_fallback_gradient_color,
    issuer_fallback_warm_bottom, issuer_icon_url, issuer_initials, item_display_name,
    item_sync_indicator_enabled, keyring_fallback_service_names_for, keyring_service_name,
    language_label, language_preference_label, last_backup_relative_label, localize_camera_error,
    localize_camera_status, looks_like_supported_authenticator_uri, next_focus_index,
    normalize_item_draft, ordered_ids_after_drag_drop, ordered_ids_after_move,
    parse_keyring_fallback_service_names, preferred_ui_font_family_for_language,
    privacy_overlay_visible, proton_key_unlock_failure_notification, proton_sync_intro_visible,
    proton_sync_now_visible, proton_sync_toggle_checked, proton_sync_toggle_loading,
    selected_token_index, settings_row_has_separator, sync_summary_message, text_input_theme,
    theme_is_light, token_drag_autoscroll_delta,
};
use crate::i18n::{I18n, LanguagePreference};
use crate::state::{AppStatus, AuthenticatorItemViewModel};
use authenticator_app::{
    AppError, ImportError, ImportProvider, LocalAuthenticatorService, SyncSummary,
};
use authenticator_domain::{EntryType, ItemDraft, OtpAlgorithm};
use authenticator_security::{MemorySecretStore, StorageKeySource};
use authenticator_storage::LibsqlItemRepository;
use gpui::{
    AppContext as _, Bounds, Entity, Modifiers, TestAppContext, VisualTestContext, point, px, rgb,
    rgba, size,
};
use gpui_component::{Root as ComponentRoot, WindowExt as _, dialog::Confirm};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::runtime::Runtime;

fn ready_test_service(runtime: &Runtime) -> LocalAuthenticatorService<AppSecretStore> {
    let repository = runtime
        .block_on(LibsqlItemRepository::open_in_memory())
        .expect("in-memory repository should open");
    runtime
        .block_on(LocalAuthenticatorService::open(
            repository,
            MemorySecretStore::default(),
            false,
        ))
        .expect("test service should open")
}

fn open_test_root(
    cx: &mut TestAppContext,
    runtime: Arc<Runtime>,
    service: LocalAuthenticatorService<AppSecretStore>,
) -> (Entity<RootView>, &mut VisualTestContext) {
    cx.update(gpui_component::init);

    let mut root_view = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| RootView::new(runtime, Ok(service), None, window.appearance(), cx));
        root_view = Some(view.clone());
        ComponentRoot::new(view, window, cx)
    });
    visual_cx.simulate_resize(size(px(800.0), px(600.0)));

    (root_view.expect("root view should be captured"), visual_cx)
}

fn draw_root(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });
    cx.run_until_parked();
}

fn wait_until_root(
    root: &Entity<RootView>,
    cx: &mut VisualTestContext,
    predicate: impl Fn(&RootView) -> bool,
) {
    for _ in 0..200 {
        draw_root(cx);
        if root.read_with(cx, |root, _| predicate(root)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("timed out waiting for async UI task completion");
}

fn visible_bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<gpui::Pixels> {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("expected `{selector}` to be rendered"));
    assert!(
        bounds.size.width > px(0.0) && bounds.size.height > px(0.0),
        "`{selector}` must have non-zero bounds, got {bounds:?}"
    );
    bounds
}

#[gpui::test]
fn add_token_modal_renders_fields_and_actions_inside_panel(cx: &mut TestAppContext) {
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let service = ready_test_service(&runtime);
    let (root, cx) = open_test_root(cx, runtime, service);
    draw_root(cx);

    let add_button = visible_bounds(cx, "button-empty-create-new-code");
    cx.simulate_click(add_button.center(), Modifiers::default());
    draw_root(cx);

    assert!(root.read_with(cx, |root, _| root.modals.add_form().is_some()));

    let overlay = visible_bounds(cx, "entry-form-modal-overlay");
    let panel = visible_bounds(cx, "entry-form-modal-panel");
    let body = visible_bounds(cx, "entry-form-modal-panel-body");
    let footer = visible_bounds(cx, "entry-form-footer");

    assert!(overlay.contains(&panel.center()));
    assert!(panel.contains(&body.center()));
    assert!(panel.contains(&footer.center()));
    assert!(body.bottom() <= footer.top());

    for selector in [
        "add-name-field",
        "add-secret-field",
        "add-issuer-field",
        "add-note-field",
        "button-add-cancel",
        "button-add-save",
    ] {
        let bounds = visible_bounds(cx, selector);
        assert!(
            panel.contains(&bounds.center()),
            "`{selector}` must be visible inside the modal panel"
        );
    }

    let cancel_button = visible_bounds(cx, "button-add-cancel");
    cx.simulate_click(cancel_button.center(), Modifiers::default());
    draw_root(cx);

    assert!(root.read_with(cx, |root, _| root.modals.add_form().is_none()));
    assert!(cx.debug_bounds("entry-form-modal-panel").is_none());
}

#[gpui::test]
fn opening_import_replaces_the_active_add_token_modal(cx: &mut TestAppContext) {
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let service = ready_test_service(&runtime);
    let (root, cx) = open_test_root(cx, runtime, service);
    draw_root(cx);

    let add_button = visible_bounds(cx, "button-empty-create-new-code");
    cx.simulate_click(add_button.center(), Modifiers::default());
    draw_root(cx);
    assert!(root.read_with(cx, |root, _| root.modals.is_open(ActiveModalKind::AddToken)));

    root.update_in(cx, |root, window, cx| {
        root.open_import_modal(&gpui::ClickEvent::default(), window, cx);
    });
    draw_root(cx);

    root.read_with(cx, |root, _| {
        assert!(root.modals.is_open(ActiveModalKind::Import));
        assert!(root.modals.add_form().is_none());
    });
    assert!(cx.debug_bounds("entry-form-modal-overlay").is_none());
    visible_bounds(cx, "import-modal-overlay");
}

#[gpui::test]
fn automatic_backup_keeps_the_latest_request_while_busy(cx: &mut TestAppContext) {
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let service = ready_test_service(&runtime);
    let (root, cx) = open_test_root(cx, runtime, service);

    root.update(cx, |root, cx| {
        root.backup.in_progress = true;
        root.start_configured_backup(Some("first change".to_string()), cx);
        root.start_configured_backup(Some("latest change".to_string()), cx);

        assert_eq!(
            root.backup.pending_auto_notification.as_deref(),
            Some("latest change")
        );
    });
}

#[gpui::test]
fn delete_confirmation_dispatches_confirm_and_removes_item(cx: &mut TestAppContext) {
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let service = ready_test_service(&runtime);
    let item = runtime
        .block_on(service.add_item(ItemDraft {
            entry_type: EntryType::Totp,
            issuer: "Example".to_string(),
            name: "alice@example.com".to_string(),
            note: String::new(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            secret: "JBSWY3DPEHPK3PXP".to_string(),
        }))
        .expect("test item should be created");
    let retained_service = service.clone();
    let (root, cx) = open_test_root(cx, runtime.clone(), service);
    draw_root(cx);

    root.update(cx, |root, cx| root.request_delete(item.id.clone(), cx));
    draw_root(cx);

    let dialog_state = root.read_with(cx, |root, _| {
        (
            root.pending_delete.clone(),
            root.active_component_dialog.clone(),
        )
    });
    assert_eq!(dialog_state.0.as_deref(), Some(item.id.as_str()));
    assert_eq!(
        dialog_state.1,
        Some(ComponentDialogRequest::Delete(item.id.clone()))
    );
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)));

    cx.dispatch_action(Confirm { secondary: false });
    draw_root(cx);

    assert!(
        runtime
            .block_on(retained_service.list_items())
            .expect("items should remain readable")
            .is_empty()
    );
    root.read_with(cx, |root, _| {
        assert!(root.pending_delete.is_none());
        assert!(root.active_component_dialog.is_none());
        assert!(root.state.items.is_empty());
    });
}

#[gpui::test]
fn local_reset_runs_asynchronously_and_replaces_the_service_state(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let service = ready_test_service(&runtime);
    runtime
        .block_on(service.add_item(ItemDraft {
            entry_type: EntryType::Totp,
            issuer: "Example".to_string(),
            name: "alice@example.com".to_string(),
            note: String::new(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            secret: "JBSWY3DPEHPK3PXP".to_string(),
        }))
        .expect("test item should be created");
    let retained_service = service.clone();
    let (root, cx) = open_test_root(cx, runtime.clone(), service);
    draw_root(cx);

    root.update(cx, |root, cx| {
        root.confirm_local_reset_value(cx);
        assert!(root.security.storage_task_in_progress);
    });
    wait_until_root(&root, cx, |root| !root.security.storage_task_in_progress);

    assert!(
        runtime
            .block_on(retained_service.list_items())
            .expect("reset repository should remain readable")
            .is_empty()
    );
    root.read_with(cx, |root, _| {
        assert!(!root.security.storage_task_in_progress);
        assert!(root.loaded_items.is_empty());
        assert!(root.state.items.is_empty());
        assert!(matches!(root.state.status, AppStatus::Ready));
    });
}

#[gpui::test]
fn password_unlock_is_blocked_while_biometric_unlock_is_busy(cx: &mut TestAppContext) {
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let service = ready_test_service(&runtime);
    let (root, cx) = open_test_root(cx, runtime, service);

    root.update(cx, |root, cx| {
        root.security.biometric_unlock_busy = true;
        root.security
            .unlock_password
            .update(cx, |input, cx| input.set_text("some-password", cx));
        root.submit_local_storage_unlock(cx);
        assert!(!root.security.storage_task_in_progress);
    });
}

#[gpui::test]
fn encrypted_export_keeps_captured_password_even_after_modal_is_cleared(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let service = ready_test_service(&runtime);
    runtime
        .block_on(service.add_item(ItemDraft {
            entry_type: EntryType::Totp,
            issuer: "Example".to_string(),
            name: "alice@example.com".to_string(),
            note: String::new(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            secret: "JBSWY3DPEHPK3PXP".to_string(),
        }))
        .expect("test item should be created");
    let (root, cx) = open_test_root(cx, runtime.clone(), service);
    let export_path = std::env::temp_dir().join(format!(
        "baryon-export-test-{}-{}.json",
        std::process::id(),
        super::unix_now()
    ));

    root.update(cx, |root, cx| {
        root.activate_modal(ActiveModal::Export, cx);
        root.export
            .password
            .update(cx, |input, cx| input.set_text("export-secret", cx));
        let captured = ExportProtection::Encrypted(zeroize::Zeroizing::new(
            root.export.password.read(cx).text(),
        ));
        // Closing the modal clears the UI password field before the async export starts.
        root.dismiss_modal(ActiveModalKind::Export, cx);
        assert!(root.export.password.read(cx).text().is_empty());
        root.export_to_path(export_path.clone(), captured, cx);
    });
    wait_until_root(&root, cx, |root| !root.export.in_progress);

    let exported = std::fs::read_to_string(&export_path).expect("export file should exist");
    std::fs::remove_file(&export_path).ok();
    assert!(
        !exported.contains("JBSWY3DPEHPK3PXP"),
        "captured encrypted export must never degrade to plaintext"
    );
    let verify_service = ready_test_service(&runtime);
    let imported = runtime
        .block_on(verify_service.import_from_bytes(
            ImportProvider::ProtonAuthenticatorEncryptedJson,
            exported.as_bytes(),
            Some("export-secret"),
        ))
        .expect("captured password should decrypt exported file");
    assert_eq!(imported.imported.len(), 1);
}

#[gpui::test]
fn committed_reset_with_secret_cleanup_failure_still_clears_cached_items(cx: &mut TestAppContext) {
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let service = ready_test_service(&runtime);
    runtime
        .block_on(service.add_item(ItemDraft {
            entry_type: EntryType::Totp,
            issuer: "Example".to_string(),
            name: "alice@example.com".to_string(),
            note: String::new(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            secret: "JBSWY3DPEHPK3PXP".to_string(),
        }))
        .expect("test item should be created");
    let (root, cx) = open_test_root(cx, runtime.clone(), service);
    draw_root(cx);
    assert_eq!(root.read_with(cx, |root, _| root.loaded_items.len()), 1);

    let reset_service = ready_test_service(&runtime);
    root.update(cx, |root, cx| {
        root.finish_storage_mutation_for_reset_cleanup_warning_test(reset_service, cx);
    });
    draw_root(cx);

    root.read_with(cx, |root, _| {
        assert!(root.loaded_items.is_empty());
        assert!(root.state.items.is_empty());
        assert!(matches!(root.state.status, AppStatus::Ready));
        assert!(
            root.state
                .notification
                .as_deref()
                .is_some_and(|msg| msg.contains("keyring busy"))
        );
    });
}

#[gpui::test]
fn cancelling_backup_modal_does_not_mark_backups_enabled(cx: &mut TestAppContext) {
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let service = ready_test_service(&runtime);
    let (root, cx) = open_test_root(cx, runtime, service);

    root.update(cx, |root, cx| {
        root.activate_modal(ActiveModal::Backup, cx);
        root.backup.draft_directory = Some(PathBuf::from("/tmp/unsaved-backup"));
        root.backup
            .password
            .update(cx, |input, cx| input.set_text("backup-secret", cx));
        root.dismiss_modal(ActiveModalKind::Backup, cx);

        assert!(root.backup.directory.is_none());
        assert!(root.backup.draft_directory.is_none());
        assert!(root.backup.password.read(cx).text().is_empty());
    });
}

#[gpui::test]
fn add_form_qr_scan_ids_remain_monotonic_across_reopens(cx: &mut TestAppContext) {
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let service = ready_test_service(&runtime);
    let (root, cx) = open_test_root(cx, runtime, service);

    let (first_id, second_id) = root.update(cx, |root, cx| {
        root.show_add_form(cx);
        let first_id = root.modals.add_form().unwrap().qr_scan_id;
        root.close_add_form(cx);
        root.show_add_form(cx);
        let second_id = root.modals.add_form().unwrap().qr_scan_id;
        (first_id, second_id)
    });
    assert!(second_id > first_id);
}

#[gpui::test]
fn dismissing_sync_modal_clears_proton_credentials(cx: &mut TestAppContext) {
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let service = ready_test_service(&runtime);
    let (root, cx) = open_test_root(cx, runtime, service);

    root.update(cx, |root, cx| {
        root.activate_modal(ActiveModal::Sync, cx);
        root.proton
            .password
            .update(cx, |input, cx| input.set_text("proton-pw", cx));
        root.proton
            .second_factor_code
            .update(cx, |input, cx| input.set_text("123456", cx));
        root.proton
            .key_password
            .update(cx, |input, cx| input.set_text("mailbox-pw", cx));

        root.dismiss_modal(ActiveModalKind::Sync, cx);

        assert!(root.proton.password.read(cx).text().is_empty());
        assert!(root.proton.second_factor_code.read(cx).text().is_empty());
        assert!(root.proton.key_password.read(cx).text().is_empty());
    });
}

#[test]
fn issuer_initials_match_original_otp_logo_fallback() {
    assert_eq!(issuer_initials("Proton Mail"), "P");
    assert_eq!(issuer_initials("GitHub"), "G");
    assert_eq!(issuer_initials("  "), "-");
    assert_eq!(issuer_initials("42 services"), "4");
    assert_eq!(issuer_initials("Яндекс"), "-");
}

#[test]
fn issuer_icon_url_uses_original_issuer_mapper_catalog() {
    assert_eq!(
        issuer_icon_url("protonMail").as_deref(),
        Some("https://proton.me/favicons/apple-touch-icon.png")
    );
    assert!(issuer_icon_url("non existing domain").is_none());
    assert!(issuer_icon_url(" ").is_none());
}

#[test]
fn issuer_fallback_gradient_uses_purple_top_and_warm_bottom() {
    let theme = crate::theme::Theme::dark();
    let middle =
        issuer_fallback_gradient_color(theme, ISSUER_FALLBACK_GRADIENT_SLICES / 2).to_rgb();
    let top = theme.accent.to_rgb();
    let bottom = issuer_fallback_warm_bottom().to_rgb();

    assert_eq!(issuer_fallback_gradient_color(theme, 0), theme.accent);
    assert_eq!(
        issuer_fallback_gradient_color(theme, ISSUER_FALLBACK_GRADIENT_SLICES - 1),
        issuer_fallback_warm_bottom()
    );
    assert_eq!(
        issuer_fallback_warm_bottom(),
        rgb(ISSUER_FALLBACK_WARM_BOTTOM_HEX).into()
    );
    assert!(middle.r > top.r && middle.r < bottom.r);
    assert!(middle.g > top.g && middle.g < bottom.g);
    assert!(middle.b < top.b && middle.b > bottom.b);
}

#[test]
fn issuer_fallback_gradient_interpolation_clamps_bounds() {
    let start = rgba(0x000000ff);
    let end = rgba(0xffffffff);

    assert_eq!(interpolate_rgba(start, end, -1.0), start);
    assert_eq!(interpolate_rgba(start, end, 2.0), end);
}

#[test]
fn issuer_fallback_light_theme_uses_darker_badge_background() {
    let light = crate::theme::Theme::light();
    let dark = crate::theme::Theme::dark();

    let light_badge = issuer_fallback_background(light).to_rgb();
    let light_hover = light.panel_hover.to_rgb();

    assert!(theme_is_light(light));
    assert!(!theme_is_light(dark));
    assert!(light_badge.r < light_hover.r);
    assert!(light_badge.g < light_hover.g);
    assert!(light_badge.b < light_hover.b);
    assert_eq!(issuer_fallback_border(light), rgb(0xd6cbed).into());
    assert_eq!(issuer_fallback_background(dark), dark.panel_hover);
}

#[test]
fn sync_indicator_matches_original_unsynced_item_rule() {
    assert!(item_sync_indicator_enabled(true, false));
    assert!(!item_sync_indicator_enabled(true, true));
    assert!(!item_sync_indicator_enabled(false, false));
}

#[test]
fn embedded_baryon_icon_is_png_for_ui_surfaces() {
    assert_eq!(&BARYON_APP_ICON_PNG[0..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn about_baryon_copy_is_stable() {
    let i18n = I18n::new(LanguagePreference::English);
    assert_eq!(
        about_baryon_version_label(&i18n),
        format!("Version {}", env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(
        about_baryon_unofficial_note(&i18n),
        "Unofficial native authenticator client for Proton Authenticator sync."
    );
}

#[test]
fn support_links_are_stable() {
    assert_eq!(BARYON_PROJECT_URL, "https://github.com/stalkerg/baryon");
    assert_eq!(
        BARYON_ISSUES_URL,
        "https://github.com/stalkerg/baryon/issues"
    );
    assert_eq!(PROTON_SIGNUP_URL, "https://account.proton.me/signup");
}

#[test]
fn keyring_fallback_service_names_parse_comma_separated_env_value() {
    assert_eq!(
        parse_keyring_fallback_service_names(" legacy.one,legacy.two, legacy.one ,, "),
        vec!["legacy.one".to_string(), "legacy.two".to_string()]
    );
}

#[test]
fn inferred_legacy_keyring_service_name_matches_old_local_namespace() {
    assert_eq!(
        inferred_user_legacy_keyring_service_name("alice", true),
        Some("dev.alice.baryon.dev".to_string())
    );
    assert_eq!(
        inferred_user_legacy_keyring_service_name("alice", false),
        Some("dev.alice.baryon".to_string())
    );
    assert_eq!(
        inferred_user_legacy_keyring_service_name("bad/user", true),
        None
    );
}

#[test]
fn text_inputs_follow_current_theme_colors() {
    let theme = crate::theme::Theme::light();
    let input_theme = text_input_theme(theme);

    assert_eq!(input_theme.background, theme.background);
    assert_eq!(input_theme.border, theme.border);
    assert_eq!(input_theme.focused_border, theme.accent);
    assert_eq!(input_theme.text, theme.text);
    assert_eq!(input_theme.placeholder, theme.muted_text);
}

#[test]
fn countdown_label_displays_remaining_seconds() {
    assert_eq!(countdown_label(30), "30");
    assert_eq!(countdown_label(7), "7");
}

#[test]
fn app_lock_detail_reports_current_storage_mode() {
    let i18n = I18n::new(LanguagePreference::English);
    assert!(app_lock_detail(Some(StorageKeySource::Password), &i18n).contains("Password"));
    assert!(app_lock_detail(Some(StorageKeySource::Keyring), &i18n).contains("Secret Service"));
    assert!(app_lock_detail(Some(StorageKeySource::Fallback), &i18n).contains("fallback"));
}

#[test]
fn backup_settings_detail_reports_last_backup_and_retention() {
    let i18n = I18n::new(LanguagePreference::English);
    let path = PathBuf::from("/tmp/baryon-backups");
    let detail = backup_settings_detail(Some(&path), Some(1_000_000), 1_000_000 + 86_400, &i18n);

    assert!(detail.contains("/tmp/baryon-backups"));
    assert!(detail.contains("Last backup: yesterday."));
    assert!(detail.contains("Only the last 5 daily backups are kept."));
    assert_eq!(
        last_backup_relative_label(1_000_000, 1_000_000, &i18n),
        "Last backup: today."
    );
}

#[test]
fn import_source_order_matches_original_dropdown() {
    let labels = IMPORT_SOURCE_ORDER
        .iter()
        .copied()
        .map(import_source_label)
        .collect::<Vec<_>>();

    assert_eq!(
        labels,
        vec![
            "2FAS",
            "Aegis",
            "Authy",
            "Bitwarden",
            "Ente",
            "Google",
            "LastPass",
            "Microsoft",
            "Proton Authenticator",
            "Proton Pass"
        ]
    );
    assert!(!import_source_supported(ImportSource::Authy));
    assert!(!import_source_supported(ImportSource::Microsoft));
}

#[test]
fn import_source_guidance_matches_provider_contracts() {
    assert!(import_source_allows_multiple_files(ImportSource::Google));
    assert!(!import_source_allows_multiple_files(
        ImportSource::ProtonAuthenticator
    ));
    assert!(import_source_instruction(ImportSource::Google)[1].contains("QR codes"));
    assert!(import_source_file_hint(ImportSource::Google).contains("camera"));
    assert!(import_source_file_hint(ImportSource::ProtonPass).contains(".zip"));
    assert!(import_source_can_retry_with_password(ImportSource::TwoFas));
    assert!(import_source_can_retry_with_password(ImportSource::Aegis));
    assert!(import_source_can_retry_with_password(ImportSource::Ente));
    assert!(import_source_can_retry_with_password(
        ImportSource::ProtonAuthenticator
    ));
    assert!(!import_source_can_retry_with_password(
        ImportSource::Bitwarden
    ));
    assert_eq!(
        import_source_provider_for_path(ImportSource::Aegis, &PathBuf::from("vault.txt"), false),
        Some(ImportProvider::AegisTxt)
    );
    assert_eq!(
        import_source_provider_for_path(ImportSource::Aegis, &PathBuf::from("vault.json"), false),
        Some(ImportProvider::AegisJson)
    );
    assert_eq!(
        import_source_provider_for_path(
            ImportSource::ProtonAuthenticator,
            &PathBuf::from("authenticator.json"),
            true
        ),
        Some(ImportProvider::ProtonAuthenticatorEncryptedJson)
    );
    assert_eq!(
        ImportFailureReason::from_app_error(&AppError::ImportExport(ImportError::MissingPassword)),
        ImportFailureReason::MissingPassword
    );
    assert_eq!(
        ImportFailureReason::from_app_error(&AppError::ImportExport(ImportError::BadPassword)),
        ImportFailureReason::BadPassword
    );
}

#[test]
fn import_source_provider_mapping_covers_supported_sources() {
    for (source, path, has_password, provider) in [
        (
            ImportSource::TwoFas,
            "backup.2fas",
            false,
            ImportProvider::TwoFas,
        ),
        (
            ImportSource::Aegis,
            "vault.json",
            false,
            ImportProvider::AegisJson,
        ),
        (
            ImportSource::Aegis,
            "vault.txt",
            false,
            ImportProvider::AegisTxt,
        ),
        (
            ImportSource::Bitwarden,
            "export.json",
            false,
            ImportProvider::BitwardenJson,
        ),
        (
            ImportSource::Bitwarden,
            "export.csv",
            false,
            ImportProvider::BitwardenCsv,
        ),
        (
            ImportSource::Ente,
            "ente.txt",
            false,
            ImportProvider::EnteTxt,
        ),
        (
            ImportSource::Ente,
            "ente.txt",
            true,
            ImportProvider::EnteEncrypted,
        ),
        (
            ImportSource::Google,
            "qr.png",
            false,
            ImportProvider::GoogleAuthenticatorQrImage,
        ),
        (
            ImportSource::LastPass,
            "lastpass.json",
            false,
            ImportProvider::LastPassJson,
        ),
        (
            ImportSource::ProtonAuthenticator,
            "authenticator.json",
            false,
            ImportProvider::ProtonAuthenticatorJson,
        ),
        (
            ImportSource::ProtonAuthenticator,
            "authenticator.json",
            true,
            ImportProvider::ProtonAuthenticatorEncryptedJson,
        ),
        (
            ImportSource::ProtonPass,
            "pass.zip",
            false,
            ImportProvider::ProtonPassZip,
        ),
    ] {
        assert_eq!(
            import_source_provider_for_path(source, &PathBuf::from(path), has_password),
            Some(provider),
            "{source:?} should map {path} to {provider:?}"
        );
    }

    assert_eq!(
        import_source_provider_for_path(ImportSource::Authy, &PathBuf::from("authy.json"), false),
        None
    );
    assert_eq!(
        import_source_provider_for_path(
            ImportSource::Microsoft,
            &PathBuf::from("microsoft.json"),
            false
        ),
        None
    );
}

#[test]
fn import_source_validates_file_extensions_before_parsing() {
    assert!(import_source_has_valid_extension(
        ImportSource::TwoFas,
        &PathBuf::from("backup.2fas")
    ));
    assert!(import_source_has_valid_extension(
        ImportSource::Aegis,
        &PathBuf::from("vault.json")
    ));
    assert!(import_source_has_valid_extension(
        ImportSource::Aegis,
        &PathBuf::from("vault.TXT")
    ));
    assert!(import_source_has_valid_extension(
        ImportSource::Bitwarden,
        &PathBuf::from("export.csv")
    ));
    assert!(import_source_has_valid_extension(
        ImportSource::Bitwarden,
        &PathBuf::from("export.json")
    ));
    assert!(import_source_has_valid_extension(
        ImportSource::Ente,
        &PathBuf::from("ente.txt")
    ));
    assert!(import_source_has_valid_extension(
        ImportSource::ProtonPass,
        &PathBuf::from("pass.zip")
    ));
    assert!(import_source_has_valid_extension(
        ImportSource::Google,
        &PathBuf::from("qr.png")
    ));
    assert!(import_source_has_valid_extension(
        ImportSource::Google,
        &PathBuf::from("qr.jpg")
    ));
    assert!(import_source_has_valid_extension(
        ImportSource::Google,
        &PathBuf::from("qr.JPEG")
    ));
    assert!(import_source_has_valid_extension(
        ImportSource::LastPass,
        &PathBuf::from("lastpass.json")
    ));
    assert!(import_source_has_valid_extension(
        ImportSource::ProtonAuthenticator,
        &PathBuf::from("authenticator.json")
    ));

    assert!(!import_source_has_valid_extension(
        ImportSource::TwoFas,
        &PathBuf::from("backup.json")
    ));
    assert!(!import_source_has_valid_extension(
        ImportSource::Aegis,
        &PathBuf::from("vault.csv")
    ));
    assert!(!import_source_has_valid_extension(
        ImportSource::Bitwarden,
        &PathBuf::from("export.txt")
    ));
    assert!(!import_source_has_valid_extension(
        ImportSource::Ente,
        &PathBuf::from("ente.json")
    ));
    assert!(!import_source_has_valid_extension(
        ImportSource::ProtonPass,
        &PathBuf::from("pass.json")
    ));
    assert!(!import_source_has_valid_extension(
        ImportSource::Google,
        &PathBuf::from("qr.webp")
    ));
    let i18n = I18n::new(LanguagePreference::English);
    assert_eq!(
        import_source_extension_error(ImportSource::Aegis, &PathBuf::from("vault.csv"), &i18n),
        Some("vault.csv: Aegis import expects .json / .txt.".to_string())
    );
    assert_eq!(
        import_source_extension_error(ImportSource::Authy, &PathBuf::from("authy.json"), &i18n),
        Some("authy.json: Authy import is not supported.".to_string())
    );
}

#[test]
fn import_report_detail_keeps_modal_retry_information() {
    let report = ImportRunReport {
        files: 2,
        imported: 3,
        skipped: 1,
        failed_files: vec!["bad.png: QR code was not found".to_string()],
        skipped_examples: vec!["row 4: missing secret".to_string()],
    };
    let i18n = I18n::new(LanguagePreference::English);
    let detail = import_run_detail(&report, &i18n);

    assert!(detail.contains("Imported 3 entries from 2 file(s)."));
    assert!(detail.contains("Skipped 1."));
    assert!(detail.contains("Failed files: 1."));
    assert!(detail.contains("bad.png: QR code was not found"));
    assert!(detail.contains("row 4: missing secret"));
    assert_eq!(
        import_failure_message(
            ImportSource::ProtonAuthenticator,
            "vault.json",
            ImportFailureReason::MissingPassword,
            &i18n,
        ),
        "Proton Authenticator needs a password. Enter it and choose the file again."
    );
}

#[test]
fn import_result_notifications_match_original_style() {
    let i18n = I18n::new(LanguagePreference::English);
    assert_eq!(
        import_result_notification(
            &ImportRunReport {
                files: 1,
                imported: 1,
                ..ImportRunReport::default()
            },
            &i18n
        ),
        "Imported 1 code"
    );
    assert_eq!(
        import_result_notification(
            &ImportRunReport {
                files: 2,
                imported: 3,
                skipped: 2,
                ..ImportRunReport::default()
            },
            &i18n
        ),
        "Imported 3 codes; 2 items skipped"
    );
    assert_eq!(
        import_result_notification(&ImportRunReport::default(), &i18n),
        "Nothing to import"
    );
    assert_eq!(
        import_result_notification(
            &ImportRunReport {
                files: 1,
                failed_files: vec!["bad.json: provider parser failed".to_string()],
                ..ImportRunReport::default()
            },
            &i18n
        ),
        "Codes from the selected file could not be imported"
    );
}

#[test]
fn item_display_name_uses_available_fields() {
    assert_eq!(item_display_name("Proton", "alice"), "Proton / alice");
    assert_eq!(item_display_name("Proton", ""), "Proton");
    assert_eq!(item_display_name("", "alice"), "alice");
    assert_eq!(item_display_name("", ""), "code");
}

#[test]
fn delete_warning_explains_remote_effect_when_proton_sync_is_enabled() {
    let warning = I18n::new(LanguagePreference::English).text("delete-warning");

    assert!(warning.contains("local storage"));
    assert!(warning.contains("Proton"));
    assert!(warning.contains("synchronization"));
}

#[test]
fn selected_token_index_prefers_selected_or_first_visible_item() {
    let items = vec![
        AuthenticatorItemViewModel {
            id: "a".to_string(),
            issuer: "A".to_string(),
            name: "alice".to_string(),
            current_code: "111111".to_string(),
            next_code: "222222".to_string(),
            period: 30,
            remaining_seconds: 12,
            has_sync_metadata: false,
        },
        AuthenticatorItemViewModel {
            id: "b".to_string(),
            issuer: "B".to_string(),
            name: "bob".to_string(),
            current_code: "333333".to_string(),
            next_code: "444444".to_string(),
            period: 30,
            remaining_seconds: 11,
            has_sync_metadata: false,
        },
    ];

    assert_eq!(selected_token_index(&items, Some("b")), Some(1));
    assert_eq!(selected_token_index(&items, Some("missing")), Some(0));
    assert_eq!(selected_token_index(&items, None), Some(0));
    assert_eq!(selected_token_index(&[], Some("missing")), None);
}

#[test]
fn proton_auth_status_badge_labels_are_stable() {
    assert_eq!(ProtonAuthStatus::SignedOut.badge_label(), "Not signed in");
    assert_eq!(
        ProtonAuthStatus::AwaitingSecondFactor {
            username: "alice@example.test".to_string()
        }
        .badge_label(),
        "2FA required"
    );
    assert_eq!(
        ProtonAuthStatus::Authenticated {
            username: "alice@example.test".to_string()
        }
        .badge_label(),
        "Connected"
    );
}

#[test]
fn proton_sync_toggle_matches_original_sync_state_contract() {
    assert!(!proton_sync_toggle_checked(
        &ProtonAuthStatus::SignedOut,
        false
    ));
    assert!(proton_sync_toggle_checked(
        &ProtonAuthStatus::Authenticated {
            username: "alice@example.test".to_string()
        },
        true
    ));
    assert!(proton_sync_toggle_checked(
        &ProtonAuthStatus::Error {
            message: "temporarily offline".to_string()
        },
        true
    ));
    assert!(!proton_sync_toggle_checked(
        &ProtonAuthStatus::Error {
            message: "sign-in failed".to_string()
        },
        false
    ));
    assert!(!proton_sync_toggle_loading(
        &ProtonAuthStatus::Authenticated {
            username: "alice@example.test".to_string()
        },
        false
    ));
    assert!(proton_sync_toggle_loading(
        &ProtonAuthStatus::Busy {
            message: "Disabling device sync…".to_string()
        },
        false
    ));
    assert!(proton_sync_toggle_loading(
        &ProtonAuthStatus::SignedOut,
        true
    ));
}

#[test]
fn manual_proton_sync_is_available_for_a_saved_session_when_idle() {
    let authenticated = ProtonAuthStatus::Authenticated {
        username: "alice@example.test".to_string(),
    };
    let recoverable_error = ProtonAuthStatus::Error {
        message: "temporarily offline".to_string(),
    };

    assert!(proton_sync_now_visible(&authenticated, true, false));
    assert!(proton_sync_now_visible(&recoverable_error, true, false));
    assert!(!proton_sync_now_visible(&authenticated, true, true));
    assert!(!proton_sync_now_visible(&authenticated, false, false));
    assert!(!proton_sync_now_visible(
        &ProtonAuthStatus::SignedOut,
        false,
        false
    ));
}

#[test]
fn proton_key_unlock_copy_stays_compact_for_modal_layout() {
    assert!(!proton_sync_intro_visible(
        &ProtonAuthStatus::Authenticated {
            username: "alice@example.test".to_string()
        },
        true
    ));
    assert!(proton_sync_intro_visible(
        &ProtonAuthStatus::SignedOut,
        false
    ));
    let i18n = I18n::new(LanguagePreference::English);
    let help = i18n.text("sync-key-unlock-help");
    assert!(help.len() < 140);
    assert!(!help.contains('\n'));
}

#[test]
fn automatic_proton_sync_starts_only_when_session_and_storage_are_ready() {
    assert_eq!(
        auto_proton_sync_action(true, true, false, false),
        AutoProtonSyncAction::Start
    );
    assert_eq!(
        auto_proton_sync_action(true, true, true, false),
        AutoProtonSyncAction::Queue
    );
    assert_eq!(
        auto_proton_sync_action(true, true, false, true),
        AutoProtonSyncAction::Skip
    );
    assert_eq!(
        auto_proton_sync_action(false, true, false, false),
        AutoProtonSyncAction::Skip
    );
    assert_eq!(
        auto_proton_sync_action(true, false, false, false),
        AutoProtonSyncAction::Skip
    );
}

#[test]
fn database_filename_and_keyring_namespace_isolate_debug_and_release_builds() {
    assert_eq!(database_filename(true), "authenticator-dev.libsql");
    assert_eq!(database_filename(false), "authenticator.libsql");
    assert_eq!(keyring_service_name(true), "app.baryon.baryon.dev");
    assert_eq!(keyring_service_name(false), "app.baryon.baryon");
    assert!(
        keyring_fallback_service_names_for(true, Some("alice"), None).is_empty(),
        "isolated debug vault must not inherit legacy debug keyring namespaces on upgrade"
    );
    assert_eq!(
        keyring_fallback_service_names_for(false, Some("alice"), None),
        vec!["dev.alice.baryon".to_string()]
    );
}

#[test]
fn database_instance_lock_prevents_concurrent_process_access() {
    let dir = std::env::temp_dir().join(format!(
        "baryon-lock-test-{}-{}",
        std::process::id(),
        super::unix_now()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let db_path = dir.join("authenticator.libsql");

    let first = DatabaseInstanceLock::acquire(&db_path).expect("first lock should succeed");
    let second = DatabaseInstanceLock::acquire(&db_path);
    assert!(second.is_err(), "second lock on same DB must fail");

    drop(first);
    let third = DatabaseInstanceLock::acquire(&db_path)
        .expect("lock should succeed after previous lock is released");
    drop(third);

    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui::test]
fn startup_blocks_proton_session_restore_when_signout_is_pending(cx: &mut TestAppContext) {
    use authenticator_sync::{PasswordMode, ProtonSessionService, StoredCredentials};

    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let repo = runtime
        .block_on(LibsqlItemRepository::open_in_memory())
        .expect("in-memory repository should open");
    let store = MemorySecretStore::default();
    let mut service = runtime
        .block_on(LocalAuthenticatorService::open(
            repo.clone(),
            store.clone(),
            false,
        ))
        .expect("service should open");
    runtime
        .block_on(service.enable_password_lock("secret-pass"))
        .expect("password lock should enable");

    let mut locked = runtime
        .block_on(LocalAuthenticatorService::open(
            repo.clone(),
            store.clone(),
            false,
        ))
        .expect("locked service should open");
    let old_vault_id = locked.vault_id().to_string();
    runtime
        .block_on(locked.reset_local_data())
        .expect("locked reset should succeed");
    assert_ne!(locked.vault_id(), old_vault_id);
    assert_eq!(
        runtime
            .block_on(locked.proton_signout_pending_vault_id())
            .expect("signout pending should be readable")
            .as_deref(),
        Some(old_vault_id.as_str())
    );

    let session_store = MemorySecretStore::default();
    let session_service = ProtonSessionService::new(session_store);
    let saved = StoredCredentials::new(
        "uid-1".to_string(),
        "alice@proton.me".to_string(),
        "user-1".to_string(),
        "access".to_string(),
        "refresh".to_string(),
        vec!["full".to_string()],
        false,
        PasswordMode::Single,
    );
    session_service
        .with_vault_id(&old_vault_id)
        .store()
        .save_credentials(&saved)
        .expect("session should be saved");

    cx.update(gpui_component::init);
    let mut root_view = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            RootView::new_with_session_service(
                runtime.clone(),
                Ok(locked.clone()),
                None,
                session_service.clone(),
                window.appearance(),
                cx,
            )
        });
        root_view = Some(view.clone());
        ComponentRoot::new(view, window, cx)
    });
    let root = root_view.expect("root view should be captured");

    root.read_with(visual_cx, |root, _| {
        assert!(!root.proton.has_session());
        assert_eq!(root.proton.auth_status, ProtonAuthStatus::SignedOut);
    });
    assert!(
        session_service
            .with_vault_id(&old_vault_id)
            .store()
            .load_credentials()
            .expect("session store should remain readable")
            .is_none(),
        "lingering Proton session must be removed on startup"
    );
    assert!(
        !runtime
            .block_on(locked.proton_signout_pending())
            .expect("signout pending should be readable"),
        "pending sign-out flag should be cleared once sign-out succeeds"
    );
}

#[gpui::test]
fn startup_skips_proton_session_restore_when_database_initialization_failed(
    cx: &mut TestAppContext,
) {
    use authenticator_sync::{PasswordMode, ProtonSessionService, StoredCredentials};

    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let session_store = MemorySecretStore::default();
    let session_service = ProtonSessionService::new(session_store);
    let saved = StoredCredentials::new(
        "uid-locked".to_string(),
        "alice@proton.me".to_string(),
        "user-locked".to_string(),
        "access".to_string(),
        "refresh".to_string(),
        vec!["full".to_string()],
        false,
        PasswordMode::Single,
    );
    session_service
        .store()
        .save_credentials(&saved)
        .expect("session should be saved");

    cx.update(gpui_component::init);
    let mut root_view = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            RootView::new_with_session_service(
                runtime.clone(),
                Err("Another Baryon instance is already running".to_string()),
                None,
                session_service.clone(),
                window.appearance(),
                cx,
            )
        });
        root_view = Some(view.clone());
        ComponentRoot::new(view, window, cx)
    });
    let root = root_view.expect("root view should be captured");

    root.read_with(visual_cx, |root, _| {
        assert!(!root.proton.has_session());
        assert_eq!(root.proton.auth_status, ProtonAuthStatus::SignedOut);
    });
    assert!(
        session_service
            .store()
            .load_account_binding()
            .expect("binding lookup should work")
            .is_none(),
        "rejected startup must not mutate Proton account binding"
    );
}

#[gpui::test]
fn unlocked_password_vault_reset_via_settings_drops_live_proton_session(cx: &mut TestAppContext) {
    use authenticator_sync::{PasswordMode, ProtonSessionService, StoredCredentials};

    cx.executor().allow_parking();
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let repo = runtime
        .block_on(LibsqlItemRepository::open_in_memory())
        .expect("in-memory repository should open");
    let store = MemorySecretStore::default();
    let mut service = runtime
        .block_on(LocalAuthenticatorService::open(repo, store, false))
        .expect("service should open");
    runtime
        .block_on(service.enable_password_lock("secret-pass"))
        .expect("password lock should enable");

    let session_service = ProtonSessionService::new(MemorySecretStore::default());
    let old_vault_id = service.vault_id().to_string();
    let saved = StoredCredentials::new(
        "uid-settings".to_string(),
        "alice@proton.me".to_string(),
        "user-settings".to_string(),
        "access".to_string(),
        "refresh".to_string(),
        vec!["full".to_string()],
        false,
        PasswordMode::Single,
    );
    session_service
        .with_vault_id(&old_vault_id)
        .store()
        .save_credentials(&saved)
        .expect("session should be saved");

    cx.update(gpui_component::init);
    let mut root_view = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            RootView::new_with_session_service(
                runtime.clone(),
                Ok(service.clone()),
                None,
                session_service.clone(),
                window.appearance(),
                cx,
            )
        });
        root_view = Some(view.clone());
        ComponentRoot::new(view, window, cx)
    });
    let root = root_view.expect("root view should be captured");

    assert!(root.read_with(visual_cx, |root, _| root.proton.has_session()));
    root.update(visual_cx, |root, cx| {
        root.confirm_local_reset_value(cx);
    });
    wait_until_root(&root, visual_cx, |root| {
        !root.security.storage_task_in_progress
    });

    root.read_with(visual_cx, |root, _| {
        assert!(
            !root.proton.has_session(),
            "resetting an unlocked password-protected vault must drop the live Proton session"
        );
        assert_eq!(root.proton.auth_status, ProtonAuthStatus::SignedOut);
    });
    assert!(
        session_service
            .with_vault_id(&old_vault_id)
            .store()
            .load_credentials()
            .expect("store should remain readable")
            .is_none()
    );
    assert!(
        !runtime
            .block_on(service.proton_signout_pending())
            .expect("signout pending should be readable")
    );
}

#[gpui::test]
fn pending_proton_signout_clears_before_allowing_fresh_login_and_survives_error(
    cx: &mut TestAppContext,
) {
    use authenticator_sync::{PasswordMode, ProtonSessionService, StoredCredentials};

    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let repo = runtime
        .block_on(LibsqlItemRepository::open_in_memory())
        .expect("in-memory repository should open");
    let store = MemorySecretStore::default();
    let mut service = runtime
        .block_on(LocalAuthenticatorService::open(
            repo.clone(),
            store.clone(),
            false,
        ))
        .expect("service should open");
    runtime
        .block_on(service.enable_password_lock("secret-pass"))
        .expect("password lock should enable");

    let mut locked = runtime
        .block_on(LocalAuthenticatorService::open(repo, store, false))
        .expect("locked service should open");
    let old_vault_id = locked.vault_id().to_string();
    runtime
        .block_on(locked.reset_local_data())
        .expect("locked reset should mark signout pending");

    let session_service = ProtonSessionService::new(MemorySecretStore::default());
    let saved = StoredCredentials::new(
        "uid-old".to_string(),
        "alice@proton.me".to_string(),
        "user-old".to_string(),
        "access".to_string(),
        "refresh".to_string(),
        vec!["full".to_string()],
        false,
        PasswordMode::Single,
    );
    session_service
        .with_vault_id(&old_vault_id)
        .store()
        .save_credentials(&saved)
        .expect("old session should be saved");

    // Simulate a failed startup where the pending marker is still set while storage is unavailable.
    cx.update(gpui_component::init);
    let mut root_view = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            RootView::new_with_session_service(
                runtime.clone(),
                Err("database unavailable".to_string()),
                None,
                session_service.clone(),
                window.appearance(),
                cx,
            )
        });
        root_view = Some(view.clone());
        ComponentRoot::new(view, window, cx)
    });
    let root = root_view.expect("root view should be captured");

    root.update(visual_cx, |root, cx| {
        assert!(root.ensure_pending_proton_signout_resolved().is_err());
        // Once the database is back, resolving pending sign-out clears both the stale session
        // and the pending flag so a subsequent login is not wiped on next launch.
        root.service = Ok(locked.clone());
        root.ensure_pending_proton_signout_resolved()
            .expect("pending sign-out cleanup should succeed once storage is available");
        let _ = cx;
    });

    assert!(
        session_service
            .with_vault_id(&old_vault_id)
            .store()
            .load_credentials()
            .unwrap()
            .is_none()
    );
    assert!(!runtime.block_on(locked.proton_signout_pending()).unwrap());
}

#[gpui::test]
fn separate_vaults_sharing_one_keyring_do_not_restore_or_delete_each_others_sessions(
    cx: &mut TestAppContext,
) {
    use authenticator_sync::{PasswordMode, ProtonSessionService, StoredCredentials};

    cx.executor().allow_parking();
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let shared_keyring = MemorySecretStore::default();

    let repo_native = runtime
        .block_on(LibsqlItemRepository::open_in_memory())
        .expect("native repo should open");
    let mut native_service = runtime
        .block_on(LocalAuthenticatorService::open(
            repo_native,
            shared_keyring.clone(),
            false,
        ))
        .expect("native service should open");
    runtime
        .block_on(native_service.enable_password_lock("secret-pass"))
        .expect("native password lock should enable");

    let repo_flatpak = runtime
        .block_on(LibsqlItemRepository::open_in_memory())
        .expect("flatpak repo should open");
    let flatpak_service = runtime
        .block_on(LocalAuthenticatorService::open(
            repo_flatpak,
            shared_keyring.clone(),
            false,
        ))
        .expect("flatpak service should open");

    assert_ne!(native_service.vault_id(), flatpak_service.vault_id());

    let shared_session_service = ProtonSessionService::new(shared_keyring);
    let saved = StoredCredentials::new(
        "uid-native".to_string(),
        "alice@proton.me".to_string(),
        "user-native".to_string(),
        "access".to_string(),
        "refresh".to_string(),
        vec!["full".to_string()],
        false,
        PasswordMode::Single,
    );
    shared_session_service
        .with_vault_id(native_service.vault_id())
        .store()
        .save_credentials(&saved)
        .expect("native session should be saved");

    // Starting the separate Flatpak vault against the same host keyring must not restore
    // the native vault's Proton session.
    cx.update(gpui_component::init);
    let mut flatpak_root = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            RootView::new_with_session_service(
                runtime.clone(),
                Ok(flatpak_service.clone()),
                None,
                shared_session_service.clone(),
                window.appearance(),
                cx,
            )
        });
        flatpak_root = Some(view.clone());
        ComponentRoot::new(view, window, cx)
    });
    let flatpak_root = flatpak_root.expect("flatpak root view should be captured");

    flatpak_root.read_with(visual_cx, |root, _| {
        assert!(!root.proton.has_session());
        assert_eq!(root.proton.auth_status, ProtonAuthStatus::SignedOut);
    });

    // Resetting the Flatpak vault must not delete the native vault's Proton session.
    flatpak_root.update(visual_cx, |root, cx| {
        root.confirm_local_reset_value(cx);
    });
    wait_until_root(&flatpak_root, visual_cx, |root| {
        !root.security.storage_task_in_progress
    });

    assert_eq!(
        shared_session_service
            .with_vault_id(native_service.vault_id())
            .store()
            .load_credentials()
            .expect("native session store should remain readable"),
        Some(saved)
    );
}

#[gpui::test]
fn sign_out_proton_is_blocked_while_sync_is_in_progress(cx: &mut TestAppContext) {
    let runtime = Arc::new(Runtime::new().expect("Tokio runtime should start"));
    let service = ready_test_service(&runtime);
    let (root, visual_cx) = open_test_root(cx, runtime, service);

    visual_cx.update(|window, cx| {
        root.update(cx, |root, cx| {
            root.proton.sync_in_progress = true;
            root.proton.auth_status = ProtonAuthStatus::Authenticated {
                username: "alice@proton.me".to_string(),
            };
            root.sign_out_proton(&gpui::ClickEvent::default(), window, cx);
            assert!(
                matches!(
                    root.proton.auth_status,
                    ProtonAuthStatus::Authenticated { .. }
                ),
                "sign-out must not start a second concurrent sync while sync is already running"
            );
            assert!(root.state.notification.is_some());
        });
    });
}

#[test]
fn ready_tab_labels_are_stable() {
    assert_eq!(ReadyTab::Tokens.label(), "Tokens");
    assert_eq!(ReadyTab::Settings.label(), "Settings");
}

#[test]
fn privacy_overlay_only_covers_ready_inactive_windows() {
    assert!(privacy_overlay_visible(true, false, &AppStatus::Ready));
    assert!(!privacy_overlay_visible(false, false, &AppStatus::Ready));
    assert!(!privacy_overlay_visible(true, true, &AppStatus::Ready));
    assert!(privacy_overlay_visible(true, false, &AppStatus::Locked));
    assert!(!privacy_overlay_visible(
        true,
        false,
        &AppStatus::NeedsFallbackConsent {
            reason: "Secret Service unavailable".to_string()
        }
    ));
    assert!(!privacy_overlay_visible(
        true,
        false,
        &AppStatus::Error("failed".to_string())
    ));
}

#[test]
fn persisted_ui_setting_values_match_original_keys() {
    assert_eq!(DigitStyle::Plain.as_setting(), "plain");
    assert_eq!(DigitStyle::Boxed.as_setting(), "boxed");
    assert_eq!(DigitStyle::from_setting("plain"), Some(DigitStyle::Plain));
    assert_eq!(DigitStyle::from_setting("boxed"), Some(DigitStyle::Boxed));
    assert_eq!(DigitStyle::from_setting("cards"), None);

    assert_eq!(bool_setting_value(true), "true");
    assert_eq!(bool_setting_value(false), "false");
    assert_eq!(bool_from_setting("true"), Some(true));
    assert_eq!(bool_from_setting("0"), Some(false));
    assert_eq!(bool_from_setting("maybe"), None);
}

#[test]
fn cjk_languages_prefer_available_cjk_ui_fonts() {
    let fonts = vec![
        "Noto Sans JP".to_string(),
        "IPAPGothic".to_string(),
        "M+1 Nerd Font Propo".to_string(),
        "Droid Sans Fallback".to_string(),
        "Noto Sans CJK SC".to_string(),
    ];

    assert_eq!(
        preferred_ui_font_family_for_language(LanguagePreference::Japanese, &fonts)
            .map(|family| family.to_string()),
        Some("IPAPGothic".to_string())
    );
    assert_eq!(
        preferred_ui_font_family_for_language(LanguagePreference::ChineseSimplified, &fonts)
            .map(|family| family.to_string()),
        Some("Noto Sans CJK SC".to_string())
    );
    assert!(preferred_ui_font_family_for_language(LanguagePreference::English, &fonts).is_none());
    assert!(preferred_ui_font_family_for_language(LanguagePreference::Japanese, &[]).is_none());
}

#[test]
fn language_labels_use_native_names() {
    let i18n = I18n::new(LanguagePreference::Russian);

    assert_eq!(
        language_preference_label(LanguagePreference::System, &i18n),
        "Системный"
    );
    assert_eq!(
        language_label(LanguagePreference::English, &i18n),
        "English"
    );
    assert_eq!(
        language_label(LanguagePreference::Russian, &i18n),
        "Русский"
    );
    assert_eq!(
        language_label(LanguagePreference::Japanese, &i18n),
        "日本語"
    );
    assert_eq!(
        language_label(LanguagePreference::ChineseSimplified, &i18n),
        "简体中文"
    );
    assert_eq!(
        language_label(LanguagePreference::ChineseTraditional, &i18n),
        "繁體中文"
    );
    assert_eq!(
        language_label(LanguagePreference::Spanish, &i18n),
        "Español"
    );
    assert_eq!(language_label(LanguagePreference::German, &i18n), "Deutsch");
}

#[test]
fn settings_rows_separate_only_between_rows() {
    assert!(!settings_row_has_separator(0, 0));
    assert!(!settings_row_has_separator(0, 1));
    assert!(settings_row_has_separator(0, 3));
    assert!(settings_row_has_separator(1, 3));
    assert!(!settings_row_has_separator(2, 3));
}

#[test]
fn normalized_item_draft_preserves_totp_advanced_options() {
    let i18n = I18n::new(LanguagePreference::English);
    let draft = normalize_item_draft(
        ItemDraft {
            entry_type: EntryType::Totp,
            issuer: " GitHub ".to_string(),
            name: " alice@example.test ".to_string(),
            secret: " JBSWY3DPEHPK3PXP ".to_string(),
            note: "work account".to_string(),
            period: 60,
            digits: 8,
            algorithm: OtpAlgorithm::Sha512,
        },
        &i18n,
    )
    .unwrap();

    assert_eq!(draft.entry_type, EntryType::Totp);
    assert_eq!(draft.issuer, "GitHub");
    assert_eq!(draft.name, "alice@example.test");
    assert_eq!(draft.secret, "JBSWY3DPEHPK3PXP");
    assert_eq!(draft.note, "work account");
    assert_eq!(draft.period, 60);
    assert_eq!(draft.digits, 8);
    assert_eq!(draft.algorithm, OtpAlgorithm::Sha512);
}

#[test]
fn normalized_item_draft_uses_steam_options() {
    let i18n = I18n::new(LanguagePreference::English);
    let draft = normalize_item_draft(
        ItemDraft {
            entry_type: EntryType::Steam,
            issuer: "Ignored".to_string(),
            name: "Steam account".to_string(),
            secret: "J5GEIX2TIVBVERKU".to_string(),
            note: String::new(),
            period: 60,
            digits: 8,
            algorithm: OtpAlgorithm::Sha512,
        },
        &i18n,
    )
    .unwrap();

    assert_eq!(draft.entry_type, EntryType::Steam);
    assert_eq!(draft.issuer, "Steam");
    assert_eq!(draft.period, 30);
    assert_eq!(draft.digits, 5);
    assert_eq!(draft.algorithm, OtpAlgorithm::Sha1);
}

#[test]
fn normalized_item_draft_rejects_authenticator_uri_in_manual_secret() {
    let i18n = I18n::new(LanguagePreference::English);
    let error = normalize_item_draft(ItemDraft {
            entry_type: EntryType::Totp,
            issuer: String::new(),
            name: String::new(),
            secret: "otpauth://totp/GitHub%3Aalice%40example.test?secret=JBSWY3DPEHPK3PXP&issuer=GitHub&algorithm=SHA256&digits=8&period=60".to_string(),
            note: "from uri".to_string(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
        }, &i18n)
        .unwrap_err();

    assert!(error.contains("QR / URI"));
}

#[test]
fn authenticator_uri_detection_accepts_supported_schemes_only() {
    assert!(looks_like_supported_authenticator_uri(
        "otpauth://totp/Test?secret=ABC"
    ));
    assert!(looks_like_supported_authenticator_uri(" steam://ABC "));
    assert!(looks_like_supported_authenticator_uri(
        "OTPAUTH://totp/Test?secret=ABC"
    ));
    assert!(!looks_like_supported_authenticator_uri("JBSWY3DPEHPK3PXP"));
}

#[test]
fn camera_messages_are_localized_from_typed_values() {
    let i18n = I18n::new(LanguagePreference::English);

    assert_eq!(
        localize_camera_status(
            &CameraScanStatus::ReceivingFrames {
                size: "640×480".to_string(),
            },
            &i18n,
        ),
        i18n.text_with_str("camera-status-receiving-frames", "size", "640×480")
    );
    assert_eq!(
        localize_camera_error(&CameraScanError::NoDevice, &i18n),
        i18n.text("camera-error-no-device")
    );
    assert_eq!(
        localize_camera_error(
            &CameraScanError::TaskFailed("worker wording can change".to_string()),
            &i18n,
        ),
        i18n.text_with_str(
            "camera-error-task-failed",
            "error",
            "worker wording can change",
        )
    );
}

#[test]
fn add_form_uri_helper_rejects_google_migration_qr() {
    let i18n = I18n::new(LanguagePreference::English);
    let error = add_form_item_from_authenticator_uri(
        "otpauth-migration://offline?data=abc",
        String::new(),
        &i18n,
    )
    .unwrap_err();

    assert!(error.contains("Use Import"));
}

#[test]
fn add_form_uri_helper_accepts_single_otpauth_qr() {
    let i18n = I18n::new(LanguagePreference::English);
    let item = add_form_item_from_authenticator_uri(
            "otpauth://totp/Example:alice?secret=JBSWY3DPEHPK3PXP&issuer=Example&algorithm=SHA256&digits=8&period=60",
            "from qr".to_string(),
            &i18n,
        )
        .unwrap();

    assert_eq!(item.entry_type, EntryType::Totp);
    assert_eq!(item.issuer, "Example");
    assert_eq!(item.name, "alice");
    assert_eq!(item.secret, "JBSWY3DPEHPK3PXP");
    assert_eq!(item.note, "from qr");
    assert_eq!(item.period, 60);
    assert_eq!(item.digits, 8);
    assert_eq!(item.algorithm, OtpAlgorithm::Sha256);
}

#[test]
fn default_window_token_grid_fits_two_cards() {
    let grid_width = DEFAULT_WINDOW_WIDTH
        - READY_SIDEBAR_WIDTH
        - TOKEN_GRID_LEFT_PADDING
        - TOKEN_GRID_RIGHT_PADDING
        - TOKEN_GRID_SCROLLBAR_WIDTH;
    let two_columns = TOKEN_CARD_BASIS * 2.0 + TOKEN_GRID_GAP;
    let three_columns = TOKEN_CARD_BASIS * 3.0 + TOKEN_GRID_GAP * 2.0;

    assert!(two_columns <= grid_width);
    assert!(three_columns > grid_width);
    assert_eq!(
        TOKEN_GRID_RIGHT_PADDING + TOKEN_GRID_SCROLLBAR_WIDTH,
        TOKEN_GRID_LEFT_PADDING
    );
}

#[test]
fn reorder_helpers_move_items_by_action_or_drop_target() {
    let ids = ["a", "b", "c", "d"]
        .into_iter()
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();

    assert_eq!(
        ordered_ids_after_move(&ids, "c", super::MoveDirection::Up).unwrap(),
        vec!["a", "c", "b", "d"]
    );
    assert_eq!(
        ordered_ids_after_move(&ids, "b", super::MoveDirection::Down).unwrap(),
        vec!["a", "c", "b", "d"]
    );
    assert!(ordered_ids_after_move(&ids, "a", super::MoveDirection::Up).is_none());
    assert!(ordered_ids_after_move(&ids, "missing", super::MoveDirection::Down).is_none());

    assert_eq!(
        ordered_ids_after_drag_drop(&ids, "a", "c").unwrap(),
        vec!["b", "c", "a", "d"]
    );
    assert_eq!(
        ordered_ids_after_drag_drop(&ids, "d", "b").unwrap(),
        vec!["a", "d", "b", "c"]
    );
    assert!(ordered_ids_after_drag_drop(&ids, "b", "b").is_none());
    assert!(ordered_ids_after_drag_drop(&ids, "missing", "b").is_none());
}

#[test]
fn drag_autoscroll_delta_uses_top_and_bottom_edges() {
    let bounds = Bounds::from_corners(point(px(0.0), px(100.0)), point(px(300.0), px(500.0)));

    assert_eq!(
        token_drag_autoscroll_delta(px(110.0), bounds),
        px(TOKEN_DRAG_AUTOSCROLL_STEP)
    );
    assert_eq!(token_drag_autoscroll_delta(px(250.0), bounds), px(0.0));
    assert_eq!(
        token_drag_autoscroll_delta(px(490.0), bounds),
        -px(TOKEN_DRAG_AUTOSCROLL_STEP)
    );
}

#[test]
fn tab_focus_index_wraps_in_both_directions() {
    assert_eq!(next_focus_index(0, None, false), None);
    assert_eq!(next_focus_index(2, None, false), Some(0));
    assert_eq!(next_focus_index(2, None, true), Some(1));
    assert_eq!(next_focus_index(2, Some(0), false), Some(1));
    assert_eq!(next_focus_index(2, Some(1), false), Some(0));
    assert_eq!(next_focus_index(2, Some(1), true), Some(0));
    assert_eq!(next_focus_index(2, Some(0), true), Some(1));
}

#[test]
fn notification_lifetime_clears_stale_notifications() {
    let mut lifetime = NotificationLifetime::default();
    let mut notification = Some("Proton 2FA accepted".to_string());

    lifetime.advance(&mut notification);
    assert_eq!(notification.as_deref(), Some("Proton 2FA accepted"));

    for _ in 0..NOTIFICATION_VISIBLE_TICKS {
        lifetime.advance(&mut notification);
    }

    assert_eq!(notification, None);
}

#[test]
fn sync_summary_message_reports_counts() {
    let i18n = I18n::new(LanguagePreference::English);
    let message = sync_summary_message(
        &SyncSummary {
            fetched_remote_entries: 3,
            local_upserts: 2,
            local_deletes: 1,
            remote_creates: 4,
            remote_updates: 5,
            remote_deletes: 6,
            remote_reorders: 7,
            pending_order_retained: true,
            ..SyncSummary::default()
        },
        &i18n,
    );

    assert!(message.contains("3 remote entries fetched"));
    assert!(message.contains("2 local upserts"));
    assert!(message.contains("6 remote deletes"));
    assert!(message.contains("7 remote reorder requests replayed"));
    assert!(message.contains("Local order is still queued"));
}

#[test]
fn key_unlock_failure_notification_hides_technical_key_ids() {
    let i18n = I18n::new(LanguagePreference::English);
    let message = proton_key_unlock_failure_notification(
        Some(ProtonKeyFailureKind::KeyPassphraseUnavailable),
        "unable to locate passphrase for user key EXconz8aLRZhGm2wIInMhWSRjxuG8nddol3rW-WYltPOdKnKZLd8jKQ5saS5YVskokX0i0g-KOfFjNcrVrD1DQ==",
        &i18n,
    );

    assert!(message.contains("Proton key unlock failed"));
    assert!(message.contains("mailbox password"));
    assert!(!message.contains("EXconz8a"));
    assert!(message.len() < 120);
}

#[test]
fn key_unlock_failure_notification_preserves_http_errors_compactly() {
    let i18n = I18n::new(LanguagePreference::English);
    let raw = "HTTP status client error (422 Unprocessable Entity) for url (https://drive-api.proton.me/core/v4/keys/salts): {\"Code\":1234,\"Error\":\"Example\"}";
    let message = proton_key_unlock_failure_notification(None, raw, &i18n);

    assert!(message.contains("422"));
    assert!(message.contains("core/v4/keys/salts"));
    assert!(message.len() < 230);
    assert!(compact_notification_error("", &i18n).contains("unknown Proton error"));
}

#[test]
fn key_unlock_failure_notification_names_wrong_proton_password() {
    let i18n = I18n::new(LanguagePreference::English);
    let message = proton_key_unlock_failure_notification(
        Some(ProtonKeyFailureKind::PasswordRejected),
        "server wording is allowed to change",
        &i18n,
    );

    assert_eq!(message, "Proton password was not accepted. Try again.");
}
