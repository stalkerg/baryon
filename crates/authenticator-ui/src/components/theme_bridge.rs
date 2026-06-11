// SPDX-License-Identifier: GPL-3.0-only

use crate::theme::{Theme, ThemeMode};
use gpui::{App, Hsla, WindowAppearance, rgb};
use gpui_component::theme::{Theme as ComponentTheme, ThemeMode as ComponentThemeMode};

fn component_theme_mode(
    theme_mode: ThemeMode,
    system_appearance: WindowAppearance,
) -> ComponentThemeMode {
    match theme_mode {
        ThemeMode::Automatic => system_appearance.into(),
        ThemeMode::Dark => ComponentThemeMode::Dark,
        ThemeMode::Light => ComponentThemeMode::Light,
    }
}

fn hover_tint(color: Hsla, theme: Theme) -> Hsla {
    let overlay = if theme_is_light(theme) {
        Hsla::black().opacity(0.07)
    } else {
        Hsla::white().opacity(0.10)
    };
    color.blend(overlay)
}

fn active_tint(color: Hsla, theme: Theme) -> Hsla {
    let overlay = if theme_is_light(theme) {
        Hsla::black().opacity(0.13)
    } else {
        Hsla::white().opacity(0.16)
    };
    color.blend(overlay)
}

pub(crate) fn theme_is_light(theme: Theme) -> bool {
    let background = theme.background.to_rgb();
    let luminance = 0.299 * background.r + 0.587 * background.g + 0.114 * background.b;
    luminance > 0.5
}

pub(crate) fn apply_component_theme(
    theme: Theme,
    theme_mode: ThemeMode,
    system_appearance: WindowAppearance,
    cx: &mut App,
) {
    ComponentTheme::change(
        component_theme_mode(theme_mode, system_appearance),
        None,
        cx,
    );
    let component_theme = ComponentTheme::global_mut(cx);

    component_theme.colors.background = theme.background;
    component_theme.colors.foreground = theme.text;
    component_theme.colors.border = theme.border;
    component_theme.colors.input = theme.border;
    component_theme.colors.ring = theme.accent;
    component_theme.colors.caret = theme.accent;
    component_theme.colors.selection = theme.accent.opacity(0.18);

    component_theme.colors.primary = theme.accent;
    component_theme.colors.primary_hover = hover_tint(theme.accent, theme);
    component_theme.colors.primary_active = active_tint(theme.accent, theme);
    component_theme.colors.primary_foreground = rgb(0xffffff).into();

    component_theme.colors.secondary = theme.panel_hover;
    component_theme.colors.secondary_hover = hover_tint(theme.panel_hover, theme);
    component_theme.colors.secondary_active = active_tint(theme.panel_hover, theme);
    component_theme.colors.secondary_foreground = theme.text;

    component_theme.colors.danger = theme.danger;
    component_theme.colors.danger_hover = hover_tint(theme.danger, theme);
    component_theme.colors.danger_active = active_tint(theme.danger, theme);
    component_theme.colors.danger_foreground = rgb(0xffffff).into();

    component_theme.colors.muted = theme.panel_hover;
    component_theme.colors.muted_foreground = theme.muted_text;
    component_theme.colors.popover = theme.panel;
    component_theme.colors.popover_foreground = theme.text;
    component_theme.colors.accent = theme.panel_hover;
    component_theme.colors.accent_foreground = theme.text;
    component_theme.colors.link = theme.accent;
    component_theme.colors.link_hover = hover_tint(theme.accent, theme);
    component_theme.colors.link_active = active_tint(theme.accent, theme);

    component_theme.colors.tab = theme.panel;
    component_theme.colors.tab_active = theme.panel_hover;
    component_theme.colors.tab_foreground = theme.muted_text;
    component_theme.colors.tab_active_foreground = theme.text;
    component_theme.colors.tab_bar = theme.panel;
    component_theme.colors.tab_bar_segmented = theme.background;

    component_theme.colors.switch = theme.panel_hover;
    component_theme.colors.switch_thumb = theme.text;
}
