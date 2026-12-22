// SPDX-License-Identifier: GPL-3.0-only

use super::*;

pub(super) enum ProtonSessionState {
    SignedOut,
    AwaitingSecondFactor(PendingSecondFactorSession),
    Authenticated(ProtonAPISession),
}

impl ProtonSessionState {
    pub(super) fn session(&self) -> Option<&ProtonAPISession> {
        match self {
            Self::Authenticated(session) => Some(session),
            Self::SignedOut | Self::AwaitingSecondFactor(_) => None,
        }
    }

    pub(super) fn has_session(&self) -> bool {
        self.session().is_some()
    }

    fn take_pending_second_factor(&mut self) -> Option<PendingSecondFactorSession> {
        match std::mem::replace(self, Self::SignedOut) {
            Self::AwaitingSecondFactor(pending) => Some(pending),
            state => {
                *self = state;
                None
            }
        }
    }
}

pub(super) struct ProtonUiState {
    pub(super) session_service: ProtonSessionService<AppSecretStore>,
    pub(super) session_state: ProtonSessionState,
    pub(super) auth_status: ProtonAuthStatus,
    pub(super) auth_feedback: Option<String>,
    pub(super) sync_in_progress: bool,
    pub(super) sync_queued: bool,
    pub(super) key_unlock_required: bool,
    pub(super) username: Entity<TextInput>,
    pub(super) password: Entity<TextInput>,
    pub(super) second_factor_code: Entity<TextInput>,
    pub(super) key_password: Entity<TextInput>,
}

impl ProtonUiState {
    pub(super) fn session(&self) -> Option<&ProtonAPISession> {
        self.session_state.session()
    }

    pub(super) fn has_session(&self) -> bool {
        self.session_state.has_session()
    }

    pub(super) fn clear_session(&mut self) {
        self.session_state = ProtonSessionState::SignedOut;
    }

    fn set_session(&mut self, session: ProtonAPISession) {
        self.session_state = ProtonSessionState::Authenticated(session);
    }

    fn set_pending_second_factor(&mut self, pending: PendingSecondFactorSession) {
        self.session_state = ProtonSessionState::AwaitingSecondFactor(pending);
    }

    fn take_pending_second_factor(&mut self) -> Option<PendingSecondFactorSession> {
        self.session_state.take_pending_second_factor()
    }
}

impl RootView {
    pub(super) fn start_initial_proton_sync(&mut self, cx: &mut Context<Self>) {
        self.request_automatic_proton_sync(
            Some(self.i18n.text("notification-proton-sync-started")),
            cx,
        );
    }

