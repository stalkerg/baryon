// SPDX-License-Identifier: GPL-3.0-only

use super::*;

pub(super) struct SecurityUiState {
    pub(super) unlock_password: Entity<TextInput>,
    pub(super) unlock_password_visible: bool,
    pub(super) lock_password: Entity<TextInput>,
    pub(super) lock_password_confirmation: Entity<TextInput>,
    pub(super) storage_key_source: Option<StorageKeySource>,
    pub(super) biometric_unlock_enabled: bool,
    pub(super) biometric_unlock_busy: bool,
    pub(super) password_task_in_progress: bool,
}

struct PasswordUnlockTaskOutput {
    service: LocalAuthenticatorService<AppSecretStore>,
    result: Result<(), AppError>,
    attempts: u8,
    max_attempts: u8,
    startup_status: authenticator_app::StartupStatus,
}

struct PasswordLockTaskOutput {
    service: LocalAuthenticatorService<AppSecretStore>,
    result: Result<(), AppError>,
}

impl RootView {
    pub(super) fn refresh_security_state(&mut self) {
        self.security.storage_key_source = load_storage_key_source(&self.runtime, &self.service);
        self.security.biometric_unlock_enabled =
            load_biometric_unlock_enabled(&self.runtime, &self.service);
    }

    pub(super) fn accept_fallback(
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

    pub(super) fn set_unlock_password_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.security.unlock_password_visible = visible;
        self.security
            .unlock_password
            .update(cx, |input, cx| input.set_secure_visible(visible, cx));
    }

    pub(super) fn toggle_unlock_password_visibility(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_unlock_password_visible(!self.security.unlock_password_visible, cx);
        cx.notify();
    }

