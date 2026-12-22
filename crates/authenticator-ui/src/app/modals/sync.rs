// SPDX-License-Identifier: GPL-3.0-only

use super::*;

pub(crate) fn sync_auth_modal(
    theme: Theme,
    props: ProtonSyncPanelProps<'_>,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    modal_overlay(
        "sync-modal-overlay",
        theme,
        modal_panel(
            "sync-modal-panel",
            theme,
            px(600.0),
            if props.key_unlock_required {
                i18n.text("sync-modal-unlock-title")
            } else {
                i18n.text("sync-modal-title")
            },
            proton_sync_panel(theme, props, i18n, cx).into_any_element(),
            cx.listener(RootView::close_sync_modal),
        ),
    )
}

fn device_sync_intro(theme: Theme, i18n: &I18n) -> impl IntoElement {
    div()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .p(px(12.0))
        .flex()
        .flex_col()
        .gap_1()
        .child(i18n.text("sync-device-title"))
        .child(
            div()
                .text_size(px(13.0))
                .text_color(theme.muted_text)
                .child(i18n.text("sync-intro-detail-1")),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(theme.muted_text)
                .child(i18n.text("sync-intro-detail-2")),
        )
}

fn proton_sync_panel(
    theme: Theme,
    props: ProtonSyncPanelProps<'_>,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let show_intro = proton_sync_intro_visible(props.status, props.key_unlock_required);
    let body = match props.status {
        ProtonAuthStatus::SignedOut => proton_sign_in_controls(
            theme,
            props.username.clone(),
            props.password.clone(),
            i18n.text("sync-sign-in-help"),
            None,
            i18n,
            cx,
        )
        .into_any_element(),
        ProtonAuthStatus::Error { message } => proton_sign_in_controls(
            theme,
            props.username.clone(),
            props.password.clone(),
            i18n.text("sync-session-error-help"),
            Some(message.clone()),
            i18n,
            cx,
        )
        .into_any_element(),
        ProtonAuthStatus::Busy { message } => div()
            .text_color(theme.muted_text)
            .child(message.clone())
            .into_any_element(),
        ProtonAuthStatus::AwaitingSecondFactor { username: account } => div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_color(theme.muted_text).child(i18n.text_with_str(
                "sync-two-factor-required",
                "account",
                account,
            )))
            .child(labeled_input(
                "proton-second-factor",
                theme,
                i18n.text("sync-two-factor-code"),
                props.second_factor_code.clone(),
            ))
            .children(props.feedback.map(|message| {
                div()
                    .min_w_0()
                    .whitespace_normal()
                    .text_color(theme.danger)
                    .child(message.to_string())
            }))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(secondary_button(
                        i18n.text("action-cancel"),
                        cx.listener(RootView::cancel_proton_second_factor),
                    ))
                    .child(primary_button(
                        i18n.text("sync-verify-2fa"),
                        cx.listener(RootView::verify_proton_second_factor),
                    )),
            )
            .into_any_element(),
        ProtonAuthStatus::Authenticated { username: account } => {
            let signed_in_message = i18n.text_with_str("sync-signed-in", "account", account);
            if props.key_unlock_required {
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .rounded_md()
                            .bg(theme.panel)
                            .border_1()
                            .border_color(theme.accent)
                            .p(px(12.0))
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .text_color(theme.muted_text)
                                    .whitespace_normal()
                                    .child(i18n.text("sync-key-unlock-help")),
                            )
                            .child(labeled_input(
                                "proton-key-password",
                                theme,
                                i18n.text("sync-key-password"),
                                props.key_password.clone(),
                            ))
                            .children(props.sync_in_progress.then(|| {
                                div()
                                    .text_color(theme.muted_text)
                                    .child(i18n.text("sync-running"))
                            }))
                            .children(props.feedback.map(|message| {
                                div()
                                    .min_w_0()
                                    .whitespace_normal()
                                    .text_color(theme.danger)
                                    .child(message.to_string())
                            }))
                            .child(
                                div()
                                    .flex()
                                    .justify_end()
                                    .gap_2()
                                    .children((!props.sync_in_progress).then(|| {
                                        secondary_button(
                                            i18n.text("sync-disable"),
                                            cx.listener(RootView::sign_out_proton),
                                        )
                                    }))
                                    .child(primary_button(
                                        i18n.text("sync-unlock-keys"),
                                        cx.listener(RootView::unlock_proton_keys),
                                    )),
                            ),
                    )
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_color(theme.muted_text).child(signed_in_message))
                    .children(props.sync_in_progress.then(|| {
                        div()
                            .text_color(theme.muted_text)
                            .child(i18n.text("sync-running"))
                    }))
                    .children(props.feedback.map(|message| {
                        div()
                            .min_w_0()
                            .whitespace_normal()
                            .text_color(theme.danger)
                            .child(message.to_string())
                    }))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .children((!props.sync_in_progress).then(|| {
                                primary_button(
                                    i18n.text("sync-now"),
                                    cx.listener(RootView::sync_proton_now),
                                )
                            }))
                            .children((!props.sync_in_progress).then(|| {
                                secondary_button(
                                    i18n.text("sync-disable"),
                                    cx.listener(RootView::sign_out_proton),
                                )
                            })),
                    )
                    .into_any_element()
            }
        }
    };

    div()
        .px_3()
        .py_3()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(i18n.text("settings-sync-between-devices"))
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .bg(theme.panel)
                        .border_1()
                        .border_color(theme.border)
                        .text_size(px(12.0))
                        .text_color(theme.muted_text)
                        .child(proton_auth_status_badge_label(props.status, i18n)),
                ),
        )
        .children(show_intro.then(|| device_sync_intro(theme, i18n)))
        .child(body)
}

pub(crate) fn proton_sync_intro_visible(
    status: &ProtonAuthStatus,
    key_unlock_required: bool,
) -> bool {
    !matches!(status, ProtonAuthStatus::Authenticated { .. } if key_unlock_required)
}

fn proton_sign_in_controls(
    theme: Theme,
    username: Entity<TextInput>,
    password: Entity<TextInput>,
    help: String,
    error: Option<String>,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(div().text_color(theme.muted_text).child(help))
        .children(error.into_iter().map(|message| {
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_normal()
                .text_color(theme.danger)
                .child(message)
        }))
        .child(labeled_input(
            "proton-username",
            theme,
            i18n.text("username-or-email-label"),
            username,
        ))
        .child(labeled_input(
            "proton-password",
            theme,
            i18n.text("password-placeholder"),
            password,
        ))
        .child(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(secondary_button(
                    i18n.text("sync-create-account"),
                    cx.listener(RootView::open_proton_signup),
                ))
                .child(primary_button(
                    i18n.text("sync-sign-in"),
                    cx.listener(RootView::sign_in_proton),
                )),
        )
}
