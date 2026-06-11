// SPDX-License-Identifier: GPL-3.0-only

use crate::i18n::{I18n, LANGUAGE_CHOICES, LanguagePreference};
use crate::preferences::DigitStyle;
use crate::theme::ThemeMode;
use gpui::{Entity, IntoElement, SharedString, Styled as _, px};
use gpui_component::{
    IndexPath as ComponentIndexPath,
    select::{Select, SelectItem, SelectState},
};

pub(crate) fn theme_mode_label(mode: ThemeMode, i18n: &I18n) -> String {
    match mode {
        ThemeMode::Automatic => i18n.text("settings-theme-automatic"),
        ThemeMode::Dark => i18n.text("settings-theme-dark"),
        ThemeMode::Light => i18n.text("settings-theme-light"),
    }
}

pub(crate) fn digit_style_label(style: DigitStyle, i18n: &I18n) -> String {
    match style {
        DigitStyle::Plain => i18n.text("settings-digit-style-plain"),
        DigitStyle::Boxed => i18n.text("settings-digit-style-boxed"),
    }
}

pub(crate) fn language_preference_label(language: LanguagePreference, i18n: &I18n) -> String {
    match language {
        LanguagePreference::System => i18n.text("language-system"),
        other => language_label(other, i18n),
    }
}

pub(crate) fn language_label(language: LanguagePreference, i18n: &I18n) -> String {
    match language {
        LanguagePreference::System => i18n.text("language-system"),
        LanguagePreference::English => "English".to_string(),
        LanguagePreference::Russian => "Русский".to_string(),
        LanguagePreference::Japanese => "日本語".to_string(),
        LanguagePreference::ChineseSimplified => "简体中文".to_string(),
        LanguagePreference::ChineseTraditional => "繁體中文".to_string(),
        LanguagePreference::Spanish => "Español".to_string(),
        LanguagePreference::German => "Deutsch".to_string(),
    }
}

#[derive(Clone)]
pub(crate) struct LanguageSelectItem {
    preference: LanguagePreference,
    label: SharedString,
}

impl SelectItem for LanguageSelectItem {
    type Value = LanguagePreference;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.preference
    }
}

pub(crate) fn language_select_items(i18n: &I18n) -> Vec<LanguageSelectItem> {
    LANGUAGE_CHOICES
        .into_iter()
        .map(|preference| LanguageSelectItem {
            preference,
            label: language_preference_label(preference, i18n).into(),
        })
        .collect()
}

pub(crate) fn language_select_index(language: LanguagePreference) -> Option<ComponentIndexPath> {
    LANGUAGE_CHOICES
        .into_iter()
        .position(|choice| choice == language)
        .map(|row| ComponentIndexPath::default().row(row))
}

const THEME_MODE_CHOICES: [ThemeMode; 3] =
    [ThemeMode::Automatic, ThemeMode::Dark, ThemeMode::Light];

#[derive(Clone)]
pub(crate) struct ThemeModeSelectItem {
    mode: ThemeMode,
    label: SharedString,
}

impl SelectItem for ThemeModeSelectItem {
    type Value = ThemeMode;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.mode
    }
}

pub(crate) fn theme_mode_select_items(i18n: &I18n) -> Vec<ThemeModeSelectItem> {
    THEME_MODE_CHOICES
        .into_iter()
        .map(|mode| ThemeModeSelectItem {
            mode,
            label: theme_mode_label(mode, i18n).into(),
        })
        .collect()
}

pub(crate) fn theme_mode_select_index(mode: ThemeMode) -> Option<ComponentIndexPath> {
    THEME_MODE_CHOICES
        .into_iter()
        .position(|choice| choice == mode)
        .map(|row| ComponentIndexPath::default().row(row))
}

const DIGIT_STYLE_CHOICES: [DigitStyle; 2] = [DigitStyle::Plain, DigitStyle::Boxed];

#[derive(Clone)]
pub(crate) struct DigitStyleSelectItem {
    style: DigitStyle,
    label: SharedString,
}

impl SelectItem for DigitStyleSelectItem {
    type Value = DigitStyle;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.style
    }
}

pub(crate) fn digit_style_select_items(i18n: &I18n) -> Vec<DigitStyleSelectItem> {
    DIGIT_STYLE_CHOICES
        .into_iter()
        .map(|style| DigitStyleSelectItem {
            style,
            label: digit_style_label(style, i18n).into(),
        })
        .collect()
}

pub(crate) fn digit_style_select_index(style: DigitStyle) -> Option<ComponentIndexPath> {
    DIGIT_STYLE_CHOICES
        .into_iter()
        .position(|choice| choice == style)
        .map(|row| ComponentIndexPath::default().row(row))
}

pub(crate) fn language_selector(
    state: Entity<SelectState<Vec<LanguageSelectItem>>>,
) -> impl IntoElement {
    Select::new(&state).w(px(260.0))
}

pub(crate) fn theme_mode_selector(
    state: Entity<SelectState<Vec<ThemeModeSelectItem>>>,
) -> impl IntoElement {
    Select::new(&state).w(px(180.0))
}

pub(crate) fn digit_style_selector(
    state: Entity<SelectState<Vec<DigitStyleSelectItem>>>,
) -> impl IntoElement {
    Select::new(&state).w(px(180.0))
}
