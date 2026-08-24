// SPDX-License-Identifier: GPL-3.0-only

use super::*;

pub(super) struct ImportUiState {
    pub(super) source: ImportSource,
    pub(super) modal_step: ImportModalStep,
    pub(super) pending_paths: Vec<PathBuf>,
    pub(super) feedback: Option<String>,
    pub(super) password: Entity<TextInput>,
    pub(super) password_visible: bool,
    pub(super) camera_scanning: bool,
    pub(super) camera_scan_id: u64,
    pub(super) camera_cancel: Option<Arc<AtomicBool>>,
    pub(super) camera_preview: Option<Arc<Image>>,
    pub(super) in_progress: bool,
}

enum ImportFileFailure {
    InvalidExtension(PathBuf),
    UnsupportedProvider(PathBuf),
    Read { path: PathBuf, error: String },
    Import { path: PathBuf, error: AppError },
}

enum ImportTaskOutcome {
    Complete {
        report: ImportRunReport,
        failures: Vec<ImportFileFailure>,
    },
    NeedsPassword(PathBuf),
    WrongPassword,
}

async fn run_import_task(
    service: LocalAuthenticatorService<AppSecretStore>,
    source: ImportSource,
    paths: Vec<PathBuf>,
    password: Option<String>,
) -> ImportTaskOutcome {
    let has_password = password
        .as_deref()
        .is_some_and(|password| !password.is_empty());
    let mut report = ImportRunReport {
        files: paths.len(),
        ..ImportRunReport::default()
    };
    let mut failures = Vec::new();

    for path in paths {
        if !import_source_has_valid_extension(source, &path) {
            failures.push(ImportFileFailure::InvalidExtension(path));
            continue;
        }
        let Some(provider) = import_source_provider_for_path(source, &path, has_password) else {
            failures.push(ImportFileFailure::UnsupportedProvider(path));
            continue;
        };
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                failures.push(ImportFileFailure::Read {
                    path,
                    error: error.to_string(),
                });
                continue;
            }
        };
        match service
            .import_from_bytes(provider, &bytes, password.as_deref())
            .await
        {
            Ok(summary) => apply_import_summary_to_report(&mut report, summary),
            Err(AppError::ImportExport(ImportError::BadPassword)) if has_password => {
                return ImportTaskOutcome::WrongPassword;
            }
            Err(AppError::ImportExport(ImportError::MissingPassword))
                if !has_password && import_source_can_retry_with_password(source) =>
            {
                return ImportTaskOutcome::NeedsPassword(path);
            }
            Err(error) => {
                failures.push(ImportFileFailure::Import { path, error });
            }
        }
    }

    ImportTaskOutcome::Complete { report, failures }
}

