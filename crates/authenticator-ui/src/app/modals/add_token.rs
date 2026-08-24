// SPDX-License-Identifier: GPL-3.0-only

use super::*;

pub(crate) fn add_form_modal(
    theme: Theme,
    form: &AddForm,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    modal_overlay(
        "entry-form-modal-overlay",
        theme,
        modal_panel_with_footer(
            "entry-form-modal-panel",
            theme,
            px(560.0),
            if form.editing_id.is_some() {
                i18n.text("add-edit-title")
            } else {
                i18n.text("add-new-title")
            },
            add_form_panel(theme, form, i18n, cx).into_any_element(),
            add_form_footer(theme, form, i18n, cx).into_any_element(),
            &form.scroll_handle,
            cx.listener(RootView::cancel_add_form),
        ),
    )
}

fn add_form_panel(
    theme: Theme,
    form: &AddForm,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let content = match form.mode {
        AddFormMode::ScanQr => add_form_scan_panel(theme, form, i18n, cx).into_any_element(),
        AddFormMode::Manual | AddFormMode::ReviewQr => {
            add_form_fields(theme, form, i18n, cx).into_any_element()
        }
    };

    div()
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap_3()
        .children(
            form.editing_id
                .is_none()
                .then(|| add_form_mode_switch(theme, form, i18n, cx)),
        )
        .child(content)
        .children(
            form.error
                .iter()
                .map(|error| div().text_color(theme.danger).child(error.clone())),
        )
}

fn add_form_mode_switch(
    _theme: Theme,
    form: &AddForm,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let selected_index = if matches!(form.mode, AddFormMode::ScanQr | AddFormMode::ReviewQr) {
        1
    } else {
        0
    };

    TabBar::new("add-form-mode-tabs")
        .underline()
        .selected_index(selected_index)
        .child(
            Tab::new()
                .label(i18n.text("add-tab-enter-key"))
                .on_click(cx.listener(RootView::show_add_manual_mode)),
        )
        .child(
            Tab::new()
                .label(i18n.text("add-tab-qr-uri"))
                .on_click(cx.listener(RootView::show_add_qr_mode)),
        )
}

fn add_form_fields(
    theme: Theme,
    form: &AddForm,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let advanced_options = form.show_advanced.then(|| {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .children((form.entry_type != EntryType::Steam).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(advanced_option_row(
                        theme,
                        i18n.text("add-digits"),
                        div()
                            .flex()
                            .gap_1()
                            .children(TOTP_DIGIT_OPTIONS.into_iter().map(|digits| {
                                choice_button_with_id(
                                    theme,
                                    format!("digits-{digits}"),
                                    digit_label(digits, i18n),
                                    form.digits == digits,
                                    cx.listener(move |this, _, _, cx| {
                                        this.set_add_form_digits(digits, cx)
                                    }),
                                )
                            }))
                            .into_any_element(),
                    ))
                    .child(advanced_option_row(
                        theme,
                        i18n.text("add-time-interval"),
                        div()
                            .flex()
                            .gap_1()
                            .children(TOTP_PERIOD_OPTIONS.into_iter().map(|period| {
                                choice_button_with_id(
                                    theme,
                                    format!("period-{period}"),
                                    period_label(period, i18n),
                                    form.period == period,
                                    cx.listener(move |this, _, _, cx| {
                                        this.set_add_form_period(period, cx)
                                    }),
                                )
                            }))
                            .into_any_element(),
                    ))
                    .child(advanced_option_row(
                        theme,
                        i18n.text("add-algorithm"),
                        div()
                            .flex()
                            .gap_1()
                            .children(TOTP_ALGORITHM_OPTIONS.into_iter().map(|algorithm| {
                                choice_button(
                                    theme,
                                    algorithm_label(algorithm),
                                    form.algorithm == algorithm,
                                    cx.listener(move |this, _, _, cx| {
                                        this.set_add_form_algorithm(algorithm, cx)
                                    }),
                                )
                            }))
                            .into_any_element(),
                    ))
            }))
            .child(advanced_option_row(
                theme,
                i18n.text("add-type"),
                div()
                    .flex()
                    .gap_1()
                    .child(choice_button(
                        theme,
                        "TOTP",
                        form.entry_type == EntryType::Totp,
                        cx.listener(move |this, _, _, cx| {
                            this.set_add_form_entry_type(EntryType::Totp, cx)
                        }),
                    ))
                    .child(choice_button(
                        theme,
                        "STEAM",
                        form.entry_type == EntryType::Steam,
                        cx.listener(move |this, _, _, cx| {
                            this.set_add_form_entry_type(EntryType::Steam, cx)
                        }),
                    ))
                    .into_any_element(),
            ))
    });

    div()
        .flex()
        .flex_col()
        .gap_2()
        .children((form.mode == AddFormMode::ReviewQr).then(|| {
            div()
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .px_3()
                .py_2()
                .text_color(theme.muted_text)
                .child(i18n.text("add-review-imported"))
        }))
        .child(labeled_input(
            "add-name",
            theme,
            i18n.text("add-title-label"),
            form.name.clone(),
        ))
        .child(labeled_input(
            "add-secret",
            theme,
            i18n.text("add-secret-label"),
            form.secret.clone(),
        ))
        .child(labeled_input(
            "add-issuer",
            theme,
            i18n.text("add-issuer-label"),
            form.issuer.clone(),
        ))
        .child(labeled_input(
            "add-note",
            theme,
            i18n.text("add-note-label"),
            form.note.clone(),
        ))
        .children((!form.show_advanced).then(|| {
            div().flex().child(ghost_button(
                theme,
                i18n.text("add-advanced"),
                cx.listener(RootView::show_add_advanced_options),
            ))
        }))
        .children(advanced_options)
}

