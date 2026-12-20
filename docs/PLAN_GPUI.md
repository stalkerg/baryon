# Baryon Roadmap

SPDX-License-Identifier: GPL-3.0-only

Last updated: 2026-08-04

## Overview

Baryon is an unofficial native Linux authenticator client built with Rust and GPUI. It provides an
encrypted local authenticator vault and optional compatibility with Proton Authenticator sync.

Baryon is not affiliated with, endorsed by, or sponsored by Proton AG.

## Current scope

Supported for the current pre-release stage:

- local development with `cargo run`;
- Linux packaging through the Flatpak development manifest;
- native GPUI UI;
- encrypted local libSQL storage;
- Linux Secret Service/keyring integration;
- local TOTP and Steam entries;
- import/export and encrypted backups;
- password app lock;
- native Proton login, 2FA, key unlock, token refresh, and Authenticator sync API support.

Not in scope for the current stage:

- WebView, WebKitGTK, Tauri, browser storage, JavaScript application core, or Web UI runtime;
- AppImage, `.deb`, or `.rpm` packages;
- automatic update UI.

## Implemented baseline

- Workspace split into domain, security, storage, import, sync, app, UI, and native Proton auth crates.
- Baryon GPUI app shell with token list, settings, modal flows, and desktop metadata.
- Local encrypted libSQL repository and storage-key management.
- Secret Service/keyring storage-key path with explicit fallback mode.
- Password app lock and locked startup flow.
- Add, edit, delete, search, copy, and reorder for TOTP and Steam entries.
- Current and next code generation through the shared Rust authenticator core.
- Token cards with issuer logo lookup, fallback glyphs, countdown numbers, hidden-code mode, and digit styles.
- Import/export support, including encrypted Proton Authenticator exports and Google QR imports.
- Automatic encrypted backups with retention pruning.
- Persisted UI settings for theme, digit style, hidden codes, animated code changes, and backup state.
- Native Proton SRP login, 2FA, key unlock, session resume, token refresh persistence, and Authenticator API client.
- Remote key handling, entry encryption/decryption, create/update/delete/reorder sync operations, and local disconnect cleanup.
- Flatpak development packaging with desktop entry, AppStream metadata, and hicolor icons.
- Standalone GPUI (`0.3.0`, `zed-industries/gpui`) and `gpui-component` (`1.0.0`,
  `longbridge/gpui-kit`) from crates.io, including upstream Wayland clipboard serial handling.

## Remaining validation

### Proton sync

The sync path is implemented and still needs broad real-account validation:

- first login with username/password;
- 2FA login;
- restored Secret Service session;
- key unlock after restored session;
- account with existing remote Authenticator keys;
- account with no remote Authenticator key;
- remote entries downloading into an empty local vault;
- local entries uploading to remote;
- local edit pushing an update;
- local delete pushing a delete and clearing tombstones;
- remote edit pulling locally;
- local reorder pushing remote order;
- offline reorder replay after reconnect;
- token refresh persistence;
- HTTP 401 single-refresh retry;
- disconnect and relink behavior.

### Local vault and UI

- Add TOTP with default and non-default digits, period, and algorithm.
- Add Steam entries.
- Add entries from `otpauth://` URIs.
- Edit all supported entry fields.
- Delete with confirmation.
- Search by issuer and account name.
- Verify issuer logos and fallback glyphs.
- Verify copy-to-clipboard on Wayland and X11 where available.
- Verify drag/drop reorder and context-menu reorder fallback.
- Verify theme, digit style, hidden-code mode, and animated-code setting persistence.

### Import, export, and backups

- Supported provider imports.
- Encrypted imports requiring a password.
- Google QR image import, including multiple selected images.
- Import skipped-entry and per-file failure summaries.
- Manual export with and without password.
- Backup enable, change folder, run now, retention pruning, and disable.

### App lock and recovery

- Password lock enable, unlock, change, and disable.
- Failed unlock attempt accounting.
- Destructive local reset after the configured failed-attempt threshold.
- Explicit local reset.
- Fallback storage warning and secure-now rotation to Secret Service.
- Fatal error screen and log-folder access.

### Runtime integration

Desirable GPUI/Linux follow-up items:

- content protection outside debug builds, if a clean GPUI/Linux API is available;
- `accept_first_mouse` parity, if exposed by GPUI/Linux;
- screenshot/privacy behavior review;
- provider-specific native file-picker extension filters, if GPUI exposes them;
- import-provider help link polish.

## Validation commands

Run after meaningful implementation changes:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo metadata --locked --format-version=1
```

Run after packaging, asset, or Flatpak metadata changes:

```sh
flatpak-builder --force-clean build-dir packaging/flatpak/app.baryon.Baryon.yml
```

Check that the release dependency graph has no sibling `proton-sdk-rs2` dependency:

```sh
grep -R "proton-sdk-rs2" Cargo.toml crates packaging
```

Expected result: no runtime/path dependency on `../proton-sdk-rs2`.

## Documentation references

- [`docs/RUNNING.md`](RUNNING.md) — local run, tests, and Flatpak instructions.
- [`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md) — donor and third-party notices.
- [`README.md`](../README.md) — project overview and links.
