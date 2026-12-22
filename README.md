<div align="center">
  <img src="packaging/flatpak/icons/hicolor/scalable/apps/app.baryon.Baryon.svg" alt="Baryon logo" width="128" height="128" />

  <h1>Baryon</h1>

  <p><strong>A native Linux authenticator client for Proton Authenticator sync.</strong></p>

  <p>
    <a href="LICENSE"><img alt="License: GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-6d4aff.svg" /></a>
    <img alt="Platform: Linux" src="https://img.shields.io/badge/platform-Linux-2f3136.svg" />
    <img alt="UI: GPUI" src="https://img.shields.io/badge/UI-GPUI-8b5cf6.svg" />
    <img alt="Runtime: Native Rust" src="https://img.shields.io/badge/runtime-native%20Rust-f97316.svg" />
  </p>
</div>

Baryon is an unofficial, fully native Linux authenticator application built with Rust and GPUI.
It provides a local encrypted authenticator vault and native Proton Authenticator sync support
without using a WebView, Tauri runtime, browser storage, or JavaScript application core.

Baryon is **not affiliated with, endorsed by, or sponsored by Proton AG**. Proton and Proton
Authenticator are referenced only to describe compatibility with the Proton Authenticator sync
protocol.

## Highlights

- Native GPUI interface designed to closely follow the Proton Authenticator desktop workflow.
- TOTP and Steam code support through the shared Proton Authenticator Rust core.
- Encrypted local libSQL storage for authenticator entries.
- Linux Secret Service integration for storage keys and Proton session credentials.
- Password app-lock support with offline verification and destructive-reset protection.
- Import/export support, including encrypted Proton Authenticator exports and Google QR imports.
- Automatic encrypted backups with retention pruning.
- Native Proton SRP login, 2FA, key unlock, token refresh, and Authenticator sync API client.
- Flatpak packaging assets, desktop metadata, AppStream metadata, and hicolor icons.

## Screenshots

<div align="center">
  <img src="docs/screenshots/vault-light.png" alt="Baryon token grid in light theme" width="48%" />
  <img src="docs/screenshots/vault-dark.png" alt="Baryon token grid in dark theme" width="48%" />
  <br />
  <img src="docs/screenshots/add-code-qr-uri.png" alt="Baryon QR and URI add-code dialog" width="64%" />
</div>

## Status

Baryon is in active pre-release validation. The local vault, native UI flows, import/export,
backups, app lock, issuer logos, clipboard handling, and Flatpak development packaging are
implemented. The Proton sync path is implemented and is being validated against real accounts.

Current supported targets:

- local development via `cargo run`;
- Linux packaging via the development Flatpak manifest.

Current packaging support is limited to the development Flatpak manifest; AppImage, `.deb`, and
`.rpm` packages are not part of the current stage.

## Quick start

This checkout is self-contained. The shared Proton Authenticator Rust core used by the
app is vendored under `third_party/proton-pass-common/` and wired through workspace
path dependencies.

Run locally:

```sh
cargo run
```

Install the development desktop entry and icons for KDE/desktop-shell icon lookup during
`cargo run`:

```sh
./scripts/install-dev-desktop-assets.sh
```

Run validation checks:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
```

See [`docs/RUNNING.md`](docs/RUNNING.md) for detailed local, test, and Flatpak instructions.

## Installation (Flatpak)

Download `baryon-v0.1.0-x86_64.flatpak` (and `SHA256SUMS.txt`) from
[GitHub Releases](https://github.com/stalkerg/baryon/releases), verify the checksum, and install:

```sh
sha256sum -c SHA256SUMS.txt
flatpak install --user ./baryon-v0.1.0-x86_64.flatpak
flatpak run app.baryon.Baryon
```

Make sure the Flathub remote is configured so Flatpak can fetch the `org.freedesktop.Platform//25.08` runtime if it is not already installed:

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
```

## Flatpak development build

```sh
flatpak-builder --force-clean build-dir packaging/flatpak/app.baryon.Baryon.yml
```

Run from the Flatpak build directory:

```sh
flatpak-builder --run build-dir packaging/flatpak/app.baryon.Baryon.yml baryon
```

The Flatpak sandbox keeps filesystem access portal-driven and grants runtime network access for
Proton Sync.

## Security model

- Entry secrets and notes are encrypted before being stored in the local libSQL database; `issuer`
  and `name` labels remain searchable in cleartext in the local database.
- Linux Secret Service is used for storage keys when available; if Secret Service is unavailable,
  Baryon asks for explicit consent before storing a local fallback key in the database.
- Proton session credentials are stored only through Secret Service/keyring; there is no plaintext
  session fallback.
- Proton passwords are used only for native login or key unlock and are not persisted. Derived
  Proton key-unlock material is stored in Secret Service so sync can resume after restart.
- Import/export/backup operations avoid logging secrets and keep password prompts local to the
  relevant flow.

## Project links

- GitHub repository: <https://github.com/stalkerg/baryon>
- Issue tracker: <https://github.com/stalkerg/baryon/issues>
- Build plan: [`docs/PLAN_GPUI.md`](docs/PLAN_GPUI.md)
- Running and packaging: [`docs/RUNNING.md`](docs/RUNNING.md)
- Third-party notices: [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)

## License

Baryon is licensed under [`GPL-3.0-only`](LICENSE).

Some code in `crates/proton-auth-native` is derived from MIT-licensed donor code with notices
preserved. See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) and [`LICENSES/MIT.txt`](LICENSES/MIT.txt).
