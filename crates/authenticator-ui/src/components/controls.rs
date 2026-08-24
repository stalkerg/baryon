// SPDX-License-Identifier: GPL-3.0-only

use crate::theme::Theme;
use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, SharedString, Styled as _,
    Window, div, px,
};
use gpui_component::{
    Disableable as _, Selectable as _,
    button::{Button as ComponentButton, ButtonVariants as _},
    switch::Switch,
};
use lucide_icons::Icon as LucideIcon;

pub(crate) fn sidebar_button(
    _theme: Theme,
    label: String,
    id_label: &'static str,
    icon: LucideIcon,
    selected: bool,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    ComponentButton::new(SharedString::from(format!("sidebar-{id_label}")))
        .ghost()
        .selected(selected)
        .w(px(40.0))
        .h(px(40.0))
        .p(px(0.0))
        .rounded(px(6.0))
        .child(lucide_icon(icon, 18.0))
        .tooltip(label)
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            listener(event, window, cx);
        })
}

pub(crate) fn choice_button(
    theme: Theme,
    label: &'static str,
    selected: bool,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    choice_button_with_id(theme, label, label, selected, listener)
}

pub(crate) fn choice_button_with_id(
    _theme: Theme,
    id: impl Into<String>,
    label: impl Into<SharedString>,
    selected: bool,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    ComponentButton::new(SharedString::from(format!("choice-{}", id.into())))
        .outline()
        .selected(selected)
        .compact()
        .rounded(px(6.0))
        .label(label)
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            listener(event, window, cx);
        })
}

pub(crate) fn ghost_button(
    _theme: Theme,
    label: impl Into<SharedString>,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label = label.into();

    ComponentButton::new(SharedString::from(format!("ghost-{}", label.as_ref())))
        .ghost()
        .compact()
        .rounded(px(6.0))
        .label(label)
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            listener(event, window, cx);
        })
}

pub(crate) fn settings_switch(
    id: &'static str,
    checked: bool,
    loading: bool,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    Switch::new(id)
        .checked(checked)
        .disabled(loading)
        .on_click(move |_, window, cx| {
            listener(&gpui::ClickEvent::default(), window, cx);
        })
}

pub(crate) fn primary_button(
    label: impl Into<SharedString>,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    base_button(label.into(), ButtonKind::Primary, listener)
}

pub(crate) fn primary_button_with_id(
    id: &'static str,
    label: impl Into<SharedString>,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    base_button_with_id(id, label, ButtonKind::Primary, listener)
}

pub(crate) fn disabled_button(_theme: Theme, label: impl Into<SharedString>) -> impl IntoElement {
    let label = label.into();

    ComponentButton::new(SharedString::from(format!("disabled-{}", label.as_ref())))
        .compact()
        .rounded(px(6.0))
        .label(label)
        .disabled(true)
}

pub(crate) fn secondary_button(
    label: impl Into<SharedString>,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    base_button(label.into(), ButtonKind::Secondary, listener)
}

pub(crate) fn secondary_button_with_id(
    id: &'static str,
    label: impl Into<SharedString>,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    base_button_with_id(id, label, ButtonKind::Secondary, listener)
}

pub(crate) fn danger_button(
    label: impl Into<SharedString>,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    base_button(label.into(), ButtonKind::Danger, listener)
}

pub(crate) fn danger_button_with_id(
    id: &'static str,
    label: impl Into<SharedString>,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    base_button_with_id(id, label, ButtonKind::Danger, listener)
}

pub(crate) fn icon_button(
    _theme: Theme,
    icon: LucideIcon,
    id: impl Into<SharedString>,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    ComponentButton::new(id.into())
        .ghost()
        .w(px(34.0))
        .h(px(34.0))
        .p(px(0.0))
        .rounded(px(6.0))
        .child(lucide_icon(icon, 16.0))
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            listener(event, window, cx);
        })
}

pub(crate) fn lucide_icon(icon: LucideIcon, size: f32) -> impl IntoElement {
    div()
        .font_family("lucide")
        .text_size(px(size))
        .line_height(px(size))
        .child(char::from(icon).to_string())
}

pub(crate) fn password_visibility_button(
    _theme: Theme,
    id: &'static str,
    visible: bool,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    ComponentButton::new(id)
        .ghost()
        .selected(visible)
        .w(px(28.0))
        .h(px(24.0))
        .p(px(0.0))
        .rounded(px(6.0))
        .child(lucide_icon(
            if visible {
                LucideIcon::EyeOff
            } else {
                LucideIcon::Eye
            },
            16.0,
        ))
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            listener(event, window, cx);
        })
}

#[derive(Clone, Copy)]
enum ButtonKind {
    Primary,
    Secondary,
    Danger,
}

fn base_button(
    label: SharedString,
    kind: ButtonKind,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let id = label.clone();
    base_button_with_id(id, label, kind, listener)
}

fn base_button_with_id(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let id = id.into();
    let debug_selector = format!("button-{id}");
    let button = ComponentButton::new(id)
        .debug_selector(move || debug_selector)
        .compact()
        .rounded(px(6.0))
        .label(label);

    let button = match kind {
        ButtonKind::Primary => button.primary(),
        ButtonKind::Secondary => button,
        ButtonKind::Danger => button.danger(),
    };

    button.on_click(move |event, window, cx| {
        cx.stop_propagation();
        listener(event, window, cx);
    })
}
