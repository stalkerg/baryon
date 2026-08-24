// SPDX-License-Identifier: GPL-3.0-only

use super::*;

pub(super) struct BackupUiState {
    pub(super) password: Entity<TextInput>,
    pub(super) password_confirmation: Entity<TextInput>,
    pub(super) directory: Option<PathBuf>,
    pub(super) last_backup_epoch: Option<i64>,
}

impl RootView {
    pub(super) fn refresh_backup_state(&mut self) {
        self.backup.directory = self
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
        self.backup.last_backup_epoch = load_last_backup_epoch(&self.runtime, &self.service);
    }

    pub(super) fn backup_notification(&mut self, notification: String) -> String {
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

    pub(super) fn open_backup_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_modal(ActiveModal::Backup);
        cx.notify();
    }

    pub(super) fn toggle_automatic_backup(
        &mut self,
        event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.backup.directory.is_some() {
            self.disable_automatic_backup(event, window, cx);
        } else {
            self.open_backup_modal(event, window, cx);
        }
    }

    pub(super) fn close_backup_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss_modal(ActiveModalKind::Backup);
        self.backup
            .password
            .update(cx, |input, cx| input.set_text("", cx));
        self.backup
            .password_confirmation
            .update(cx, |input, cx| input.set_text("", cx));
        cx.notify();
    }

    pub(super) fn choose_backup_directory(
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
                                view.backup.directory = Some(path);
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

    pub(super) fn configure_automatic_backup(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(directory) = self.backup.directory.clone() else {
            self.state.notification = Some(self.i18n.text("backup-choose-folder-first"));
            cx.notify();
            return;
        };
        let password = self.backup.password.read(cx).text();
        let confirmation = self.backup.password_confirmation.read(cx).text();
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
                        self.dismiss_modal(ActiveModalKind::Backup);
                        self.refresh_backup_state();
                        self.backup
                            .password
                            .update(cx, |input, cx| input.set_text("", cx));
                        self.backup
                            .password_confirmation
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

    pub(super) fn disable_automatic_backup(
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
                        self.dismiss_modal(ActiveModalKind::Backup);
                        self.backup
                            .password
                            .update(cx, |input, cx| input.set_text("", cx));
                        self.backup
                            .password_confirmation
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

    pub(super) fn run_backup_now(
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
}
