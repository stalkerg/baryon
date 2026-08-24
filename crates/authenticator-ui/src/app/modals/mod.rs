// SPDX-License-Identifier: GPL-3.0-only

use super::*;

mod add_token;
mod backup_export;
mod import;
mod sync;
mod unlock;

pub(super) use add_token::add_form_modal;
pub(super) use backup_export::{backup_modal, export_modal};
pub(super) use import::import_modal;
#[cfg(test)]
pub(super) use sync::proton_sync_intro_visible;
pub(super) use sync::sync_auth_modal;
pub(super) use unlock::{lock_modal, unlock_panel};

fn modal_overlay(id: &'static str, theme: Theme, panel: AnyElement) -> impl IntoElement {
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .bg(rgba(0x09070fcc))
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .overflow_y_scroll()
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(panel)
        .text_color(theme.text)
}

fn modal_panel(
    id: &'static str,
    theme: Theme,
    width: gpui::Pixels,
    title: impl Into<SharedString>,
    body: AnyElement,
    close: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let title = title.into();
    let close_id = SharedString::from(format!("{id}-close"));
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .w_full()
        .max_w(width)
        .min_w_0()
        .rounded_md()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.border)
        .flex()
        .flex_col()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .border_b_1()
                .border_color(theme.border)
                .px_4()
                .py_3()
                .gap_3()
                .child(div().flex_1().min_w_0().text_xl().truncate().child(title))
                .child(icon_button(theme, LucideIcon::X, close_id, close)),
        )
        .child(div().min_w_0().child(body))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn modal_panel_with_footer(
    id: &'static str,
    theme: Theme,
    width: gpui::Pixels,
    title: impl Into<SharedString>,
    body: AnyElement,
    footer: AnyElement,
    scroll_handle: &ScrollHandle,
    close: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let title = title.into();
    let close_id = SharedString::from(format!("{id}-close"));
    let body_id = SharedString::from(format!("{id}-body"));
    let body_debug_selector = body_id.to_string();
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .w_full()
        .h_full()
        .max_w(width)
        .max_h(px(DEFAULT_WINDOW_HEIGHT - 48.0))
        .min_w_0()
        .min_h_0()
        .rounded_md()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.border)
        .flex()
        .flex_col()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .border_b_1()
                .border_color(theme.border)
                .px_4()
                .py_2()
                .gap_3()
                .flex_none()
                .child(div().flex_1().min_w_0().text_xl().truncate().child(title))
                .child(icon_button(theme, LucideIcon::X, close_id, close)),
        )
        .child(
            div()
                .relative()
                .min_w_0()
                .min_h_0()
                .flex_1()
                .overflow_hidden()
                .child(
                    div()
                        .id(body_id)
                        .debug_selector(move || body_debug_selector)
                        .size_full()
                        .flex()
                        .flex_col()
                        .overflow_y_scroll()
                        .scrollbar_width(px(8.0))
                        .track_scroll(scroll_handle)
                        .child(div().flex_none().h_auto().min_h_full().child(body)),
                )
                .child(settings_scrollbar(theme, scroll_handle).into_any_element()),
        )
        .child(footer)
        .into_any_element()
}

fn labeled_input(
    id: &'static str,
    theme: Theme,
    label: impl Into<SharedString>,
    input: Entity<TextInput>,
) -> impl IntoElement {
    let label = label.into();
    let field_id = SharedString::from(format!("{id}-field"));
    let debug_selector = field_id.to_string();

    div()
        .id(field_id)
        .debug_selector(move || debug_selector)
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_color(theme.muted_text).child(label))
        .child(input)
}

fn labeled_input_with_action(
    theme: Theme,
    label: impl Into<SharedString>,
    input: Entity<TextInput>,
    action: AnyElement,
) -> impl IntoElement {
    let label = label.into();

    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(div().text_color(theme.muted_text).child(label))
                .child(action),
        )
        .child(input)
}

fn labeled_input_with_inline_action(
    theme: Theme,
    label: impl Into<SharedString>,
    input: Entity<TextInput>,
    action: AnyElement,
) -> impl IntoElement {
    let label = label.into();

    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_color(theme.muted_text).child(label))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().flex_1().min_w_0().child(input))
                .child(action),
        )
}

fn camera_preview_panel(
    theme: Theme,
    preview: Option<Arc<Image>>,
    i18n: &I18n,
) -> impl IntoElement {
    let content = preview
        .map(|image| {
            img(image)
                .size_full()
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        })
        .unwrap_or_else(|| {
            div()
                .text_size(px(13.0))
                .text_color(theme.muted_text)
                .child(i18n.text("import-camera-waiting"))
                .into_any_element()
        });

    div()
        .id("camera-preview")
        .h(px(150.0))
        .w_full()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .child(content)
}
