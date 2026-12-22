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
    pub(super) storage_task_in_progress: bool,
}

struct PasswordUnlockTaskOutput {
    service: LocalAuthenticatorService<AppSecretStore>,
    result: Result<(), AppError>,
    attempts: u8,
    max_attempts: u8,
    startup_status: authenticator_app::StartupStatus,
}

struct StorageMutationTaskOutput {
    service: LocalAuthenticatorService<AppSecretStore>,
    result: Result<(), AppError>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StorageMutation {
    AcceptFallback,
    EnablePasswordLock,
    DisablePasswordLock,
    SecureFallbackStorage,
    EnableBiometricUnlock,
    DisableBiometricUnlock,
    UnlockWithBiometric,
    ResetLocalData,
}

impl RootView {
    fn clone_service(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<LocalAuthenticatorService<AppSecretStore>> {
        match self.service.as_ref() {
            Ok(service) => Some(service.clone()),
            Err(error) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(error.clone()));
                cx.notify();
                None
            }
        }
    }

    fn clone_ready_service(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<LocalAuthenticatorService<AppSecretStore>> {
        let service = self.clone_service(cx)?;
        if service.is_ready() {
            Some(service)
        } else {
            self.state.notification = Some(self.i18n.text("notification-storage-not-ready"));
            cx.notify();
            None
        }
    }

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
        if self.reject_if_storage_task_in_progress(cx) {
            return;
        }
        let Some(mut service) = self.clone_service(cx) else {
            return;
        };
        let task = self.runtime.spawn(async move {
            let result = service.accept_fallback_storage().await;
            StorageMutationTaskOutput { service, result }
        });
        self.observe_storage_mutation(StorageMutation::AcceptFallback, task, cx);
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
        if self.security.storage_task_in_progress {
            return;
        }
        self.activate_modal(ActiveModal::Lock, cx);
        cx.notify();
    }

