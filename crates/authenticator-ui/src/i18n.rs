// SPDX-License-Identifier: GPL-3.0-only

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use std::borrow::Cow;
use unic_langid::LanguageIdentifier;

const EN_US: &str = include_str!("../i18n/en-US.ftl");
const RU: &str = include_str!("../i18n/ru.ftl");
const JA: &str = include_str!("../i18n/ja.ftl");
const ZH_HANS: &str = include_str!("../i18n/zh-Hans.ftl");
const ZH_HANT: &str = include_str!("../i18n/zh-Hant.ftl");
const ES: &str = include_str!("../i18n/es.ftl");
const DE: &str = include_str!("../i18n/de.ftl");

pub const LANGUAGE_CHOICES: [LanguagePreference; 8] = [
    LanguagePreference::System,
    LanguagePreference::English,
    LanguagePreference::Russian,
    LanguagePreference::Japanese,
    LanguagePreference::ChineseSimplified,
    LanguagePreference::ChineseTraditional,
    LanguagePreference::Spanish,
    LanguagePreference::German,
];

#[cfg(test)]
pub const CATALOGS: &[(LanguagePreference, &str)] = &[
    (LanguagePreference::English, EN_US),
    (LanguagePreference::Russian, RU),
    (LanguagePreference::Japanese, JA),
    (LanguagePreference::ChineseSimplified, ZH_HANS),
    (LanguagePreference::ChineseTraditional, ZH_HANT),
    (LanguagePreference::Spanish, ES),
    (LanguagePreference::German, DE),
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LanguagePreference {
    #[default]
    System,
    English,
    Russian,
    Japanese,
    ChineseSimplified,
    ChineseTraditional,
    Spanish,
    German,
}

impl LanguagePreference {
    pub fn as_setting(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::English => "en-US",
            Self::Russian => "ru",
            Self::Japanese => "ja",
            Self::ChineseSimplified => "zh-Hans",
            Self::ChineseTraditional => "zh-Hant",
            Self::Spanish => "es",
            Self::German => "de",
        }
    }

    pub fn from_setting(value: &str) -> Option<Self> {
        language_from_tag(value).or_else(|| match value.trim().to_ascii_lowercase().as_str() {
            "system" | "auto" | "automatic" => Some(Self::System),
            _ => None,
        })
    }

    pub fn resolved(self) -> Self {
        match self {
            Self::System => detect_system_language().unwrap_or(Self::English),
            other => other,
        }
    }

    fn langid(self) -> &'static str {
        match self.resolved() {
            Self::System | Self::English => "en-US",
            Self::Russian => "ru",
            Self::Japanese => "ja",
            Self::ChineseSimplified => "zh-Hans",
            Self::ChineseTraditional => "zh-Hant",
            Self::Spanish => "es",
            Self::German => "de",
        }
    }

    fn source(self) -> &'static str {
        match self.resolved() {
            Self::System | Self::English => EN_US,
            Self::Russian => RU,
            Self::Japanese => JA,
            Self::ChineseSimplified => ZH_HANS,
            Self::ChineseTraditional => ZH_HANT,
            Self::Spanish => ES,
            Self::German => DE,
        }
    }
}

pub struct I18n {
    bundle: FluentBundle<FluentResource>,
    fallback: FluentBundle<FluentResource>,
}

impl I18n {
    pub fn new(preference: LanguagePreference) -> Self {
        Self {
            bundle: build_bundle(preference),
            fallback: build_bundle(LanguagePreference::English),
        }
    }

    pub fn text(&self, id: &'static str) -> String {
        self.format(id, None)
    }

    pub fn text_with_str(&self, id: &'static str, name: &'static str, value: &str) -> String {
        let mut args = FluentArgs::new();
        args.set(name, value);
        self.format(id, Some(&args))
    }

    pub fn text_with_two_str(
        &self,
        id: &'static str,
        first_name: &'static str,
        first_value: &str,
        second_name: &'static str,
        second_value: &str,
    ) -> String {
        let mut args = FluentArgs::new();
        args.set(first_name, first_value);
        args.set(second_name, second_value);
        self.format(id, Some(&args))
    }

    pub fn text_with_three_str(
        &self,
        id: &'static str,
        first_name: &'static str,
        first_value: &str,
        second_name: &'static str,
        second_value: &str,
        third_name: &'static str,
        third_value: &str,
    ) -> String {
        let mut args = FluentArgs::new();
        args.set(first_name, first_value);
        args.set(second_name, second_value);
        args.set(third_name, third_value);
        self.format(id, Some(&args))
    }

    pub fn text_with_number(&self, id: &'static str, name: &'static str, value: i64) -> String {
        let mut args = FluentArgs::new();
        args.set(name, value);
        self.format(id, Some(&args))
    }

