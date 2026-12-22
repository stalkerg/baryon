// SPDX-License-Identifier: GPL-3.0-only

use super::*;

pub(super) struct BackupUiState {
    pub(super) password: Entity<TextInput>,
    pub(super) password_confirmation: Entity<TextInput>,
    pub(super) directory: Option<PathBuf>,
    pub(super) draft_directory: Option<PathBuf>,
    pub(super) last_backup_epoch: Option<i64>,
    pub(super) in_progress: bool,
    pub(super) pending_auto_notification: Option<String>,
}

fn should_publish_backup_result(
    notification: Option<&str>,
    current_notification: Option<&str>,
    has_queued_backup: bool,
    is_error: bool,
) -> bool {
    if is_error {
        return true;
    }
    !has_queued_backup
        && notification.is_none_or(|notification| current_notification == Some(notification))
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
        self.backup.draft_directory = self.backup.directory.clone();
        self.backup.last_backup_epoch = load_last_backup_epoch(&self.runtime, &self.service);
    }

    pub(super) fn start_configured_backup(
        &mut self,
        notification: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.security.storage_task_in_progress {
            return;
        }
        if self.backup.in_progress {
            if let Some(notification) = notification {
                self.backup.pending_auto_notification = Some(notification);
            }
            return;
        }

        let service = match self.service.as_ref() {
            Ok(service) if service.is_ready() => service.clone(),
            Ok(_) => {
                if notification.is_none() {
                    self.state.notification =
                        Some(self.i18n.text("notification-storage-not-ready"));
                }
                return;
            }
            Err(error) => {
                if notification.is_none() {
                    self.state = AuthenticatorAppState::new(AppStatus::Error(error.clone()));
                }
                return;
            }
        };

        self.backup.in_progress = true;
        let task = self
            .runtime
            .spawn(async move { service.run_configured_backup().await });
        cx.spawn(async move |view: WeakEntity<RootView>, cx: &mut AsyncApp| {
            let result = task.await.map_err(|error| error.to_string());
            let _ = view.update(cx, |view, cx| {
                view.finish_configured_backup(notification, result, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_configured_backup(
        &mut self,
        notification: Option<String>,
        result: Result<Result<Option<authenticator_app::BackupWriteSummary>, AppError>, String>,
        cx: &mut Context<Self>,
    ) {
        self.backup.in_progress = false;
        let queued_notification = self.backup.pending_auto_notification.take();
        let is_error = matches!(&result, Ok(Err(_)) | Err(_));
        let publish_result = should_publish_backup_result(
            notification.as_deref(),
            self.state.notification.as_deref(),
            queued_notification.is_some(),
            is_error,
        );

        match (notification, result) {
            (Some(notification), Ok(Ok(Some(summary)))) => {
                self.backup.last_backup_epoch = Some(unix_now() as i64);
                if publish_result {
                    self.state.notification = Some(if summary.pruned.is_empty() {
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
                    });
                }
            }
            (Some(notification), Ok(Ok(None))) => {
                if publish_result {
                    self.state.notification = Some(notification);
                }
            }
            (Some(notification), Ok(Err(error))) => {
                if publish_result {
                    self.state.notification = Some(self.i18n.text_with_two_str(
                        "notification-backup-failed",
                        "message",
                        &notification,
                        "error",
                        &error.to_string(),
                    ));
                }
            }
            (Some(notification), Err(error)) => {
                if publish_result {
                    self.state.notification = Some(self.i18n.text_with_two_str(
                        "notification-backup-failed",
                        "message",
                        &notification,
                        "error",
                        &error,
                    ));
                }
            }
            (None, Ok(Ok(Some(summary)))) => {
                self.backup.last_backup_epoch = Some(unix_now() as i64);
                if publish_result {
                    self.state.notification = Some(self.i18n.text_with_two_str(
                        "backup-written",
                        "file",
                        &display_file_name(&summary.path),
                        "count",
                        &summary.pruned.len().to_string(),
                    ));
                }
            }
            (None, Ok(Ok(None))) => {
                if publish_result {
                    self.state.notification =
                        Some(self.i18n.text("backup-not-configured-notification"));
                }
            }
            (None, Ok(Err(error))) => {
                if publish_result {
                    self.state.notification = Some(error.to_string());
                }
            }
            (None, Err(error)) => {
                if publish_result {
                    self.state.notification = Some(error);
                }
            }
        }

        if publish_result {
            self.notification_lifetime = NotificationLifetime::default();
        }
        if let Some(notification) = queued_notification {
            self.start_configured_backup(Some(notification), cx);
        }
        cx.notify();
    }
    pub(super) fn open_backup_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.storage_task_in_progress {
            return;
        }
        self.backup.draft_directory = self.backup.directory.clone();
        self.activate_modal(ActiveModal::Backup, cx);
        cx.notify();
    }

    pub(super) fn toggle_automatic_backup(
        &mut self,
        event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.backup.in_progress || self.security.storage_task_in_progress {
            return;
        }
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
        self.dismiss_modal(ActiveModalKind::Backup, cx);
        cx.notify();
    }

    pub(super) fn choose_backup_directory(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.backup.in_progress || self.security.storage_task_in_progress {
            return;
        }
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
                                view.backup.draft_directory = Some(path);
                                cx.notify();
                            }
                        }
                        Ok(Ok(None)) => {
                            cx.notify();
                        }
                        Ok(Err(err)) => {
                            view.state.notification = Some(err.to_string());
                            view.notification_lifetime = NotificationLifetime::default();
                            cx.notify();
                        }
                        Err(_) => {
                            view.state.notification = Some(view.i18n.text("backup-dialog-closed"));
                            view.notification_lifetime = NotificationLifetime::default();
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
        if self.backup.in_progress || self.security.storage_task_in_progress {
            return;
        }
        let Some(directory) = self.backup.draft_directory.clone() else {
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
            Err(error) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(error));
                cx.notify();
                return;
            }
        };
        let service = match self.service.as_ref() {
            Ok(service) if service.is_ready() => service.clone(),
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"));
                cx.notify();
                return;
            }
            Err(error) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(error.clone()));
                cx.notify();
                return;
            }
        };

        self.backup.in_progress = true;
        let result_directory = directory.clone();
        let task = self.runtime.spawn(async move {
            service
                .configure_automatic_backup(&directory, &password, &home_dir)
                .await
        });
        cx.spawn(async move |view: WeakEntity<RootView>, cx: &mut AsyncApp| {
            let result = task.await.map_err(|error| error.to_string());
            let _ = view.update(cx, |view, cx| {
                view.finish_configure_automatic_backup(result_directory, result, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_configure_automatic_backup(
        &mut self,
        directory: PathBuf,
        result: Result<Result<(), AppError>, String>,
        cx: &mut Context<Self>,
    ) {
        self.backup.in_progress = false;
        match result {
            Ok(Ok(())) => {
                self.backup.directory = Some(directory.clone());
                self.backup.draft_directory = Some(directory);
                self.dismiss_modal(ActiveModalKind::Backup, cx);
                self.clear_backup_modal_inputs(cx);
                let configured = self.i18n.text("backup-configured");
                self.state.notification = Some(configured.clone());
                self.notification_lifetime = NotificationLifetime::default();
                self.start_configured_backup(Some(configured), cx);
            }
            Ok(Err(error)) => {
                self.state.notification = Some(error.to_string());
                self.notification_lifetime = NotificationLifetime::default();
            }
            Err(error) => {
                self.state.notification = Some(error);
                self.notification_lifetime = NotificationLifetime::default();
            }
        }
        cx.notify();
    }

    pub(super) fn disable_automatic_backup(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.backup.in_progress || self.security.storage_task_in_progress {
            return;
        }
        let service = match self.service.as_ref() {
            Ok(service) if service.is_ready() => service.clone(),
            Ok(_) => {
                self.state.notification = Some(self.i18n.text("notification-storage-not-ready"));
                cx.notify();
                return;
            }
            Err(error) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(error.clone()));
                cx.notify();
                return;
            }
        };

        self.backup.in_progress = true;
        let task = self
            .runtime
            .spawn(async move { service.disable_automatic_backup().await });
        cx.spawn(async move |view: WeakEntity<RootView>, cx: &mut AsyncApp| {
            let result = task.await.map_err(|error| error.to_string());
            let _ = view.update(cx, |view, cx| {
                view.finish_disable_automatic_backup(result, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_disable_automatic_backup(
        &mut self,
        result: Result<Result<(), AppError>, String>,
        cx: &mut Context<Self>,
    ) {
        self.backup.in_progress = false;
        match result {
            Ok(Ok(())) => {
                self.backup.directory = None;
                self.backup.draft_directory = None;
                self.backup.last_backup_epoch = None;
                self.backup.pending_auto_notification = None;
                self.dismiss_modal(ActiveModalKind::Backup, cx);
                self.clear_backup_modal_inputs(cx);
                self.state.notification = Some(self.i18n.text("backup-disabled-notification"));
            }
            Ok(Err(error)) => {
                self.state.notification = Some(error.to_string());
                self.notification_lifetime = NotificationLifetime::default();
            }
            Err(error) => {
                self.state.notification = Some(error);
                self.notification_lifetime = NotificationLifetime::default();
            }
        }
        cx.notify();
    }

    pub(super) fn run_backup_now(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_configured_backup(None, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::should_publish_backup_result;

    #[test]
    fn stale_or_superseded_backup_results_do_not_replace_notifications() {
        assert!(should_publish_backup_result(
            Some("saved"),
            Some("saved"),
            false,
            false
        ));
        assert!(!should_publish_backup_result(
            Some("saved"),
            Some("syncing"),
            false,
            false
        ));
        assert!(!should_publish_backup_result(
            Some("saved"),
            Some("saved"),
            true,
            false
        ));
        assert!(should_publish_backup_result(
            None,
            Some("anything"),
            false,
            false
        ));
        assert!(should_publish_backup_result(
            Some("saved"),
            Some("syncing"),
            false,
            true
        ));
        assert!(should_publish_backup_result(
            Some("saved"),
            Some("saved"),
            true,
            true
        ));
    }
}
