// SPDX-License-Identifier: GPL-3.0-only

use super::*;

#[derive(Debug)]
enum AddQrImageTaskError {
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    Scan(String),
    Task(String),
}

fn read_add_qr_image(path: PathBuf) -> Result<String, AddQrImageTaskError> {
    let bytes = fs::read(&path).map_err(|source| AddQrImageTaskError::Read { path, source })?;
    scan_authenticator_qr_image(&bytes).map_err(AddQrImageTaskError::Scan)
}

fn add_qr_image_error_message(error: AddQrImageTaskError, i18n: &I18n) -> String {
    match error {
        AddQrImageTaskError::Read { path, source } => i18n.text_with_two_str(
            "notification-read-file-failed",
            "file",
            &display_file_name(&path),
            "error",
            &source.to_string(),
        ),
        AddQrImageTaskError::Scan(error) => localize_camera_message(&error, i18n),
        AddQrImageTaskError::Task(error) => error,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct AddFormValues {
    pub(super) entry_type: EntryType,
    pub(super) issuer: String,
    pub(super) name: String,
    pub(super) secret: String,
    pub(super) note: String,
    pub(super) period: u16,
    pub(super) digits: u8,
    pub(super) algorithm: OtpAlgorithm,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct EntryFormPayload {
    pub(super) entry_type: EntryType,
    pub(super) issuer: String,
    pub(super) name: String,
    pub(super) secret: String,
    pub(super) note: String,
    pub(super) period: u16,
    pub(super) digits: u8,
    pub(super) algorithm: OtpAlgorithm,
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

pub(super) fn entry_form_payload_from_values(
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

pub(super) fn looks_like_supported_authenticator_uri(value: &str) -> bool {
    matches!(
        authenticator_uri_kind(value),
        Some(AuthenticatorUriKind::Otp | AuthenticatorUriKind::Steam)
    )
}

pub(super) fn add_form_item_from_authenticator_uri(
    uri: &str,
    note: String,
    i18n: &I18n,
) -> Result<NewItem, String> {
    let trimmed = uri.trim();
    match authenticator_uri_kind(trimmed) {
        Some(AuthenticatorUriKind::GoogleMigration) => {
            return Err(i18n.text("add-google-export-qr-use-import"));
        }
        Some(AuthenticatorUriKind::Otp | AuthenticatorUriKind::Steam) => {}
        None => return Err(i18n.text("add-uri-expected")),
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

impl RootView {
    pub(super) fn open_add_form(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_add_form(cx);
    }

    pub(super) fn cancel_add_qr_scan(&mut self) {
        if let Some(form) = self.modals.add_form_mut() {
            cancel_add_form_qr_scan(form);
        }
    }

    pub(super) fn show_add_form(&mut self, cx: &mut Context<Self>) {
        if self.security.storage_task_in_progress {
            return;
        }
        self.ready_tab = ReadyTab::Tokens;
        let issuer_placeholder = self.i18n.text("issuer-placeholder");
        let name_placeholder = self.i18n.text("title-account-placeholder");
        let secret_placeholder = self.i18n.text("secret-key-placeholder");
        let uri_placeholder = self.i18n.text("authenticator-uri-placeholder");
        let note_placeholder = self.i18n.text("note-placeholder");
        self.set_add_form(AddForm {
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

    pub(super) fn open_edit_form(&mut self, id: String, cx: &mut Context<Self>) {
        if self.security.storage_task_in_progress {
            return;
        }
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

        self.set_add_form(AddForm {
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

    pub(super) fn cancel_add_form(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_add_form();
        cx.notify();
    }

    pub(super) fn show_add_advanced_options(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = self.modals.add_form_mut() {
            form.show_advanced = true;
            form.error = None;
        }
        cx.notify();
    }

    pub(super) fn set_add_form_entry_type(
        &mut self,
        entry_type: EntryType,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = self.modals.add_form_mut() {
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

    pub(super) fn set_add_form_digits(&mut self, digits: u8, cx: &mut Context<Self>) {
        if let Some(form) = self.modals.add_form_mut() {
            form.digits = digits;
            form.error = None;
        }
        cx.notify();
    }

    pub(super) fn set_add_form_period(&mut self, period: u16, cx: &mut Context<Self>) {
        if let Some(form) = self.modals.add_form_mut() {
            form.period = period;
            form.error = None;
        }
        cx.notify();
    }

    pub(super) fn set_add_form_algorithm(
        &mut self,
        algorithm: OtpAlgorithm,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = self.modals.add_form_mut() {
            form.algorithm = algorithm;
            form.error = None;
        }
        cx.notify();
    }

    pub(super) fn apply_add_uri_to_form(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = self.modals.add_form_mut() else {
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

    pub(super) fn show_add_manual_mode(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = self.modals.add_form_mut() {
            cancel_add_form_qr_scan(form);
            form.mode = AddFormMode::Manual;
            form.error = None;
            form.qr_status = None;
            form.scroll_handle
                .set_offset(point(gpui::Pixels::ZERO, gpui::Pixels::ZERO));
        }
        cx.notify();
    }

    pub(super) fn show_add_qr_mode(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = self.modals.add_form_mut() {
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

    pub(super) fn start_add_qr_camera_scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.modals.add_form_mut() else {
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

    pub(super) fn cancel_add_qr_scan_from_ui(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = self.modals.add_form_mut()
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
        let Some(form) = self.modals.add_form_mut() else {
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
        let Some(form) = self.modals.add_form_mut() else {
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

    pub(super) fn choose_add_qr_image(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = self.modals.add_form_mut() else {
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
                            if let Some(form) = view.modals.add_form_mut() {
                                form.error = Some(view.i18n.text_with_str(
                                    "notification-file-picker-failed",
                                    "error",
                                    &err.to_string(),
                                ));
                            }
                            cx.notify();
                        }
                        Err(_) => {
                            if let Some(form) = view.modals.add_form_mut() {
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
            if let Some(form) = self.modals.add_form_mut() {
                form.error = Some(self.i18n.text_with_str(
                    "notification-qr-image-wrong-extension",
                    "file",
                    &display_file_name(&path),
                ));
            }
            cx.notify();
            return;
        }

        let Some(form) = self.modals.add_form_mut() else {
            return;
        };
        cancel_add_form_qr_scan(form);
        form.mode = AddFormMode::ScanQr;
        form.qr_scanning = true;
        form.qr_status = Some(self.i18n.text("add-reading-qr-image"));
        form.error = None;
        let scan_id = form.qr_scan_id;

        let task = self.runtime.spawn_blocking(move || read_add_qr_image(path));
        cx.spawn(async move |view: WeakEntity<RootView>, cx: &mut AsyncApp| {
            let result = task
                .await
                .map_err(|error| AddQrImageTaskError::Task(error.to_string()))
                .and_then(|result| result);
            let _ = view.update(cx, |view, cx| {
                view.finish_add_qr_image(scan_id, result, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_add_qr_image(
        &mut self,
        scan_id: u64,
        result: Result<String, AddQrImageTaskError>,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = self.modals.add_form_mut() else {
            return;
        };
        if scan_id != form.qr_scan_id || form.mode != AddFormMode::ScanQr {
            tracing::debug!(scan_id, "discarding stale add-code QR image result");
            return;
        }

        form.qr_scanning = false;
        match result {
            Ok(text) => {
                self.apply_add_qr_text(text, cx);
            }
            Err(error) => {
                let error = add_qr_image_error_message(error, &self.i18n);
                if let Some(form) = self.modals.add_form_mut() {
                    form.error = Some(self.i18n.text_with_str(
                        "notification-read-qr-image-failed",
                        "error",
                        &error,
                    ));
                    form.qr_status = None;
                }
            }
        }
        cx.notify();
    }

    fn apply_add_qr_text(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(form) = self.modals.add_form_mut() else {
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

    pub(super) fn submit_add_form(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.storage_task_in_progress {
            return;
        }
        let (editing_id, payload) = {
            let Some(form) = self.modals.add_form() else {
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
                    if let Some(form) = self.modals.add_form_mut() {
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
                        self.close_add_form();
                        self.reload_after_syncable_local_change(
                            self.i18n.text("notification-saved-local-entry"),
                            cx,
                        );
                    }
                    Err(err) => {
                        if let Some(form) = self.modals.add_form_mut() {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_image_worker_preserves_the_unreadable_path() {
        let path = std::env::temp_dir().join(format!(
            "baryon-missing-qr-image-{}.png",
            std::process::id()
        ));

        let error = read_add_qr_image(path.clone()).expect_err("missing file must fail");

        assert!(matches!(
            error,
            AddQrImageTaskError::Read {
                path: error_path,
                ..
            } if error_path == path
        ));
    }
}
