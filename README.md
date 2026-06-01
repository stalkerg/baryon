# Proton Authenticator GPUI

Native Linux Proton Authenticator client built with Rust + GPUI.

The app is intentionally native: GPUI UI, Rust application state, encrypted local libSQL storage,
Linux Secret Service integration, native file dialogs/clipboard, and native Proton Sync through
`proton-auth-native`. It is not a Tauri/WebView/browser wrapper.

This project is licensed under GPL-3.0-only.

Current supported targets are local development with `cargo run` and packaged Linux distribution via Flatpak. AppImage, `.deb`, and `.rpm` are intentionally out of scope at this stage.

See [`docs/PLAN_GPUI.md`](docs/PLAN_GPUI.md) for the build plan.

See [`docs/RUNNING.md`](docs/RUNNING.md) for local development, tests, and Flatpak build instructions.