    pub(super) fn close_lock_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.storage_task_in_progress {
            return;
        }
        self.dismiss_modal(ActiveModalKind::Lock, cx);
        cx.notify();
    }

    pub(super) fn request_local_reset(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.storage_task_in_progress {
            return;
        }
        self.pending_reset = true;
        cx.notify();
    }

    pub(super) fn confirm_local_reset_value(&mut self, cx: &mut Context<Self>) {
        self.pending_reset = false;
        if self.storage_mutation_is_blocked(cx) {
            return;
        }
        let Some(mut service) = self.clone_service(cx) else {
            return;
        };

        let task = self.runtime.spawn(async move {
            let result = service.reset_local_data().await;
            StorageMutationTaskOutput { service, result }
        });
        self.observe_storage_mutation(StorageMutation::ResetLocalData, task, cx);
    }

    fn finish_local_reset(&mut self, cleanup_warning: Option<String>, cx: &mut Context<Self>) {
        self.loaded_items.clear();
        self.selected_item_id = None;
        self.state.search_query.clear();
        self.search_input
            .update(cx, |input, cx| input.set_text("", cx));
        self.security
            .unlock_password
            .update(cx, |input, cx| input.set_text("", cx));
        self.set_unlock_password_visible(false, cx);
        self.clear_lock_modal_inputs(cx);
        self.clear_import_modal_state(cx);
        self.clear_export_modal_inputs(cx);
        self.clear_backup_modal_inputs(cx);
        self.backup.draft_directory = None;
        let mut notification = self.i18n.text("notification-local-data-reset");
        match self.service.as_ref() {
            Ok(service) => {
                let new_vault_id = service.vault_id().to_string();
                match self
                    .runtime
                    .block_on(service.proton_signout_pending_vault_id())
                {
                    Ok(Some(pending_vault_id)) => {
                        notification = self.drop_proton_session_after_local_wipe(
                            notification,
                            &pending_vault_id,
                            cx,
                        );
                    }
                    Ok(None) => {
                        self.proton.session_service =
                            self.proton.session_service.with_vault_id(new_vault_id);
                    }
                    Err(err) => {
                        tracing::warn!(
                            %err,
                            "failed to read pending Proton sign-out flag after local reset; preserving marker for retry"
                        );
                        self.proton.session_service =
                            self.proton.session_service.with_vault_id(new_vault_id);
                        notification = self.clear_live_proton_session_with_cleanup_error(
                            notification,
                            &err.to_string(),
                            cx,
                        );
                    }
                }
            }
            Err(err) => {
                let err_message = err.clone();
                notification = self.clear_live_proton_session_with_cleanup_error(
                    notification,
                    &err_message,
                    cx,
                );
            }
        }
        if let Some(warning) = cleanup_warning {
            tracing::warn!(%warning, "obsolete secret cleanup failed after local data reset");
            notification = format!("{notification} ({warning})");
        }
        self.security.biometric_unlock_busy = false;
        self.refresh_security_state();
        self.refresh_backup_state();
        self.reload_current_items(notification);
    }

    pub(super) fn unlock_with_password(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_local_storage_unlock(cx);
    }

    fn clear_live_proton_session_with_cleanup_error(
        &mut self,
        notification: String,
        error: &str,
        cx: &mut Context<Self>,
    ) -> String {
        self.proton.clear_session();
        self.proton.key_unlock_required = false;
        self.proton.sync_queued = false;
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
        let message = self.i18n.text_with_two_str(
            "notification-proton-session-clear-failed",
            "message",
            &notification,
            "error",
            &compact_notification_error(error, &self.i18n),
        );
        self.proton.auth_status = ProtonAuthStatus::Error {
            message: message.clone(),
        };
        message
    }

    pub(super) fn drop_proton_session_after_local_wipe(
        &mut self,
        notification: String,
        pending_vault_id: &str,
        cx: &mut Context<Self>,
    ) -> String {
        let had_local_session = self.proton.has_session();
        let session_user_id = self
            .proton
            .session()
            .map(|session| session.user_id.raw().to_string());

        self.proton.clear_session();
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

        let sign_out_service = self.proton.session_service.with_vault_id(pending_vault_id);
        if let Ok(service) = self.service.as_ref() {
            self.proton.session_service = self
                .proton
                .session_service
                .with_vault_id(service.vault_id());
        }

        let sign_out_result = sign_out_service.sign_out();
        if let Some(user_id) = session_user_id.as_deref()
            && let Err(err) = sign_out_service
                .store()
                .delete_account_key_passphrases(user_id)
        {
            tracing::warn!(
                %err,
                "failed to clear Proton account key passphrases after local storage wipe"
            );
        }

        match sign_out_result {
            Ok(()) => {
                if let Ok(service) = self.service.as_ref()
                    && let Err(err) = self
                        .runtime
                        .block_on(service.clear_proton_signout_pending())
                {
                    tracing::warn!(
                        %err,
                        "failed to clear pending Proton sign-out flag after local storage wipe"
                    );
                }
                if had_local_session {
                    tracing::info!("cleared Proton session after local storage wipe");
                    self.i18n.text_with_str(
                        "notification-proton-session-cleared",
                        "message",
                        &notification,
                    )
                } else {
                    notification
                }
            }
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
        if self.security.storage_task_in_progress || self.security.biometric_unlock_busy {
            return;
        }
        let password = self.security.unlock_password.read(cx).text();
        if password.is_empty() {
            self.state.notification = Some(self.i18n.text("notification-enter-app-lock-password"));
            self.autofocused_password_prompt = None;
            cx.notify();
            return;
        }
        let Some(mut service) = self.clone_service(cx) else {
            return;
        };

        self.security.storage_task_in_progress = true;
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
        self.security.storage_task_in_progress = false;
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
                let base_notification = self.i18n.text("notification-max-unlock-attempts-reset");
                let notification = match self.service.as_ref() {
                    Ok(service) => {
                        let new_vault_id = service.vault_id().to_string();
                        match self
                            .runtime
                            .block_on(service.proton_signout_pending_vault_id())
                        {
                            Ok(Some(pending_vault_id)) => self
                                .drop_proton_session_after_local_wipe(
                                    base_notification,
                                    &pending_vault_id,
                                    cx,
                                ),
                            Ok(None) => {
                                self.proton.session_service =
                                    self.proton.session_service.with_vault_id(new_vault_id);
                                base_notification
                            }
                            Err(err) => {
                                self.proton.session_service =
                                    self.proton.session_service.with_vault_id(new_vault_id);
                                self.clear_live_proton_session_with_cleanup_error(
                                    base_notification,
                                    &err.to_string(),
                                    cx,
                                )
                            }
                        }
                    }
                    Err(err) => {
                        let err_message = err.clone();
                        self.clear_live_proton_session_with_cleanup_error(
                            base_notification,
                            &err_message,
                            cx,
                        )
                    }
                };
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
        if self.security.biometric_unlock_busy || self.security.storage_task_in_progress {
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
        if let Err(error) = verification_result {
            self.security.biometric_unlock_busy = false;
            self.state.notification = Some(self.i18n.text_with_str(
                "notification-biometric-failed",
                "error",
                &compact_notification_error(&error, &self.i18n),
            ));
            cx.notify();
            return;
        }
        if self.security.storage_task_in_progress {
            self.security.biometric_unlock_busy = false;
            cx.notify();
            return;
        }
        let Some(mut service) = self.clone_ready_service(cx) else {
            self.security.biometric_unlock_busy = false;
            return;
        };
        let task = self.runtime.spawn(async move {
            let result = service.enable_biometric_unlock().await;
            StorageMutationTaskOutput { service, result }
        });
        self.observe_storage_mutation(StorageMutation::EnableBiometricUnlock, task, cx);
    }

    pub(super) fn disable_biometric_unlock(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.biometric_unlock_busy || self.security.storage_task_in_progress {
            return;
        }
        let Some(mut service) = self.clone_ready_service(cx) else {
            return;
        };
        self.security.biometric_unlock_busy = true;
        let task = self.runtime.spawn(async move {
            let result = service.disable_biometric_unlock().await;
            StorageMutationTaskOutput { service, result }
        });
        self.observe_storage_mutation(StorageMutation::DisableBiometricUnlock, task, cx);
    }

    pub(super) fn unlock_with_biometric(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.security.biometric_unlock_busy || self.security.storage_task_in_progress {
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
        if let Err(error) = verification_result {
            self.security.biometric_unlock_busy = false;
            self.state.notification = Some(self.i18n.text_with_str(
                "notification-biometric-failed",
                "error",
                &compact_notification_error(&error, &self.i18n),
            ));
            cx.notify();
            return;
        }
        if self.security.storage_task_in_progress {
            self.security.biometric_unlock_busy = false;
            cx.notify();
            return;
        }
        let Some(mut service) = self.clone_service(cx) else {
            self.security.biometric_unlock_busy = false;
            return;
        };
        let task = self.runtime.spawn(async move {
            let result = service.unlock_with_biometric_secret().await;
            StorageMutationTaskOutput { service, result }
        });
        self.observe_storage_mutation(StorageMutation::UnlockWithBiometric, task, cx);
    }

    pub(super) fn enable_password_lock(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.storage_mutation_is_blocked(cx) {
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
        let Some(mut service) = self.clone_ready_service(cx) else {
            return;
        };

        let task = self.runtime.spawn(async move {
            let result = service.enable_password_lock(&password).await;
            StorageMutationTaskOutput { service, result }
        });
        self.observe_storage_mutation(StorageMutation::EnablePasswordLock, task, cx);
    }

    pub(super) fn disable_password_lock(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.storage_mutation_is_blocked(cx) {
            return;
        }
        if self.security.storage_key_source != Some(StorageKeySource::Password) {
            cx.notify();
            return;
        }
        let Some(mut service) = self.clone_ready_service(cx) else {
            return;
        };

        let task = self.runtime.spawn(async move {
            let result = service.disable_password_lock().await;
            StorageMutationTaskOutput { service, result }
        });
        self.observe_storage_mutation(StorageMutation::DisablePasswordLock, task, cx);
    }

    pub(super) fn secure_fallback_storage(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.storage_mutation_is_blocked(cx) {
            return;
        }
        let Some(mut service) = self.clone_ready_service(cx) else {
            return;
        };

        let task = self.runtime.spawn(async move {
            let result = service.secure_fallback_storage().await;
            StorageMutationTaskOutput { service, result }
        });
        self.observe_storage_mutation(StorageMutation::SecureFallbackStorage, task, cx);
    }

    fn storage_mutation_is_blocked(&mut self, cx: &mut Context<Self>) -> bool {
        if self.reject_if_storage_task_in_progress(cx) {
            return true;
        }
        let blocked = self.security.biometric_unlock_busy
            || self.import.in_progress
            || self.export.in_progress
            || self.backup.in_progress
            || self.proton.sync_in_progress
            || matches!(self.proton.auth_status, ProtonAuthStatus::Busy { .. });
        if blocked {
            self.state.notification = Some(self.i18n.text("notification-storage-operation-busy"));
            self.notification_lifetime = NotificationLifetime::default();
            cx.notify();
        }
        blocked
    }

    pub(super) fn reject_if_storage_task_in_progress(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.security.storage_task_in_progress {
            return false;
        }
        self.state.notification = Some(self.i18n.text("notification-storage-operation-busy"));
        self.notification_lifetime = NotificationLifetime::default();
        cx.notify();
        true
    }

    fn observe_storage_mutation(
        &mut self,
        operation: StorageMutation,
        task: tokio::task::JoinHandle<StorageMutationTaskOutput>,
        cx: &mut Context<Self>,
    ) {
        self.security.storage_task_in_progress = true;
        cx.spawn(async move |view: WeakEntity<RootView>, cx: &mut AsyncApp| {
            let result = task.await.map_err(|error| error.to_string());
            let _ = view.update(cx, |view, cx| {
                view.finish_storage_mutation(operation, result, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_storage_mutation(
        &mut self,
        operation: StorageMutation,
        output: Result<StorageMutationTaskOutput, String>,
        cx: &mut Context<Self>,
    ) {
        self.security.storage_task_in_progress = false;
        if matches!(
            operation,
            StorageMutation::EnableBiometricUnlock
                | StorageMutation::DisableBiometricUnlock
                | StorageMutation::UnlockWithBiometric
        ) {
            self.security.biometric_unlock_busy = false;
        }
        let StorageMutationTaskOutput { service, result } = match output {
            Ok(output) => output,
            Err(error) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(error));
                cx.notify();
                return;
            }
        };
        self.service = Ok(service);

        match (operation, result) {
            (StorageMutation::AcceptFallback, Ok(())) => {
                self.refresh_security_state();
                self.reload_current_items(self.i18n.text("notification-fallback-accepted"));
                self.request_automatic_proton_sync(
                    Some(self.i18n.text("notification-proton-sync-started")),
                    cx,
                );
            }
            (StorageMutation::EnablePasswordLock, Ok(())) => {
                self.dismiss_modal(ActiveModalKind::Lock, cx);
                self.clear_lock_modal_inputs(cx);
                self.refresh_security_state();
                self.state.notification =
                    Some(self.i18n.text("notification-password-lock-updated"));
            }
            (
                StorageMutation::EnablePasswordLock,
                Err(AppError::SecretCleanupFailed { cleanup_error, .. }),
            ) => {
                tracing::warn!(%cleanup_error, "obsolete secret cleanup failed after enabling password lock");
                self.dismiss_modal(ActiveModalKind::Lock, cx);
                self.clear_lock_modal_inputs(cx);
                self.refresh_security_state();
                self.state.notification = Some(format!(
                    "{} ({cleanup_error})",
                    self.i18n.text("notification-password-lock-updated")
                ));
            }
            (StorageMutation::DisablePasswordLock, Ok(())) => {
                self.refresh_security_state();
                self.reload_current_items(self.i18n.text("notification-app-lock-disabled"));
            }
            (
                StorageMutation::DisablePasswordLock,
                Err(AppError::SecretCleanupFailed { cleanup_error, .. }),
            ) => {
                tracing::warn!(%cleanup_error, "obsolete secret cleanup failed after disabling password lock");
                self.refresh_security_state();
                self.reload_current_items(format!(
                    "{} ({cleanup_error})",
                    self.i18n.text("notification-app-lock-disabled")
                ));
            }
            (StorageMutation::SecureFallbackStorage, Ok(())) => {
                self.refresh_security_state();
                self.reload_current_items(self.i18n.text("notification-storage-key-secured"));
            }
            (
                StorageMutation::SecureFallbackStorage,
                Err(AppError::SecretCleanupFailed { cleanup_error, .. }),
            ) => {
                tracing::warn!(%cleanup_error, "obsolete secret cleanup failed after securing fallback storage");
                self.refresh_security_state();
                self.reload_current_items(format!(
                    "{} ({cleanup_error})",
                    self.i18n.text("notification-storage-key-secured")
                ));
            }
            (StorageMutation::EnableBiometricUnlock, Ok(())) => {
                self.refresh_security_state();
                self.state.notification = Some(self.i18n.text("notification-biometric-enabled"));
            }
            (StorageMutation::DisableBiometricUnlock, Ok(())) => {
                self.refresh_security_state();
                self.state.notification = Some(self.i18n.text("notification-biometric-disabled"));
            }
            (StorageMutation::UnlockWithBiometric, Ok(())) => {
                self.security
                    .unlock_password
                    .update(cx, |input, cx| input.set_text("", cx));
                self.set_unlock_password_visible(false, cx);
                self.refresh_security_state();
                self.refresh_backup_state();
                self.reload_current_items(self.i18n.text("notification-biometric-unlocked"));
                self.request_automatic_proton_sync(
                    Some(self.i18n.text("notification-proton-sync-started")),
                    cx,
                );
            }
            (StorageMutation::ResetLocalData, Ok(())) => self.finish_local_reset(None, cx),
            (
                StorageMutation::ResetLocalData,
                Err(AppError::SecretCleanupFailed { cleanup_error, .. }),
            ) => self.finish_local_reset(Some(cleanup_error), cx),
            (StorageMutation::ResetLocalData, Err(AppError::PostWipeKeyInitFailed(error))) => {
                self.finish_local_reset(None, cx);
                self.state = AuthenticatorAppState::new(AppStatus::Error(error));
            }
            (StorageMutation::SecureFallbackStorage, Err(error)) => {
                self.state.notification = Some(self.i18n.text_with_str(
                    "notification-storage-key-secure-failed",
                    "error",
                    &error.to_string(),
                ));
            }
            (
                StorageMutation::EnableBiometricUnlock
                | StorageMutation::DisableBiometricUnlock
                | StorageMutation::UnlockWithBiometric,
                Err(error),
            ) => {
                self.refresh_security_state();
                self.state.notification = Some(self.i18n.text_with_str(
                    "notification-biometric-failed",
                    "error",
                    &compact_notification_error(&error.to_string(), &self.i18n),
                ));
            }
            (_, Err(error)) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(error.to_string()));
            }
        }
        cx.notify();
    }

    #[cfg(test)]
    pub(super) fn finish_storage_mutation_for_reset_cleanup_warning_test(
        &mut self,
        service: LocalAuthenticatorService<AppSecretStore>,
        cx: &mut Context<Self>,
    ) {
        self.finish_storage_mutation(
            StorageMutation::ResetLocalData,
            Ok(StorageMutationTaskOutput {
                service,
                result: Err(AppError::SecretCleanupFailed {
                    operation: "local data was reset",
                    cleanup_error: "keyring busy".to_string(),
                }),
            }),
            cx,
        );
    }
}
