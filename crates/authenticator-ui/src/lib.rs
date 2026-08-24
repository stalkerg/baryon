// SPDX-License-Identifier: GPL-3.0-only

rust_i18n::i18n!("i18n", fallback = "en-US");

mod app;
#[cfg(target_os = "linux")]
mod biometric;
mod camera_import;
mod components;
mod gpui_http;
mod i18n;
mod import_flow;
mod preferences;
mod state;
mod theme;

pub use app::{log_dir, run};
