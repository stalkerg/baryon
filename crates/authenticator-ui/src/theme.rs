// SPDX-License-Identifier: GPL-3.0-only

use gpui::{Hsla, WindowAppearance, rgb};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ThemeMode {
    #[default]
    Automatic,
    Dark,
    Light,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            Self::Automatic => "auto",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn from_setting(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" | "automatic" => Some(Self::Automatic),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub background: Hsla,
    pub panel: Hsla,
    pub panel_hover: Hsla,
    pub text: Hsla,
    pub muted_text: Hsla,
    pub accent: Hsla,
    pub border: Hsla,
    pub danger: Hsla,
}

impl Theme {
    pub fn for_mode(mode: ThemeMode, system_appearance: WindowAppearance) -> Self {
        match mode {
            ThemeMode::Automatic => Self::for_appearance(system_appearance),
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
        }
    }

    pub fn for_appearance(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
        }
    }

    pub fn dark() -> Self {
        Self {
            background: rgb(0x111019).into(),
            panel: rgb(0x1b1828).into(),
            panel_hover: rgb(0x252036).into(),
            text: rgb(0xf4f0ff).into(),
            muted_text: rgb(0xa9a2bf).into(),
            accent: rgb(0x6d4aff).into(),
            border: rgb(0x332d46).into(),
            danger: rgb(0xff6b8a).into(),
        }
    }

    pub fn light() -> Self {
        Self {
            background: rgb(0xfbf9fe).into(),
            panel: rgb(0xffffff).into(),
            panel_hover: rgb(0xf4f0fe).into(),
            text: rgb(0x2b2442).into(),
            muted_text: rgb(0x52527a).into(),
            accent: rgb(0x8a6eff).into(),
            border: rgb(0xe3dffa).into(),
            danger: rgb(0xcc2d4f).into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ThemeMode;

    #[test]
    fn theme_mode_settings_match_original_values() {
        assert_eq!(ThemeMode::Automatic.as_setting(), "auto");
        assert_eq!(ThemeMode::Dark.as_setting(), "dark");
        assert_eq!(ThemeMode::Light.as_setting(), "light");

        assert_eq!(ThemeMode::from_setting("auto"), Some(ThemeMode::Automatic));
        assert_eq!(
            ThemeMode::from_setting("Automatic"),
            Some(ThemeMode::Automatic)
        );
        assert_eq!(ThemeMode::from_setting("dark"), Some(ThemeMode::Dark));
        assert_eq!(ThemeMode::from_setting("light"), Some(ThemeMode::Light));
        assert_eq!(ThemeMode::from_setting("unknown"), None);
    }
}