impl RootView {
    pub(super) fn open_import_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.storage_task_in_progress {
            return;
        }
        if self.import.in_progress {
            self.activate_modal(ActiveModal::Import);
            cx.notify();
            return;
        }
        self.activate_modal(ActiveModal::Import);
        self.import.modal_step = ImportModalStep::SourcePicker;
        self.import.feedback = None;
        self.import.pending_paths.clear();
        self.import
            .password
            .update(cx, |input, cx| input.set_text("", cx));
        self.set_import_password_visible(false, cx);
        cx.notify();
    }

    pub(super) fn select_import_source(&mut self, source: ImportSource, cx: &mut Context<Self>) {
        if self.import.in_progress {
            return;
        }
        self.import.source = source;
        self.import.modal_step = ImportModalStep::Instructions;
        self.import.feedback = None;
        self.import.pending_paths.clear();
        self.import
            .password
            .update(cx, |input, cx| input.set_text("", cx));
        self.set_import_password_visible(false, cx);
        self.cancel_import_camera_scan();
        cx.notify();
    }

    pub(super) fn close_import_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.import.in_progress {
            return;
        }
        tracing::debug!(
            camera_scanning = self.import.camera_scanning,
            "closing import modal"
        );
        self.dismiss_modal(ActiveModalKind::Import);
        self.import.modal_step = ImportModalStep::SourcePicker;
        self.import.feedback = None;
        self.import.pending_paths.clear();
        self.import
            .password
            .update(cx, |input, cx| input.set_text("", cx));
        self.set_import_password_visible(false, cx);
        cx.notify();
    }

    pub(super) fn cancel_import_camera_scan_from_ui(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.import.camera_scanning {
            tracing::debug!("cancelling camera QR scan from import modal");
            self.cancel_import_camera_scan();
            self.import.feedback = Some(self.i18n.text("notification-camera-scan-cancelled"));
            self.state.notification = Some(self.i18n.text("notification-camera-scan-cancelled"));
            self.notification_lifetime = NotificationLifetime::default();
        }
        cx.notify();
    }

    pub(super) fn set_import_password_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.import.password_visible = visible;
        self.import
            .password
            .update(cx, |input, cx| input.set_secure_visible(visible, cx));
    }

    pub(super) fn cancel_import_camera_scan(&mut self) {
        if let Some(cancelled) = self.import.camera_cancel.take() {
            cancelled.store(true, Ordering::Relaxed);
        }
        self.import.camera_scanning = false;
        self.import.camera_preview = None;
        self.import.camera_scan_id = self.import.camera_scan_id.wrapping_add(1);
    }

    pub(super) fn toggle_import_password_visibility(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_import_password_visible(!self.import.password_visible, cx);
        cx.notify();
    }

    pub(super) fn choose_import_file(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.import.in_progress || self.import.camera_scanning {
            return;
        }
        self.open_import_dialog(window, cx);
    }

    pub(super) fn choose_import_camera(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.import.in_progress || self.security.storage_task_in_progress {
            return;
        }
        if self.import.source != ImportSource::Google {
            self.import.feedback = Some(self.i18n.text("import-camera-google-only"));
            cx.notify();
            return;
        }
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                let service = service.clone();
                self.cancel_import_camera_scan();
                let scan_id = self.import.camera_scan_id;
                let cancelled = Arc::new(AtomicBool::new(false));
                self.import.camera_cancel = Some(cancelled.clone());
                self.import.camera_scanning = true;
                self.import.camera_preview = None;
                self.import.feedback = Some(self.i18n.text("import-camera-point-google"));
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
                self.import.feedback = Some(self.i18n.text("notification-storage-not-ready"));
                cx.notify();
            }
            Err(err) => {
                self.import.feedback = Some(err.clone());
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
        if scan_id != self.import.camera_scan_id
            || !self.modal_open(ActiveModalKind::Import)
            || self.import.source != ImportSource::Google
        {
            return;
        }

        match event {
            CameraScanEvent::Status(status) => {
                let status = localize_camera_message(&status, &self.i18n);
                tracing::info!(scan_id, status = %status, "camera QR scan status");
                self.import.feedback = Some(status);
            }
            CameraScanEvent::Preview(preview) => {
                tracing::debug!(
                    scan_id,
                    width = preview.width,
                    height = preview.height,
                    "camera QR scan preview received"
                );
                self.import.camera_preview =
                    Some(Arc::new(Image::from_bytes(ImageFormat::Png, preview.png)));
            }
        }
        cx.notify();
    }

    fn open_import_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.import.feedback = None;
        if !import_source_supported(self.import.source) {
            self.import.feedback = Some(self.i18n.text_with_str(
                "import-unsupported-source-file",
                "source",
                import_source_label(self.import.source),
            ));
            cx.notify();
            return;
        }
        let multiple = import_source_allows_multiple_files(self.import.source);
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
                            view.import.feedback = Some(view.i18n.text_with_str(
                                "import-file-picker-failed",
                                "error",
                                &err.to_string(),
                            ));
                            cx.notify();
                        }
                        Err(_) => {
                            view.import.feedback = Some(view.i18n.text("import-dialog-closed"));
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
        if scan_id != self.import.camera_scan_id {
            tracing::debug!(scan_id, "discarding stale camera QR scan result");
            return;
        }
        if !self.modal_open(ActiveModalKind::Import) || self.import.source != ImportSource::Google {
            self.cancel_import_camera_scan();
            cx.notify();
            return;
        }
        self.import.camera_scanning = false;
        self.import.camera_cancel = None;

        let text = match result {
            Ok(text) => text,
            Err(error) => {
                let error = localize_camera_message(&error, &self.i18n);
                self.import.feedback = Some(error.clone());
                self.state.notification = Some(error);
                self.notification_lifetime = NotificationLifetime::default();
                cx.notify();
                return;
            }
        };

        self.import.in_progress = true;
        self.import.feedback = Some(self.i18n.text("status-working"));
        let task = self.runtime.spawn(async move {
            service
                .import_from_bytes(
                    ImportProvider::GoogleAuthenticatorUri,
                    text.as_bytes(),
                    None,
                )
                .await
        });
        cx.spawn(async move |view: WeakEntity<RootView>, cx: &mut AsyncApp| {
            let result = task.await.map_err(|error| error.to_string());
            let _ = view.update(cx, |view, cx| {
                view.finish_google_camera_import(result, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_google_camera_import(
        &mut self,
        result: Result<Result<authenticator_app::ImportSummary, AppError>, String>,
        cx: &mut Context<Self>,
    ) {
        self.import.in_progress = false;
        let mut report = ImportRunReport {
            files: 1,
            ..ImportRunReport::default()
        };
        match result {
            Ok(Ok(summary)) => apply_import_summary_to_report(&mut report, summary),
            Ok(Err(error)) => report.failed_files.push(import_failure_message(
                ImportSource::Google,
                &self.i18n.text("import-camera-scan-source"),
                ImportFailureReason::from_app_error(&error),
                &self.i18n,
            )),
            Err(error) => report.failed_files.push(import_failure_message(
                ImportSource::Google,
                &self.i18n.text("import-camera-scan-source"),
                ImportFailureReason::Other(error),
                &self.i18n,
            )),
        }
        self.apply_import_report(report, cx);
    }

    pub(super) fn submit_import_password(&mut self, cx: &mut Context<Self>) {
        if self.import.in_progress {
            return;
        }
        let password = self.import.password.read(cx).text();
        if password.is_empty() {
            self.import.feedback = Some(self.i18n.text("import-password-required-feedback"));
            cx.notify();
            return;
        }
        let paths = self.import.pending_paths.clone();
        if paths.is_empty() {
            self.import.feedback = Some(self.i18n.text("import-choose-file-again"));
            self.import.modal_step = ImportModalStep::Instructions;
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
        if self.import.in_progress || self.security.storage_task_in_progress {
            return;
        }

        let source = self.import.source;
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                let service = service.clone();
                self.import.in_progress = true;
                self.import.feedback = Some(self.i18n.text("status-working"));
                let task = self
                    .runtime
                    .spawn(run_import_task(service, source, paths, password));
                cx.spawn(async move |view: WeakEntity<RootView>, cx: &mut AsyncApp| {
                    let result = task.await.map_err(|error| error.to_string());
                    let _ = view.update(cx, |view, cx| {
                        view.finish_import_task(source, result, cx);
                    });
                })
                .detach();
            }
            Ok(_) => self.import.feedback = Some(self.i18n.text("notification-storage-not-ready")),
            Err(err) => self.import.feedback = Some(err.clone()),
        }
        cx.notify();
    }

    fn finish_import_task(
        &mut self,
        source: ImportSource,
        result: Result<ImportTaskOutcome, String>,
        cx: &mut Context<Self>,
    ) {
        self.import.in_progress = false;
        match result {
            Ok(ImportTaskOutcome::Complete {
                mut report,
                failures,
            }) => {
                report.failed_files.extend(
                    failures
                        .into_iter()
                        .map(|failure| self.import_file_failure_message(source, failure)),
                );
                self.apply_import_report(report, cx);
            }
            Ok(ImportTaskOutcome::NeedsPassword(path)) => {
                self.import.modal_step = ImportModalStep::Password;
                self.import.pending_paths = vec![path];
                self.import.feedback = None;
                self.import
                    .password
                    .update(cx, |input, cx| input.set_text("", cx));
                self.set_import_password_visible(false, cx);
            }
            Ok(ImportTaskOutcome::WrongPassword) => {
                let message = self.i18n.text("import-wrong-password-feedback");
                self.import.feedback = Some(message.clone());
                self.state.notification = Some(message);
                self.notification_lifetime = NotificationLifetime::default();
            }
            Err(error) => {
                let message = self.i18n.text_with_two_str(
                    "import-failure-generic",
                    "file",
                    import_source_label(source),
                    "error",
                    &error,
                );
                self.import.feedback = Some(message.clone());
                self.state.notification = Some(message);
                self.notification_lifetime = NotificationLifetime::default();
            }
        }
        cx.notify();
    }

    fn import_file_failure_message(
        &self,
        source: ImportSource,
        failure: ImportFileFailure,
    ) -> String {
        match failure {
            ImportFileFailure::InvalidExtension(path) => {
                import_source_extension_error(source, &path, &self.i18n).unwrap_or_else(|| {
                    self.i18n.text_with_two_str(
                        "import-provider-unsupported",
                        "file",
                        &display_file_name(&path),
                        "source",
                        import_source_label(source),
                    )
                })
            }
            ImportFileFailure::UnsupportedProvider(path) => self.i18n.text_with_two_str(
                "import-provider-unsupported",
                "file",
                &display_file_name(&path),
                "source",
                import_source_label(source),
            ),
            ImportFileFailure::Read { path, error } => self.i18n.text_with_two_str(
                "import-read-file-failed",
                "file",
                &display_file_name(&path),
                "error",
                &error,
            ),
            ImportFileFailure::Import { path, error } => import_failure_message(
                source,
                &display_file_name(&path),
                ImportFailureReason::from_app_error(&error),
                &self.i18n,
            ),
        }
    }

    fn apply_import_report(&mut self, report: ImportRunReport, cx: &mut Context<Self>) {
        let detail = import_run_detail(&report, &self.i18n);
        self.import.feedback = Some(detail);
        let notification = import_result_notification(&report, &self.i18n);
        if report.imported > 0 {
            self.dismiss_modal(ActiveModalKind::Import);
            self.import.modal_step = ImportModalStep::SourcePicker;
            self.import.feedback = None;
            self.import.pending_paths.clear();
            self.import.camera_preview = None;
            self.import
                .password
                .update(cx, |input, cx| input.set_text("", cx));
            self.set_import_password_visible(false, cx);
            self.reload_after_syncable_local_change(notification, cx);
        } else {
            self.state.notification = Some(notification);
        }
        self.notification_lifetime = NotificationLifetime::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_service(runtime: &Runtime) -> LocalAuthenticatorService<AppSecretStore> {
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

    fn temporary_import_file(extension: &str, bytes: &[u8]) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time should be after Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "baryon-import-test-{}-{unique}.{extension}",
            std::process::id()
        ));
        fs::write(&path, bytes).expect("test import file should be written");
        path
    }

    #[test]
    fn import_task_reports_invalid_extensions_without_reading_the_file() {
        let runtime = Runtime::new().expect("test runtime should open");
        let service = test_service(&runtime);

        let outcome = runtime.block_on(run_import_task(
            service,
            ImportSource::Aegis,
            vec![PathBuf::from("not-an-aegis-export.bin")],
            None,
        ));

        let ImportTaskOutcome::Complete { report, failures } = outcome else {
            panic!("invalid extension should produce a completed report");
        };
        assert_eq!(report.files, 1);
        assert_eq!(report.imported, 0);
        assert_eq!(failures.len(), 1);
        assert!(matches!(
            &failures[0],
            ImportFileFailure::InvalidExtension(path)
                if path == &PathBuf::from("not-an-aegis-export.bin")
        ));
    }

    #[test]
    fn import_task_uses_typed_password_failures() {
        let runtime = Runtime::new().expect("test runtime should open");
        let service = test_service(&runtime);
        let path = temporary_import_file(
            "txt",
            include_bytes!(
                "../../../authenticator-import/test_data/authenticator/ente/encrypted.lowcomplexity.txt"
            ),
        );

        let without_password = runtime.block_on(run_import_task(
            service.clone(),
            ImportSource::Ente,
            vec![path.clone()],
            None,
        ));
        assert!(matches!(
            without_password,
            ImportTaskOutcome::NeedsPassword(ref pending_path) if pending_path == &path
        ));

        let wrong_password = runtime.block_on(run_import_task(
            service,
            ImportSource::Ente,
            vec![path.clone()],
            Some("wrong-password".to_string()),
        ));
        assert!(matches!(wrong_password, ImportTaskOutcome::WrongPassword));

        fs::remove_file(path).expect("test import file should be removed");
    }
}
