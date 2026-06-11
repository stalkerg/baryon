// SPDX-License-Identifier: GPL-3.0-only

rust_i18n::i18n!("i18n", fallback = "en-US");

pub mod app;
#[cfg(target_os = "linux")]
mod biometric;
mod camera_import;
pub mod components;
mod gpui_http;
mod i18n;
mod import_flow;
mod preferences;
pub mod state;
pub mod theme;

pub use app::{log_dir, run};
