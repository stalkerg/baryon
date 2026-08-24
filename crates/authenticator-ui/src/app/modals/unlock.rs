// SPDX-License-Identifier: GPL-3.0-only

use super::*;

pub(crate) fn lock_modal(
    theme: Theme,
    password: Entity<TextInput>,
    confirmation: Entity<TextInput>,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    modal_overlay(
        "lock-modal-overlay",
        theme,
        modal_panel(
            "lock-modal-panel",
            theme,
            px(520.0),
            i18n.text("modal-app-lock-title"),
            app_lock_panel(theme, password, confirmation, i18n, cx).into_any_element(),
            cx.listener(RootView::close_lock_modal),
        ),
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn unlock_panel(
    theme: Theme,
    password: Entity<TextInput>,
    password_visible: bool,
    failed_attempts: u8,
    max_attempts: u8,
    biometric_unlock_enabled: bool,
    biometric_unlock_busy: bool,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let unlock_error_message = (failed_attempts > 0).then(|| {
        let remaining_attempts = max_attempts.saturating_sub(failed_attempts);
        let attempt_word = if remaining_attempts == 1 {
            i18n.text("unlock-attempt-one")
        } else {
            i18n.text("unlock-attempt-other")
        };
        i18n.text_with_two_str(
            "unlock-wrong-password",
            "remaining",
            &remaining_attempts.to_string(),
            "attempts",
            &attempt_word,
        )
    });
    let biometric_button = biometric_unlock_enabled.then(|| {
        if biometric_unlock_busy {
            disabled_button(theme, i18n.text("biometric-waiting")).into_any_element()
        } else {
            secondary_button_with_id(
                "unlock-with-biometric",
                i18n.text("biometric-use-fingerprint"),
                cx.listener(RootView::unlock_with_biometric),
            )
            .into_any_element()
        }
    });

    div()
        .w(px(500.0))
        .rounded_md()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.accent)
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap_3()
        .child(div().text_xl().child(i18n.text("unlock-title")))
        .child(
            div()
                .text_color(theme.muted_text)
                .child(i18n.text("unlock-message")),
        )
        .child(labeled_input_with_action(
            theme,
            i18n.text("password-placeholder"),
            password,
            password_visibility_button(
                theme,
                "unlock-password-visibility",
                password_visible,
                cx.listener(RootView::toggle_unlock_password_visibility),
            )
            .into_any_element(),
        ))
        .children(unlock_error_message.map(|message| {
            div()
                .max_w(px(464.0))
                .text_size(px(13.0))
                .line_height(px(18.0))
                .whitespace_normal()
                .text_color(theme.danger)
                .child(message)
        }))
        .child(
            div()
                .flex()
                .gap_2()
                .child(primary_button_with_id(
                    "unlock-storage",
                    i18n.text("action-unlock"),
                    cx.listener(RootView::unlock_with_password),
                ))
                .children(biometric_button)
                .child(danger_button_with_id(
                    "unlock-reset-local-data",
                    i18n.text("settings-reset-local-data"),
                    cx.listener(RootView::request_local_reset),
                )),
        )
}

fn app_lock_panel(
    theme: Theme,
    password: Entity<TextInput>,
    confirmation: Entity<TextInput>,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    div()
        .p(px(14.0))
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_color(theme.muted_text)
                .child(i18n.text("app-lock-help")),
        )
        .child(labeled_input(
            "lock-password",
            theme,
            i18n.text("new-password-placeholder"),
            password,
        ))
        .child(labeled_input(
            "lock-password-confirmation",
            theme,
            i18n.text("confirm-password-label"),
            confirmation,
        ))
        .child(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(secondary_button(
                    i18n.text("action-cancel"),
                    cx.listener(RootView::close_lock_modal),
                ))
                .child(primary_button(
                    i18n.text("app-lock-set-password"),
                    cx.listener(RootView::enable_password_lock),
                )),
        )
}
