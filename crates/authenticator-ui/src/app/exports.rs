// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use zeroize::Zeroizing;

pub(super) enum ExportProtection {
    Plaintext,
    Encrypted(Zeroizing<String>),
}

impl ExportProtection {
    fn password(&self) -> Option<&str> {
        match self {
            Self::Plaintext => None,
            Self::Encrypted(password) => Some(password.as_str()),
        }
    }
}

pub(super) struct ExportUiState {
    pub(super) password: Entity<TextInput>,
    pub(super) password_confirmation: Entity<TextInput>,
    pub(super) passwords_visible: bool,
    pub(super) in_progress: bool,
}

enum ExportTaskError {
    Export(AppError),
    Write(std::io::Error),
    Task(String),
}

impl RootView {
    pub(super) fn open_export_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.storage_task_in_progress {
            return;
        }
        self.activate_modal(ActiveModal::Export, cx);
        self.set_export_passwords_visible(false, cx);
        cx.notify();
    }

    pub(super) fn close_export_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss_modal(ActiveModalKind::Export, cx);
        cx.notify();
    }

    pub(super) fn set_export_passwords_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.export.passwords_visible = visible;
        for input in [
            self.export.password.clone(),
            self.export.password_confirmation.clone(),
        ] {
            input.update(cx, |input, cx| input.set_secure_visible(visible, cx));
        }
    }

    pub(super) fn toggle_export_password_visibility(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_export_passwords_visible(!self.export.passwords_visible, cx);
        cx.notify();
    }

    pub(super) fn choose_export_path(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.export.in_progress {
            return;
        }
        let password = self.export.password.read(cx).text();
        let confirmation = self.export.password_confirmation.read(cx).text();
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
        self.open_export_dialog(
            ExportProtection::Encrypted(Zeroizing::new(password)),
            window,
            cx,
        );
    }

    pub(super) fn choose_export_without_password(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.export.in_progress {
            return;
        }
        self.export
            .password
            .update(cx, |input, cx| input.set_text("", cx));
        self.export
            .password_confirmation
            .update(cx, |input, cx| input.set_text("", cx));
        self.set_export_passwords_visible(false, cx);
        self.open_export_dialog(ExportProtection::Plaintext, window, cx);
    }

    fn open_export_dialog(
        &mut self,
        protection: ExportProtection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let directory = default_dialog_dir();
        let receiver = cx.prompt_for_new_path(&directory, Some("baryon-export.json"));
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = receiver.await;
                let _ = cx.update(|_, cx| {
                    view.update(cx, |view, cx| match result {
                        Ok(Ok(Some(path))) => view.export_to_path(path, protection, cx),
                        Ok(Ok(None)) => {
                            cx.notify();
                        }
                        Ok(Err(err)) => {
                            view.state.notification = Some(err.to_string());
                            view.notification_lifetime = NotificationLifetime::default();
                            cx.notify();
                        }
                        Err(_) => {
                            view.state.notification = Some(view.i18n.text("export-dialog-closed"));
                            view.notification_lifetime = NotificationLifetime::default();
                            cx.notify();
                        }
                    });
                });
            })
            .detach();
    }

    pub(super) fn export_to_path(
        &mut self,
        path: PathBuf,
        protection: ExportProtection,
        cx: &mut Context<Self>,
    ) {
        if self.export.in_progress || self.security.storage_task_in_progress {
            return;
        }

        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                let service = service.clone();
                let result_path = path.clone();
                self.export.in_progress = true;
                let task = self.runtime.spawn(async move {
                    let json = service
                        .export_to_proton_json(protection.password())
                        .await
                        .map_err(ExportTaskError::Export)?;
                    authenticator_app::write_private_file_atomically(&path, json.as_bytes())
                        .map_err(ExportTaskError::Write)
                });
                cx.spawn(async move |view: WeakEntity<RootView>, cx: &mut AsyncApp| {
                    let result = task
                        .await
                        .unwrap_or_else(|err| Err(ExportTaskError::Task(err.to_string())));
                    let _ = view.update(cx, |view, cx| {
                        view.finish_export(result_path, result, cx);
                    });
                })
                .detach();
            }
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"))
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn finish_export(
        &mut self,
        path: PathBuf,
        result: Result<(), ExportTaskError>,
        cx: &mut Context<Self>,
    ) {
        self.export.in_progress = false;
        match result {
            Ok(()) => {
                self.dismiss_modal(ActiveModalKind::Export, cx);
                self.clear_export_modal_inputs(cx);
                self.state.notification = Some(self.i18n.text_with_str(
                    "export-success",
                    "file",
                    &display_file_name(&path),
                ));
            }
            Err(ExportTaskError::Write(err)) => {
                self.state.notification = Some(self.i18n.text_with_str(
                    "export-write-failed",
                    "error",
                    &err.to_string(),
                ));
                self.notification_lifetime = NotificationLifetime::default();
            }
            Err(ExportTaskError::Export(err)) => {
                self.state.notification = Some(err.to_string());
                self.notification_lifetime = NotificationLifetime::default();
            }
            Err(ExportTaskError::Task(err)) => {
                self.state.notification = Some(err);
                self.notification_lifetime = NotificationLifetime::default();
            }
        }
        cx.notify();
    }
}
