# Baryon

Baryon is an unofficial native Linux authenticator client for Proton Authenticator sync, built with Rust + GPUI.

The app is intentionally native: GPUI UI, Rust application state, encrypted local libSQL storage, Linux Secret Service integration, native file dialogs/clipboard, and native Proton Sync through `proton-auth-native`. It is not a Tauri/WebView/browser wrapper.

Baryon is not affiliated with, endorsed by, or sponsored by Proton AG.

This project is licensed under GPL-3.0-only.

Current supported targets are local development with `cargo run` and packaged Linux distribution via Flatpak. AppImage, `.deb`, and `.rpm` are intentionally out of scope at this stage.

The canonical source is intended to be published on Radicle.

See [`docs/PLAN_GPUI.md`](docs/PLAN_GPUI.md) for the build plan.

See [`docs/RUNNING.md`](docs/RUNNING.md) for local development, tests, and Flatpak build instructions.
