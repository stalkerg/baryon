// SPDX-License-Identifier: GPL-3.0-only

use super::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn import_modal(
    theme: Theme,
    import_source: ImportSource,
    step: ImportModalStep,
    import_feedback: Option<&str>,
    import_password: Entity<TextInput>,
    import_password_visible: bool,
    import_camera_scanning: bool,
    import_camera_preview: Option<Arc<Image>>,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let (title, width, body) = import_modal_body(
        theme,
        import_source,
        step,
        import_feedback,
        import_password,
        import_password_visible,
        import_camera_scanning,
        import_camera_preview,
        i18n,
        cx,
    );
    modal_overlay(
        "import-modal-overlay",
        theme,
        modal_panel(
            "import-modal-panel",
            theme,
            width,
            title,
            body,
            cx.listener(RootView::close_import_modal),
        ),
    )
}

#[allow(clippy::too_many_arguments)]
fn import_modal_body(
    theme: Theme,
    import_source: ImportSource,
    step: ImportModalStep,
    import_feedback: Option<&str>,
    import_password: Entity<TextInput>,
    import_password_visible: bool,
    import_camera_scanning: bool,
    import_camera_preview: Option<Arc<Image>>,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> (SharedString, gpui::Pixels, AnyElement) {
    match step {
        ImportModalStep::SourcePicker => (
            SharedString::from(i18n.text("import-codes-title")),
            px(360.0),
            import_source_picker(theme, i18n, cx).into_any_element(),
        ),
        ImportModalStep::Instructions => {
            let title = if import_source_supported(import_source) {
                i18n.text_with_str(
                    "import-codes-from",
                    "source",
                    import_source_label(import_source),
                )
            } else {
                i18n.text("import-no-export-title")
            };
            (
                SharedString::from(title),
                px(440.0),
                import_instructions_panel(
                    theme,
                    import_source,
                    import_feedback,
                    import_camera_scanning,
                    import_camera_preview,
                    i18n,
                    cx,
                )
                .into_any_element(),
            )
        }
        ImportModalStep::Password => (
            SharedString::from(i18n.text("import-protected-file-title")),
            px(420.0),
            import_password_panel(
                theme,
                import_source,
                import_feedback,
                import_password,
                import_password_visible,
                i18n,
                cx,
            )
            .into_any_element(),
        ),
    }
}

fn import_feedback_panel(theme: Theme, feedback: &str) -> impl IntoElement {
    div()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .p(px(10.0))
        .text_size(px(13.0))
        .text_color(theme.muted_text)
        .child(feedback.to_string())
}

fn import_source_picker(theme: Theme, i18n: &I18n, cx: &mut Context<RootView>) -> impl IntoElement {
    let mut list = div().p(px(8.0)).flex().flex_col();
    for source in IMPORT_SOURCE_ORDER {
        list = list.child(import_source_row(theme, source, i18n, cx));
    }
    list
}

fn import_source_row(
    theme: Theme,
    source: ImportSource,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let supported = import_source_supported(source);
    div()
        .id(SharedString::from(format!(
            "import-source-{}",
            import_source_label(source)
        )))
        .px_3()
        .py_2()
        .rounded_md()
        .cursor_pointer()
        .hover(move |style| style.bg(theme.panel_hover))
        .active(|style| style.opacity(0.85))
        .flex()
        .justify_between()
        .items_center()
        .gap_3()
        .child(import_source_label(source))
        .children((!supported).then(|| {
            div()
                .text_size(px(12.0))
                .text_color(theme.muted_text)
                .child(i18n.text("import-unsupported"))
        }))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.select_import_source(source, cx);
        }))
}

fn import_instructions_panel(
    theme: Theme,
    source: ImportSource,
    import_feedback: Option<&str>,
    import_camera_scanning: bool,
    import_camera_preview: Option<Arc<Image>>,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> AnyElement {
    let available = import_source_supported(source);
    let google = source == ImportSource::Google;
    if google {
        return google_import_panel(
            theme,
            import_feedback,
            import_camera_scanning,
            import_camera_preview,
            i18n,
            cx,
        )
        .into_any_element();
    }

    div()
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(
                    import_source_instruction_texts(source, i18n)
                        .into_iter()
                        .map(|line| {
                            div()
                                .text_color(theme.muted_text)
                                .whitespace_normal()
                                .child(line)
                        }),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(theme.muted_text)
                        .child(import_source_file_hint_text(source, i18n)),
                ),
        )
        .children(import_feedback.map(|feedback| import_feedback_panel(theme, feedback)))
        .child(
            div()
                .mt_2()
                .flex()
                .flex_col()
                .gap_3()
                .children(available.then(|| {
                    primary_button(
                        i18n.text("action-import"),
                        cx.listener(RootView::choose_import_file),
                    )
                }))
                .child(secondary_button_with_id(
                    "import-instructions-close",
                    i18n.text("action-close"),
                    cx.listener(RootView::close_import_modal),
                )),
        )
        .into_any_element()
}

fn google_import_panel(
    theme: Theme,
    import_feedback: Option<&str>,
    import_camera_scanning: bool,
    import_camera_preview: Option<Arc<Image>>,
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
                .text_size(px(13.0))
                .text_color(theme.muted_text)
                .whitespace_normal()
                .child(i18n.text("import-google-help")),
        )
        .children(
            import_camera_scanning
                .then(|| camera_preview_panel(theme, import_camera_preview, i18n)),
        )
        .children(import_feedback.map(|feedback| {
            div()
                .text_size(px(12.0))
                .text_color(theme.muted_text)
                .whitespace_normal()
                .child(feedback.to_string())
        }))
        .child(
            div()
                .mt_2()
                .flex()
                .flex_col()
                .gap_2()
                .child(if import_camera_scanning {
                    disabled_button(theme, i18n.text("import-scanning-camera")).into_any_element()
                } else {
                    primary_button(
                        i18n.text("import-scan-qr-camera"),
                        cx.listener(RootView::choose_import_camera),
                    )
                    .into_any_element()
                })
                .children(import_camera_scanning.then(|| {
                    secondary_button(
                        i18n.text("import-cancel-scan"),
                        cx.listener(RootView::cancel_import_camera_scan_from_ui),
                    )
                }))
                .child(secondary_button(
                    i18n.text("import-qr-image"),
                    cx.listener(RootView::choose_import_file),
                ))
                .child(secondary_button_with_id(
                    "google-import-close",
                    i18n.text("action-close"),
                    cx.listener(RootView::close_import_modal),
                )),
        )
}

fn import_password_panel(
    theme: Theme,
    source: ImportSource,
    import_feedback: Option<&str>,
    import_password: Entity<TextInput>,
    import_password_visible: bool,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    div()
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .text_color(theme.muted_text)
                .whitespace_normal()
                .child(i18n.text_with_str(
                    "import-password-message",
                    "source",
                    import_source_label(source),
                )),
        )
        .child(labeled_input_with_action(
            theme,
            i18n.text("password-placeholder"),
            import_password,
            password_visibility_button(
                theme,
                "import-password-visibility",
                import_password_visible,
                cx.listener(RootView::toggle_import_password_visibility),
            )
            .into_any_element(),
        ))
        .children(import_feedback.map(|feedback| import_feedback_panel(theme, feedback)))
        .child(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(secondary_button_with_id(
                    "import-password-close",
                    i18n.text("action-close"),
                    cx.listener(RootView::close_import_modal),
                ))
                .child(primary_button(
                    i18n.text("action-import"),
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.submit_import_password(cx);
                    }),
                )),
        )
}