    fn open_sync_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_modal(ActiveModal::Sync, cx);
        cx.notify();
    }

    pub(super) fn close_sync_modal(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss_modal(ActiveModalKind::Sync, cx);
        cx.notify();
    }

    pub(super) fn open_proton_signup(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.open_url(PROTON_SIGNUP_URL);
        self.state.notification = Some(self.i18n.text("notification-opened-proton-signup"));
        cx.notify();
    }

    pub(super) fn sync_proton_reorder_after_local_move(
        &mut self,
        _moved_item_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match auto_proton_sync_action(
            self.proton.has_session(),
            self.local_service_ready(),
            self.proton.sync_in_progress,
            matches!(self.proton.auth_status, ProtonAuthStatus::Busy { .. }),
        ) {
            AutoProtonSyncAction::Skip => return,
            AutoProtonSyncAction::Queue => {
                self.proton.sync_queued = true;
                tracing::debug!("Proton reorder replay queued behind active sync");
                return;
            }
            AutoProtonSyncAction::Start => {}
        }
        let Some(session) = self.proton.session().cloned() else {
            return;
        };
        let service = match self.service.clone() {
            Ok(service) if service.is_ready() => service,
            _ => return,
        };

        self.proton.sync_in_progress = true;
        let task = self.runtime.spawn(async move {
            let mut session = session;
            service
                .replay_pending_order_with_proton(&mut session)
                .await
                .map_err(ProtonSyncTaskError::Sync)
        });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = match task.await {
                    Ok(result) => result,
                    Err(err) => Err(ProtonSyncTaskError::Task(format!(
                        "Proton reorder task failed: {err}"
                    ))),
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
        result: Result<PendingOrderReplay, ProtonSyncTaskError>,
        cx: &mut Context<Self>,
    ) {
        self.proton.sync_in_progress = false;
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
            Err(error) => {
                let message = error.to_string();
                self.state.notification = Some(self.i18n.text_with_str(
                    "notification-reorder-proton-failed",
                    "message",
                    &message,
                ));
            }
        }
        if self.proton.sync_queued {
            self.proton.sync_queued = false;
            self.request_automatic_proton_sync(None, cx);
        }
        cx.notify();
    }

    pub(super) fn sign_in_proton(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_proton_sign_in(window, cx);
    }

    pub(super) fn ensure_pending_proton_signout_resolved(&mut self) -> Result<(), String> {
        let service = match self.service.as_ref() {
            Ok(service) => service,
            Err(error) => return Err(error.clone()),
        };
        let Some(pending_vault_id) = self
            .runtime
            .block_on(service.proton_signout_pending_vault_id())
            .map_err(|err| err.to_string())?
        else {
            return Ok(());
        };
        self.proton
            .session_service
            .with_vault_id(&pending_vault_id)
            .sign_out()
            .map_err(|err| err.to_string())?;
        self.runtime
            .block_on(service.clear_proton_signout_pending())
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub(super) fn submit_proton_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reject_if_storage_task_in_progress(cx) {
            return;
        }
        if let Err(err) = self.ensure_pending_proton_signout_resolved() {
            let message = self.i18n.text_with_two_str(
                "notification-proton-session-clear-failed",
                "message",
                &self.i18n.text("notification-local-data-reset"),
                "error",
                &compact_notification_error(&err, &self.i18n),
            );
            self.proton.auth_status = ProtonAuthStatus::Error {
                message: message.clone(),
            };
            self.state.notification = Some(message);
            cx.notify();
            return;
        }
        let username = self.proton.username.read(cx).text().trim().to_string();
        let password = self.proton.password.read(cx).text();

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

        self.proton.auth_status = ProtonAuthStatus::Busy {
            message: self.i18n.text("notification-signing-in-proton"),
        };
        self.proton.auth_feedback = None;
        self.state.notification = Some(self.i18n.text("notification-signing-in-proton"));
        self.proton
            .password
            .update(cx, |input, cx| input.set_text("", cx));
        self.proton
            .second_factor_code
            .update(cx, |input, cx| input.set_text("", cx));

        let service = self.proton.session_service.clone();
        let login_username = username.clone();
        let task = self
            .runtime
            .spawn(async move { service.begin_login(login_username, &password).await });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = match task.await {
                    Ok(result) => result.map_err(ProtonSessionTaskError::Session),
                    Err(err) => Err(ProtonSessionTaskError::Task(format!(
                        "Proton sign-in task failed: {err}"
                    ))),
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
        result: Result<ProtonLoginOutcome, ProtonSessionTaskError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(ProtonLoginOutcome::Ready { session }) => {
                let username = session.username.clone();
                self.proton.set_session(session);
                self.proton.key_unlock_required = false;
                self.proton.auth_status = ProtonAuthStatus::Authenticated { username };
                self.proton.auth_feedback = None;
                self.dismiss_modal(ActiveModalKind::Sync, cx);
                self.ready_tab = ReadyTab::Tokens;
                self.proton
                    .second_factor_code
                    .update(cx, |input, cx| input.set_text("", cx));
                self.state.notification =
                    Some(self.i18n.text("notification-proton-session-stored"));
                self.start_proton_sync(cx);
            }
            Ok(ProtonLoginOutcome::NeedsSecondFactor { pending }) => {
                self.proton.set_pending_second_factor(pending);
                self.proton.key_unlock_required = false;
                self.proton.auth_status = ProtonAuthStatus::AwaitingSecondFactor { username };
                self.proton.auth_feedback = None;
                self.state.notification =
                    Some(self.i18n.text("notification-enter-proton-2fa-full"));
            }
            Err(error) => {
                let message = error.to_string();
                self.proton.clear_session();
                self.proton.key_unlock_required = false;
                self.proton.auth_status = ProtonAuthStatus::Error {
                    message: message.clone(),
                };
                self.proton.auth_feedback = None;
                self.state.notification = Some(self.i18n.text_with_str(
                    "notification-proton-signin-failed",
                    "message",
                    &message,
                ));
            }
        }
        cx.notify();
    }

    pub(super) fn verify_proton_second_factor(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_proton_second_factor(window, cx);
    }

    pub(super) fn submit_proton_second_factor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.reject_if_storage_task_in_progress(cx) {
            return;
        }
        let Some(mut pending) = self.proton.take_pending_second_factor() else {
            self.state.notification =
                Some(self.i18n.text("notification-start-proton-signin-first"));
            cx.notify();
            return;
        };
        let code = self
            .proton
            .second_factor_code
            .read(cx)
            .text()
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect::<String>();
        if code.is_empty() {
            self.proton.set_pending_second_factor(pending);
            let message = self.i18n.text("notification-enter-proton-2fa");
            self.proton.auth_feedback = Some(message.clone());
            self.state.notification = Some(message);
            cx.notify();
            return;
        }
        let username = match &self.proton.auth_status {
            ProtonAuthStatus::AwaitingSecondFactor { username } => username.clone(),
            _ => self.i18n.text("proton-account-fallback"),
        };

        self.proton.auth_status = ProtonAuthStatus::Busy {
            message: self.i18n.text("notification-verifying-proton-2fa"),
        };
        self.proton.auth_feedback = None;
        self.state.notification = Some(self.i18n.text("notification-verifying-proton-2fa"));

        let service = self.proton.session_service.clone();
        let task = self.runtime.spawn(async move {
            match service.complete_second_factor(&mut pending, code).await {
                Ok(session) => ProtonSecondFactorTaskResult::Ready(session),
                Err(err) => ProtonSecondFactorTaskResult::Failed {
                    pending,
                    username,
                    error: err,
                },
            }
        });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = task.await.map_err(|err| {
                    ProtonSessionTaskError::Task(format!("Proton 2FA task failed: {err}"))
                });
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
        result: Result<ProtonSecondFactorTaskResult, ProtonSessionTaskError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(ProtonSecondFactorTaskResult::Ready(session)) => {
                let username = session.username.clone();
                self.proton.set_session(session);
                self.proton.key_unlock_required = false;
                self.proton.auth_status = ProtonAuthStatus::Authenticated { username };
                self.proton.auth_feedback = None;
                self.dismiss_modal(ActiveModalKind::Sync, cx);
                self.ready_tab = ReadyTab::Tokens;
                self.proton
                    .second_factor_code
                    .update(cx, |input, cx| input.set_text("", cx));
                self.state.notification = Some(self.i18n.text("notification-proton-2fa-accepted"));
                self.start_proton_sync(cx);
            }
            Ok(ProtonSecondFactorTaskResult::Failed {
                pending,
                username,
                error,
            }) => {
                let key_failure_kind = error.proton_key_failure_kind();
                let message = error.to_string();
                let compact_error = compact_notification_error(&message, &self.i18n);
                tracing::warn!(
                    second_factor_accepted = pending.second_factor_was_accepted(),
                    error = %compact_error,
                    "Proton two-factor sign-in failed"
                );

                if pending.second_factor_was_accepted() {
                    let session = pending.into_session();
                    let username = session.username.clone();
                    self.proton.set_session(session);
                    self.proton.key_unlock_required = matches!(
                        key_failure_kind,
                        Some(
                            ProtonKeyFailureKind::PasswordRejected
                                | ProtonKeyFailureKind::KeyPassphraseUnavailable
                        )
                    );
                    self.proton.auth_status = ProtonAuthStatus::Authenticated { username };
                    let feedback = if self.proton.key_unlock_required
                        || key_failure_kind == Some(ProtonKeyFailureKind::ReauthenticationRequired)
                    {
                        proton_key_unlock_failure_notification(
                            key_failure_kind,
                            &message,
                            &self.i18n,
                        )
                    } else {
                        self.i18n.text_with_str(
                            "notification-proton-2fa-accepted-setup-failed",
                            "message",
                            &compact_error,
                        )
                    };
                    self.proton.auth_feedback = Some(feedback.clone());
                    self.state.notification = Some(feedback);
                } else {
                    self.proton.set_pending_second_factor(pending);
                    self.proton.key_unlock_required = false;
                    self.proton.auth_status = ProtonAuthStatus::AwaitingSecondFactor { username };
                    let feedback = self.i18n.text_with_str(
                        "notification-proton-2fa-failed",
                        "message",
                        &compact_error,
                    );
                    self.proton.auth_feedback = Some(feedback.clone());
                    self.state.notification = Some(feedback);
                }
            }
            Err(error) => {
                let message = error.to_string();
                self.proton.clear_session();
                self.proton.key_unlock_required = false;
                self.proton.auth_status = ProtonAuthStatus::Error {
                    message: message.clone(),
                };
                self.proton.auth_feedback = None;
                self.state.notification = Some(message);
            }
        }
        cx.notify();
    }

    pub(super) fn cancel_proton_second_factor(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.proton.clear_session();
        self.proton.key_unlock_required = false;
        self.proton.auth_status = ProtonAuthStatus::SignedOut;
        self.proton.auth_feedback = None;
        self.proton
            .second_factor_code
            .update(cx, |input, cx| input.set_text("", cx));
        self.state.notification = Some(self.i18n.text("notification-proton-signin-cancelled"));
        cx.notify();
    }

    pub(super) fn toggle_proton_sync(
        &mut self,
        event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.reject_if_storage_task_in_progress(cx) {
            return;
        }
        if self.proton.sync_in_progress
            || matches!(self.proton.auth_status, ProtonAuthStatus::Busy { .. })
        {
            self.state.notification = Some(self.i18n.text("notification-device-sync-busy"));
            cx.notify();
            return;
        }

        match self.proton.auth_status {
            ProtonAuthStatus::SignedOut | ProtonAuthStatus::AwaitingSecondFactor { .. } => {
                self.open_sync_modal(event, window, cx)
            }
            ProtonAuthStatus::Authenticated { .. } => self.sign_out_proton(event, window, cx),
            ProtonAuthStatus::Error { .. } if self.proton.has_session() => {
                self.sign_out_proton(event, window, cx)
            }
            ProtonAuthStatus::Error { .. } => self.open_sync_modal(event, window, cx),
            ProtonAuthStatus::Busy { .. } => {}
        }
    }

    pub(super) fn sign_out_proton(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.reject_if_storage_task_in_progress(cx) {
            return;
        }
        if self.proton.sync_in_progress
            || matches!(self.proton.auth_status, ProtonAuthStatus::Busy { .. })
        {
            self.state.notification = Some(self.i18n.text("notification-device-sync-busy"));
            cx.notify();
            return;
        }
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

        self.proton.key_unlock_required = false;
        self.proton.sync_queued = false;
        self.proton.auth_feedback = None;
        self.proton.auth_status = ProtonAuthStatus::Busy {
            message: self.i18n.text("notification-sync-disabled"),
        };
        self.state.notification = Some(self.i18n.text("notification-sync-disabled"));
        self.proton
            .second_factor_code
            .update(cx, |input, cx| input.set_text("", cx));

        let session_service = self.proton.session_service.clone();
        let session = self.proton.session().cloned();
        let task = self.runtime.spawn(async move {
            let mut report = ProtonSyncDisableReport::default();
            if let Some(mut session) = session {
                report.final_sync_attempted = true;
                report.final_sync_completed = match service.sync_with_proton(&mut session).await {
                    Ok(_) => true,
                    Err(error) => {
                        tracing::warn!(%error, "final Proton sync before sign-out failed");
                        false
                    }
                };
                report.remote_sign_out_completed = match session.end_from_session().await {
                    Ok(completed) => completed,
                    Err(error) => {
                        tracing::warn!(%error, "remote Proton sign-out failed");
                        false
                    }
                };
            }
            service
                .disconnect_proton_sync_state()
                .await
                .map_err(ProtonSyncDisableTaskError::Disconnect)?;
            session_service
                .sign_out()
                .map_err(ProtonSyncDisableTaskError::Session)?;
            Ok::<_, ProtonSyncDisableTaskError>(report)
        });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = match task.await {
                    Ok(result) => result,
                    Err(err) => Err(ProtonSyncDisableTaskError::Task(format!(
                        "Proton sync-disable task failed: {err}"
                    ))),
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

    pub(super) fn request_automatic_proton_sync(
        &mut self,
        started_notification: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.security.storage_task_in_progress {
            tracing::debug!("automatic Proton Authenticator sync skipped during storage update");
            return;
        }
        match auto_proton_sync_action(
            self.proton.has_session(),
            self.local_service_ready(),
            self.proton.sync_in_progress,
            matches!(self.proton.auth_status, ProtonAuthStatus::Busy { .. }),
        ) {
            AutoProtonSyncAction::Skip => {
                tracing::debug!(
                    has_session = self.proton.has_session(),
                    storage_ready = self.local_service_ready(),
                    "automatic Proton Authenticator sync skipped"
                );
            }
            AutoProtonSyncAction::Start => {
                self.start_proton_sync_with_notification(started_notification, cx);
            }
            AutoProtonSyncAction::Queue => {
                self.proton.sync_queued = true;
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
        if self.reject_if_storage_task_in_progress(cx) {
            return;
        }
        if matches!(self.proton.auth_status, ProtonAuthStatus::Busy { .. }) {
            return;
        }
        if self.proton.sync_in_progress {
            self.state.notification =
                Some(self.i18n.text("notification-proton-sync-already-running"));
            return;
        }
        let Some(session) = self.proton.session().cloned() else {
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

        self.proton.sync_in_progress = true;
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

    pub(super) fn sync_proton_now(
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
        self.proton.sync_in_progress = false;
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
                if let Some(session) = self.proton.session() {
                    self.proton.auth_status = ProtonAuthStatus::Authenticated {
                        username: session.username.clone(),
                    };
                }
                self.proton.auth_feedback = None;
                self.proton.key_unlock_required = false;
                self.dismiss_modal(ActiveModalKind::Sync, cx);
                self.ready_tab = ReadyTab::Tokens;
                self.reload_current_items(sync_summary_message(&summary, &self.i18n));
                true
            }
            Err(error) => {
                let message = error.to_string();
                tracing::warn!(error = %message, "Proton Authenticator sync failed");
                if error.requires_reauthentication() {
                    if let Some(session) = self.proton.session() {
                        self.proton
                            .username
                            .update(cx, |input, cx| input.set_text(&session.username, cx));
                    }

                    let feedback = self.i18n.text("notification-proton-session-restore-failed");
                    let feedback = match self.proton.session_service.forget_expired_session() {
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

                    self.proton.clear_session();
                    self.proton.key_unlock_required = false;
                    self.proton.sync_queued = false;
                    self.proton.auth_status = ProtonAuthStatus::Error {
                        message: feedback.clone(),
                    };
                    self.proton.auth_feedback = None;
                    self.activate_modal(ActiveModal::Sync, cx);
                    self.ready_tab = ReadyTab::Settings;
                    self.proton
                        .password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.proton
                        .second_factor_code
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.proton
                        .key_password
                        .update(cx, |input, cx| input.set_text("", cx));
                    self.refresh_codes(Some(feedback));
                } else if error.requires_proton_key_unlock() {
                    self.proton.key_unlock_required = true;
                    self.activate_modal(ActiveModal::Sync, cx);
                    self.ready_tab = ReadyTab::Settings;
                    self.proton
                        .key_password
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

        if self.proton.sync_queued {
            self.proton.sync_queued = false;
            if run_queued_sync {
                self.request_automatic_proton_sync(None, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn unlock_proton_keys(
        &mut self,
        _event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_proton_key_unlock(window, cx);
    }

    pub(super) fn submit_proton_key_unlock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reject_if_storage_task_in_progress(cx) {
            return;
        }
        let Some(mut session) = self.proton.session().cloned() else {
            self.state.notification = Some(
                self.i18n
                    .text("notification-sign-in-proton-before-unlocking-keys"),
            );
            cx.notify();
            return;
        };
        let password = self.proton.key_password.read(cx).text();
        if password.is_empty() {
            self.state.notification = Some(
                self.i18n
                    .text("notification-enter-proton-password-unlock-keys"),
            );
            self.autofocused_password_prompt = None;
            cx.notify();
            return;
        }

        self.proton.auth_status = ProtonAuthStatus::Busy {
            message: self.i18n.text("notification-unlocking-proton-keys"),
        };
        self.proton.auth_feedback = None;
        self.state.notification = Some(self.i18n.text("notification-unlocking-proton-keys"));
        self.proton
            .key_password
            .update(cx, |input, cx| input.set_text("", cx));

        let service = self.proton.session_service.clone();
        let task = self.runtime.spawn(async move {
            service
                .unlock_account_keys(&mut session, &password)
                .await
                .map(|_| session)
                .map_err(ProtonSessionTaskError::Session)
        });
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let result = match task.await {
                    Ok(result) => result,
                    Err(err) => Err(ProtonSessionTaskError::Task(format!(
                        "Proton key-unlock task failed: {err}"
                    ))),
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
        result: Result<ProtonAPISession, ProtonSessionTaskError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(session) => {
                let username = session.username.clone();
                self.proton.set_session(session);
                self.proton.key_unlock_required = false;
                self.proton.auth_status = ProtonAuthStatus::Authenticated { username };
                self.proton.auth_feedback = None;
                self.state.notification = Some(self.i18n.text("notification-proton-keys-unlocked"));
                self.start_proton_sync(cx);
            }
            Err(error) => {
                let kind = error.proton_key_failure_kind();
                let message = error.to_string();
                tracing::warn!("Proton key unlock failed: {message}");
                let username = self
                    .proton
                    .session()
                    .map(|session| session.username.clone())
                    .unwrap_or_else(|| self.i18n.text("proton-account-fallback"));
                self.proton.key_unlock_required = true;
                self.proton.auth_status = ProtonAuthStatus::Authenticated { username };
                let feedback = proton_key_unlock_failure_notification(kind, &message, &self.i18n);
                self.proton.auth_feedback = Some(feedback.clone());
                self.state.notification = Some(feedback);
                self.autofocused_password_prompt = None;
            }
        }
        cx.notify();
    }

    fn finish_proton_sign_out(
        &mut self,
        result: Result<ProtonSyncDisableReport, ProtonSyncDisableTaskError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(report) => {
                self.proton.clear_session();
                self.proton.key_unlock_required = false;
                self.proton.auth_status = ProtonAuthStatus::SignedOut;
                self.proton.auth_feedback = None;
                self.dismiss_modal(ActiveModalKind::Sync, cx);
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
            Err(error) => {
                let message = error.to_string();
                self.proton.auth_status = ProtonAuthStatus::Error {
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
}