fn add_form_scan_panel(
    theme: Theme,
    form: &AddForm,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_size(px(13.0))
                .text_color(theme.muted_text)
                .whitespace_normal()
                .child(i18n.text("add-scan-help")),
        )
        .child(camera_preview_panel(theme, form.qr_preview.clone(), i18n))
        .children(form.qr_status.as_ref().map(|status| {
            div()
                .text_size(px(12.0))
                .text_color(theme.muted_text)
                .whitespace_normal()
                .child(status.clone())
        }))
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(if form.qr_scanning {
                    let label = if form.qr_cancel.is_some() {
                        i18n.text("import-scanning-camera")
                    } else {
                        i18n.text("add-reading-qr-image")
                    };
                    disabled_button(theme, label).into_any_element()
                } else {
                    primary_button(
                        i18n.text("add-start-camera"),
                        cx.listener(|this, _, window, cx| {
                            this.start_add_qr_camera_scan(window, cx)
                        }),
                    )
                    .into_any_element()
                })
                .children(form.qr_scanning.then(|| {
                    secondary_button(
                        i18n.text("import-cancel-scan"),
                        cx.listener(RootView::cancel_add_qr_scan_from_ui),
                    )
                }))
                .child(secondary_button(
                    i18n.text("add-choose-qr-image"),
                    cx.listener(RootView::choose_add_qr_image),
                )),
        )
        .child(labeled_input_with_inline_action(
            theme,
            i18n.text("add-authenticator-uri-label"),
            form.qr_uri.clone(),
            primary_button(
                i18n.text("add-use-uri"),
                cx.listener(RootView::apply_add_uri_to_form),
            )
            .into_any_element(),
        ))
}

fn add_form_footer(
    theme: Theme,
    form: &AddForm,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    div()
        .debug_selector(|| "entry-form-footer".to_string())
        .flex_none()
        .border_t_1()
        .border_color(theme.border)
        .px_4()
        .py_2()
        .flex()
        .justify_between()
        .items_center()
        .gap_2()
        .child(
            div()
                .flex()
                .gap_2()
                .children((form.mode == AddFormMode::ReviewQr).then(|| {
                    secondary_button(
                        i18n.text("add-scan-again"),
                        cx.listener(|this, _, window, cx| {
                            this.start_add_qr_camera_scan(window, cx)
                        }),
                    )
                })),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(secondary_button_with_id(
                    "add-cancel",
                    i18n.text("action-cancel"),
                    cx.listener(RootView::cancel_add_form),
                ))
                .children((form.mode != AddFormMode::ScanQr).then(|| {
                    primary_button_with_id(
                        "add-save",
                        i18n.text("add-save-code"),
                        cx.listener(RootView::submit_add_form),
                    )
                })),
        )
}

fn advanced_option_row(
    theme: Theme,
    label: impl Into<SharedString>,
    control: AnyElement,
) -> impl IntoElement {
    let label = label.into();

    div()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .px_3()
        .py_2()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(div().text_color(theme.muted_text).child(label))
        .child(control)
}