    fn format(&self, id: &'static str, args: Option<&FluentArgs<'_>>) -> String {
        format_from_bundle(&self.bundle, id, args)
            .or_else(|| format_from_bundle(&self.fallback, id, args))
            .unwrap_or_else(|| id.to_string())
    }
}

fn build_bundle(language: LanguagePreference) -> FluentBundle<FluentResource> {
    let langid: LanguageIdentifier = language
        .langid()
        .parse()
        .expect("bundled language identifier is valid");
    let resource =
        FluentResource::try_new(language.source().to_string()).unwrap_or_else(|(_, errors)| {
            panic!(
                "bundled FTL for {:?} has parse errors: {errors:?}",
                language
            )
        });
    let mut bundle = FluentBundle::new(vec![langid]);
    bundle.set_use_isolating(false);
    bundle
        .add_resource(resource)
        .expect("bundled FTL resources contain unique message ids");
    bundle
}

fn format_from_bundle(
    bundle: &FluentBundle<FluentResource>,
    id: &'static str,
    args: Option<&FluentArgs<'_>>,
) -> Option<String> {
    let message = bundle.get_message(id)?;
    let pattern = message.value()?;
    let mut errors = Vec::new();
    let value: Cow<'_, str> = bundle.format_pattern(pattern, args, &mut errors);
    Some(value.into_owned())
}

fn detect_system_language() -> Option<LanguagePreference> {
    locale_candidates()
        .into_iter()
        .find_map(|tag| language_from_tag(&tag))
}

fn locale_candidates() -> Vec<String> {
    ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|key| std::env::var(key).ok())
        .flat_map(|value| {
            value
                .split(':')
                .map(normalize_locale_tag)
                .filter(|value| !value.is_empty())
                .collect::<Vec<_>>()
        })
        .collect()
}

fn normalize_locale_tag(value: &str) -> String {
    value
        .trim()
        .split('.')
        .next()
        .unwrap_or_default()
        .split('@')
        .next()
        .unwrap_or_default()
        .replace('_', "-")
}

fn language_from_tag(value: &str) -> Option<LanguagePreference> {
    let normalized = normalize_locale_tag(value).to_ascii_lowercase();
    if normalized.is_empty() || normalized == "c" || normalized == "posix" {
        return None;
    }

    if normalized == "en" || normalized.starts_with("en-") {
        return Some(LanguagePreference::English);
    }
    if normalized == "ru" || normalized.starts_with("ru-") {
        return Some(LanguagePreference::Russian);
    }
    if normalized == "ja" || normalized.starts_with("ja-") {
        return Some(LanguagePreference::Japanese);
    }
    if normalized == "es" || normalized.starts_with("es-") {
        return Some(LanguagePreference::Spanish);
    }
    if normalized == "de" || normalized.starts_with("de-") {
        return Some(LanguagePreference::German);
    }
    if normalized == "zh" || normalized.starts_with("zh-") {
        if normalized.contains("hant")
            || normalized.ends_with("-tw")
            || normalized.ends_with("-hk")
            || normalized.ends_with("-mo")
        {
            Some(LanguagePreference::ChineseTraditional)
        } else {
            Some(LanguagePreference::ChineseSimplified)
        }
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn language_settings_roundtrip() {
        for language in LANGUAGE_CHOICES {
            assert_eq!(
                LanguagePreference::from_setting(language.as_setting()),
                Some(language)
            );
        }
        assert_eq!(
            LanguagePreference::from_setting("zh_TW.UTF-8"),
            Some(LanguagePreference::ChineseTraditional)
        );
        assert_eq!(
            LanguagePreference::from_setting("zh_CN.UTF-8"),
            Some(LanguagePreference::ChineseSimplified)
        );
    }

    #[test]
    fn bundled_catalogs_parse_and_have_matching_ids() {
        let english_ids = message_ids(EN_US);
        assert!(!english_ids.is_empty());

        for (language, source) in CATALOGS {
            FluentResource::try_new((*source).to_string())
                .unwrap_or_else(|(_, errors)| panic!("{language:?}: {errors:?}"));
            assert_eq!(message_ids(source), english_ids, "{language:?}");
        }
    }

    #[test]
    fn translations_format_arguments() {
        let i18n = I18n::new(LanguagePreference::English);
        assert_eq!(i18n.text("action-add"), "Add");
        assert_eq!(
            i18n.text_with_str("settings-current-value", "value", "Dark"),
            "Current: Dark"
        );
        assert_eq!(
            i18n.text_with_number("settings-last-backup-days", "days", 3),
            "Last backup: 3 days ago."
        );
    }

    fn message_ids(source: &str) -> BTreeSet<String> {
        source
            .lines()
            .filter_map(|line| {
                if line.starts_with(char::is_whitespace) {
                    return None;
                }
                let (id, _) = line.split_once('=')?;
                let id = id.trim();
                if id.is_empty()
                    || id.starts_with('#')
                    || !id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
                {
                    None
                } else {
                    Some(id.to_string())
                }
            })
            .collect()
    }
}
