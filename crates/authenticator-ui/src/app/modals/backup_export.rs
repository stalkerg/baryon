// SPDX-License-Identifier: GPL-3.0-only

use super::*;

pub(crate) fn backup_modal(
    theme: Theme,
    backup_password: Entity<TextInput>,
    backup_password_confirmation: Entity<TextInput>,
    backup_directory: Option<PathBuf>,
    backup_in_progress: bool,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    modal_overlay(
        "backup-modal-overlay",
        theme,
        modal_panel(
            "backup-modal-panel",
            theme,
            px(520.0),
            i18n.text("modal-backups-title"),
            backup_panel(
                theme,
                backup_password,
                backup_password_confirmation,
                backup_directory,
                backup_in_progress,
                i18n,
                cx,
            )
            .into_any_element(),
            cx.listener(RootView::close_backup_modal),
        ),
    )
}

pub(crate) fn export_modal(
    theme: Theme,
    export_password: Entity<TextInput>,
    export_password_confirmation: Entity<TextInput>,
    export_passwords_visible: bool,
    export_in_progress: bool,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    modal_overlay(
        "export-modal-overlay",
        theme,
        modal_panel(
            "export-modal-panel",
            theme,
            px(460.0),
            i18n.text("modal-export-title"),
            export_panel(
                theme,
                export_password,
                export_password_confirmation,
                export_passwords_visible,
                export_in_progress,
                i18n,
                cx,
            )
            .into_any_element(),
            cx.listener(RootView::close_export_modal),
        ),
    )
}

fn export_panel(
    theme: Theme,
    export_password: Entity<TextInput>,
    export_password_confirmation: Entity<TextInput>,
    export_passwords_visible: bool,
    export_in_progress: bool,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    div()
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap_3()
        .min_w_0()
        .child(
            div()
                .text_size(px(13.0))
                .text_color(theme.muted_text)
                .whitespace_normal()
                .child(i18n.text("export-password-help")),
        )
        .child(labeled_input_with_action(
            theme,
            i18n.text("export-password-label"),
            export_password,
            password_visibility_button(
                theme,
                "export-password-visibility",
                export_passwords_visible,
                cx.listener(RootView::toggle_export_password_visibility),
            )
            .into_any_element(),
        ))
        .child(labeled_input(
            "export-password-confirmation",
            theme,
            i18n.text("confirm-password-label"),
            export_password_confirmation,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(if export_in_progress {
                    disabled_button(theme, i18n.text("export-use-password")).into_any_element()
                } else {
                    primary_button(
                        i18n.text("export-use-password"),
                        cx.listener(RootView::choose_export_path),
                    )
                    .into_any_element()
                })
                .child(if export_in_progress {
                    disabled_button(theme, i18n.text("export-without-password")).into_any_element()
                } else {
                    danger_button(
                        i18n.text("export-without-password"),
                        cx.listener(RootView::choose_export_without_password),
                    )
                    .into_any_element()
                }),
        )
}

fn backup_panel(
    theme: Theme,
    backup_password: Entity<TextInput>,
    backup_password_confirmation: Entity<TextInput>,
    backup_directory: Option<PathBuf>,
    backup_in_progress: bool,
    i18n: &I18n,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let directory_label = backup_directory
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| i18n.text("backup-folder-empty"));
    let primary_label = if backup_directory.is_some() {
        i18n.text("backup-update")
    } else {
        i18n.text("backup-enable")
    };

    div()
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap_3()
        .child(settings_row(
            theme,
            i18n.text("backup-folder-label"),
            directory_label,
            if backup_in_progress {
                disabled_button(theme, i18n.text("backup-choose-folder")).into_any_element()
            } else {
                secondary_button(
                    i18n.text("backup-choose-folder"),
                    cx.listener(RootView::choose_backup_directory),
                )
                .into_any_element()
            },
        ))
        .child(labeled_input(
            "backup-password",
            theme,
            i18n.text("backup-password-label"),
            backup_password,
        ))
        .child(labeled_input(
            "backup-password-confirmation",
            theme,
            i18n.text("backup-confirm-password-label"),
            backup_password_confirmation,
        ))
        .child(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .children(backup_directory.is_some().then(|| {
                    if backup_in_progress {
                        disabled_button(theme, i18n.text("backup-run-now")).into_any_element()
                    } else {
                        secondary_button(
                            i18n.text("backup-run-now"),
                            cx.listener(RootView::run_backup_now),
                        )
                        .into_any_element()
                    }
                }))
                .children(backup_directory.is_some().then(|| {
                    if backup_in_progress {
                        disabled_button(theme, i18n.text("backup-disable")).into_any_element()
                    } else {
                        danger_button(
                            i18n.text("backup-disable"),
                            cx.listener(RootView::disable_automatic_backup),
                        )
                        .into_any_element()
                    }
                }))
                .child(if backup_in_progress {
                    disabled_button(theme, primary_label).into_any_element()
                } else {
                    primary_button(
                        primary_label,
                        cx.listener(RootView::configure_automatic_backup),
                    )
                    .into_any_element()
                }),
        )
}
