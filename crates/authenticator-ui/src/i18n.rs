// SPDX-License-Identifier: GPL-3.0-only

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

    fn locale(self) -> &'static str {
        match self.resolved() {
            Self::System | Self::English => "en-US",
            Self::Russian => "ru",
            Self::Japanese => "ja",
            Self::ChineseSimplified => "zh-CN",
            Self::ChineseTraditional => "zh-HK",
            Self::Spanish => "es",
            Self::German => "de",
        }
    }
}

pub struct I18n {
    language: LanguagePreference,
}

impl I18n {
    pub fn new(preference: LanguagePreference) -> Self {
        rust_i18n::set_locale(preference.locale());
        Self {
            language: preference.resolved(),
        }
    }

    pub fn text(&self, id: &'static str) -> String {
        self.format(id, &[])
    }

    pub fn text_with_str(&self, id: &'static str, name: &'static str, value: &str) -> String {
        self.format(id, &[(name, value)])
    }

    pub fn text_with_two_str(
        &self,
        id: &'static str,
        first_name: &'static str,
        first_value: &str,
        second_name: &'static str,
        second_value: &str,
    ) -> String {
        self.format(
            id,
            &[(first_name, first_value), (second_name, second_value)],
        )
    }

    #[allow(clippy::too_many_arguments)]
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
        self.format(
            id,
            &[
                (first_name, first_value),
                (second_name, second_value),
                (third_name, third_value),
            ],
        )
    }

    pub fn text_with_number(&self, id: &'static str, name: &'static str, value: i64) -> String {
        let value = value.to_string();
        self.format(id, &[(name, value.as_str())])
    }

    fn format(&self, id: &'static str, args: &[(&'static str, &str)]) -> String {
        let locale = self.language.locale();

        if let Some(plural_key) = plural_translation_key(self.language, id, args)
            && let Some(value) = format_translation(locale, &plural_key, args)
        {
            return value;
        }

        format_translation(locale, id, args).unwrap_or_else(|| id.to_string())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PluralCategory {
    One,
    Few,
    Other,
}

fn plural_category(language: LanguagePreference, count: i64) -> PluralCategory {
    match language.resolved() {
        LanguagePreference::Russian => {
            let n = count.unsigned_abs();
            let mod_10 = n % 10;
            let mod_100 = n % 100;
            if mod_10 == 1 && mod_100 != 11 {
                PluralCategory::One
            } else if (2..=4).contains(&mod_10) && !(12..=14).contains(&mod_100) {
                PluralCategory::Few
            } else {
                PluralCategory::Other
            }
        }
        LanguagePreference::English | LanguagePreference::Spanish | LanguagePreference::German => {
            if count == 1 {
                PluralCategory::One
            } else {
                PluralCategory::Other
            }
        }
        LanguagePreference::System
        | LanguagePreference::Japanese
        | LanguagePreference::ChineseSimplified
        | LanguagePreference::ChineseTraditional => PluralCategory::Other,
    }
}

fn plural_translation_key(
    language: LanguagePreference,
    id: &'static str,
    args: &[(&'static str, &str)],
) -> Option<String> {
    let count = args
        .iter()
        .find(|(name, _)| *name == "count")
        .and_then(|(_, value)| value.parse::<i64>().ok())?;
    let suffix = match plural_category(language, count) {
        PluralCategory::One => "one",
        PluralCategory::Few => "few",
        PluralCategory::Other => "other",
    };
    Some(format!("{id}.{suffix}"))
}

fn format_translation(locale: &str, key: &str, args: &[(&'static str, &str)]) -> Option<String> {
    let pattern = crate::_rust_i18n_try_translate(locale, key)?;
    if args.is_empty() {
        return Some(pattern.into_owned());
    }

    let keys: Vec<&str> = args.iter().map(|(name, _)| *name).collect();
    let values: Vec<String> = args.iter().map(|(_, value)| (*value).to_string()).collect();
    Some(rust_i18n::replace_patterns(&pattern, &keys, &values))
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
    fn rust_i18n_catalogs_are_loaded() {
        let locales = rust_i18n::available_locales!();
        for locale in ["de", "en-US", "es", "ja", "ru", "zh-CN", "zh-HK"] {
            assert!(
                locales.iter().any(|available| available.as_ref() == locale),
                "{locale}"
            );
            assert!(
                crate::_rust_i18n_try_translate(locale, "action-add").is_some(),
                "{locale}"
            );
        }
    }

    #[test]
    fn catalog_files_have_matching_top_level_keys() {
        let english_ids = catalog_keys(include_str!("../i18n/en-US.yml"));
        assert!(!english_ids.is_empty());

        for (locale, source) in [
            ("de", include_str!("../i18n/de.yml")),
            ("es", include_str!("../i18n/es.yml")),
            ("ja", include_str!("../i18n/ja.yml")),
            ("ru", include_str!("../i18n/ru.yml")),
            ("zh-CN", include_str!("../i18n/zh-CN.yml")),
            ("zh-HK", include_str!("../i18n/zh-HK.yml")),
        ] {
            assert_eq!(catalog_keys(source), english_ids, "{locale}");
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

    #[test]
    fn plural_translations_use_locale_rules() {
        let english = I18n::new(LanguagePreference::English);
        assert_eq!(
            english.text_with_number("import-code-count", "count", 1),
            "1 code"
        );
        assert_eq!(
            english.text_with_number("import-code-count", "count", 2),
            "2 codes"
        );

        let russian = I18n::new(LanguagePreference::Russian);
        assert_eq!(
            russian.text_with_number("import-code-count", "count", 1),
            "1 код"
        );
        assert_eq!(
            russian.text_with_number("import-code-count", "count", 2),
            "2 кода"
        );
        assert_eq!(
            russian.text_with_number("import-code-count", "count", 5),
            "5 кодов"
        );
    }

    fn catalog_keys(source: &str) -> BTreeSet<String> {
        source
            .lines()
            .filter_map(|line| {
                if line.starts_with(char::is_whitespace) {
                    return None;
                }
                let (id, _) = line.split_once(':')?;
                if id == "_version" || id.is_empty() {
                    return None;
                }
                assert!(
                    id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-'),
                    "{id}"
                );
                Some(id.to_string())
            })
            .collect()
    }
}
