// SPDX-License-Identifier: GPL-3.0-only

use gpui::{Hsla, rgb};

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
}