    pub(super) fn open_lock_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_modal(ActiveModal::Lock);
        cx.notify();
    }

    pub(super) fn close_lock_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.password_task_in_progress {
            return;
        }
        self.dismiss_modal(ActiveModalKind::Lock);
        self.security
            .lock_password
            .update(cx, |input, cx| input.set_text("", cx));
        self.security
            .lock_password_confirmation
            .update(cx, |input, cx| input.set_text("", cx));
        cx.notify();
    }

    pub(super) fn request_local_reset(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.password_task_in_progress {
            return;
        }
        self.pending_reset = true;
        cx.notify();
    }

    pub(super) fn confirm_local_reset_value(&mut self, cx: &mut Context<Self>) {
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
                    self.security
                        .unlock_password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.set_unlock_password_visible(false, cx);
                    self.security
                        .lock_password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.security
                        .lock_password_confirmation
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.import
                        .password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.set_import_password_visible(false, cx);
                    self.cancel_import_camera_scan();
                    self.import.modal_step = ImportModalStep::SourcePicker;
                    self.import.pending_paths.clear();
                    self.import.feedback = None;
                    self.export
                        .password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.export
                        .password_confirmation
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.set_export_passwords_visible(false, cx);
                    let mut notification = self.i18n.text("notification-local-data-reset");
                    if reset_from_locked_storage {
                        notification = self.drop_proton_session_after_local_wipe(notification, cx);
                    }
                    self.security.biometric_unlock_busy = false;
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

    pub(super) fn unlock_with_password(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_local_storage_unlock(cx);
    }

    pub(super) fn drop_proton_session_after_local_wipe(
        &mut self,
        notification: String,
        cx: &mut Context<Self>,
    ) -> String {
        let had_local_session = self.proton.session.is_some();
        let session_user_id = self
            .proton
            .session
            .as_ref()
            .map(|session| session.user_id.raw().to_string());

        self.proton.session = None;
        self.proton.pending_second_factor = None;
        self.proton.key_unlock_required = false;
        self.proton.sync_queued = false;
        self.proton.auth_status = ProtonAuthStatus::SignedOut;
        self.proton.auth_feedback = None;
        self.proton
            .password
            .update(cx, |input, cx| input.set_text("", cx));
        self.proton
            .second_factor_code
            .update(cx, |input, cx| input.set_text("", cx));
        self.proton
            .key_password
            .update(cx, |input, cx| input.set_text("", cx));

        let sign_out_result = self.proton.session_service.sign_out();
        if let Some(user_id) = session_user_id.as_deref()
            && let Err(err) = self
                .proton
                .session_service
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

    pub(super) fn submit_local_storage_unlock(&mut self, cx: &mut Context<Self>) {
        if self.security.password_task_in_progress {
            return;
        }
        let password = self.security.unlock_password.read(cx).text();
        if password.is_empty() {
            self.state.notification = Some(self.i18n.text("notification-enter-app-lock-password"));
            self.autofocused_password_prompt = None;
            cx.notify();
            return;
        }
        let mut service = match self.service.as_ref() {
            Ok(service) => service.clone(),
            Err(error) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(error.clone()));
                cx.notify();
                return;
            }
        };

        self.security.password_task_in_progress = true;
        let task = self.runtime.spawn(async move {
            let result = service.unlock_with_password(&password).await;
            let attempts = service.failed_unlock_attempts();
            let max_attempts = service.max_failed_unlock_attempts();
            let startup_status = service.startup_status().clone();
            PasswordUnlockTaskOutput {
                service,
                result,
                attempts,
                max_attempts,
                startup_status,
            }
        });
        cx.spawn(async move |view: WeakEntity<RootView>, cx: &mut AsyncApp| {
            let result = task.await.map_err(|error| error.to_string());
            let _ = view.update(cx, |view, cx| {
                view.finish_local_storage_unlock(result, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_local_storage_unlock(
        &mut self,
        result: Result<PasswordUnlockTaskOutput, String>,
        cx: &mut Context<Self>,
    ) {
        self.security.password_task_in_progress = false;
        let PasswordUnlockTaskOutput {
            service,
            result,
            attempts,
            max_attempts,
            startup_status,
        } = match result {
            Ok(result) => result,
            Err(error) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(error));
                cx.notify();
                return;
            }
        };
        self.service = Ok(service);

        match result {
            Ok(()) => {
                self.security
                    .unlock_password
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
            Err(authenticator_app::AppError::TooManyFailedUnlockAttempts) => {
                self.security
                    .unlock_password
                    .update(cx, |input, cx| input.set_text("", cx));
                self.set_unlock_password_visible(false, cx);
                self.loaded_items.clear();
                self.state.search_query.clear();
                let notification = self.drop_proton_session_after_local_wipe(
                    self.i18n.text("notification-max-unlock-attempts-reset"),
                    cx,
                );
                self.security.biometric_unlock_busy = false;
                self.refresh_security_state();
                self.refresh_backup_state();
                self.reload_current_items(notification);
            }
            Err(error) => {
                self.state = AuthenticatorAppState::new(AppStatus::from(&startup_status));
                self.state.notification = Some(self.i18n.text_with_three_str(
                    "notification-unlock-failed",
                    "error",
                    &error.to_string(),
                    "attempts",
                    &attempts.to_string(),
                    "max",
                    &max_attempts.to_string(),
                ));
                self.autofocused_password_prompt = None;
            }
        }
        cx.notify();
    }
    pub(super) fn start_enable_biometric_unlock(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.biometric_unlock_busy || self.security.password_task_in_progress {
            return;
        }
        if self.security.storage_key_source != Some(StorageKeySource::Password) {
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

        self.security.biometric_unlock_busy = true;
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

    pub(super) fn finish_enable_biometric_unlock(
        &mut self,
        verification_result: Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        self.security.biometric_unlock_busy = false;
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

    pub(super) fn disable_biometric_unlock(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.biometric_unlock_busy || self.security.password_task_in_progress {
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

    pub(super) fn unlock_with_biometric(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.biometric_unlock_busy || self.security.password_task_in_progress {
            return;
        }
        if !self.security.biometric_unlock_enabled {
            self.state.notification = Some(self.i18n.text("notification-biometric-not-enabled"));
            cx.notify();
            return;
        }
        self.security.biometric_unlock_busy = true;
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

    pub(super) fn finish_biometric_unlock(
        &mut self,
        verification_result: Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        self.security.biometric_unlock_busy = false;
        match verification_result {
            Ok(()) => match self.service.as_mut() {
                Ok(service) => match self
                    .runtime
                    .block_on(service.unlock_with_biometric_secret())
                {
                    Ok(()) => {
                        self.security
                            .unlock_password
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

    pub(super) fn enable_password_lock(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.password_task_in_progress {
            return;
        }
        let password = self.security.lock_password.read(cx).text();
        let confirmation = self.security.lock_password_confirmation.read(cx).text();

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
        let mut service = match self.service.as_ref() {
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

        self.security.password_task_in_progress = true;
        let task = self.runtime.spawn(async move {
            let result = service.enable_password_lock(&password).await;
            PasswordLockTaskOutput { service, result }
        });
        cx.spawn(async move |view: WeakEntity<RootView>, cx: &mut AsyncApp| {
            let result = task.await.map_err(|error| error.to_string());
            let _ = view.update(cx, |view, cx| {
                view.finish_enable_password_lock(result, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_enable_password_lock(
        &mut self,
        result: Result<PasswordLockTaskOutput, String>,
        cx: &mut Context<Self>,
    ) {
        self.security.password_task_in_progress = false;
        let PasswordLockTaskOutput { service, result } = match result {
            Ok(result) => result,
            Err(error) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(error));
                cx.notify();
                return;
            }
        };
        self.service = Ok(service);

        match result {
            Ok(()) => {
                self.security
                    .lock_password
                    .update(cx, |input, cx| input.set_text("", cx));
                self.security
                    .lock_password_confirmation
                    .update(cx, |input, cx| input.set_text("", cx));
                self.dismiss_modal(ActiveModalKind::Lock);
                self.refresh_security_state();
                self.state.notification =
                    Some(self.i18n.text("notification-password-lock-updated"));
            }
            Err(error) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(error.to_string()));
            }
        }
        cx.notify();
    }
    pub(super) fn disable_password_lock(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.storage_key_source != Some(StorageKeySource::Password) {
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

    pub(super) fn secure_fallback_storage(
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
}
