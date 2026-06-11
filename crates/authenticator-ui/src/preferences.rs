// SPDX-License-Identifier: GPL-3.0-only

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum DigitStyle {
    #[default]
    Plain,
    Boxed,
}

impl DigitStyle {
    pub(crate) fn as_setting(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Boxed => "boxed",
        }
    }

    pub(crate) fn from_setting(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "plain" => Some(Self::Plain),
            "boxed" => Some(Self::Boxed),
            _ => None,
        }
    }
}
