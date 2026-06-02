# Build State

SPDX-License-Identifier: GPL-3.0-only

This file is the durable execution log for the native GPUI Baryon build. Before starting each phase or major stage, reread this file and update it with the current state, next action, and completed work.

## Current Stage

- Stage: Phase 7 — GPUI UI parity with the original Tauri Authenticator app
- Status: in progress — screenshot-driven Settings scroll polish is implemented and validated; next manual launch should verify the Settings modal no longer looks clipped and exposes a clear scroll affordance when its content overflows
- Last updated: 2026-06-02

## Governing Constraints

- Follow `AGENTS.md`: KISS, YAGNI, DRY, high test coverage, no hacks, no fake completion.
- Follow `docs/PLAN_GPUI.md`.
- Native Rust + GPUI only.
- No WebView, WebKitGTK, Tauri, React, Redux, IndexedDB, Dexie, JS/TS runtime, or WASM local app core.
- Current supported targets: `cargo run` and Flatpak only.
- License: GPL-3.0-only; new source files must carry `SPDX-License-Identifier: GPL-3.0-only`.
- Storage: libSQL embedded local database, dependency range `0.9`, with default features disabled and `core` enabled.

## Completed Work

- Created the project, GPL-3.0-only license, English GPUI plan, and AGENTS engineering guidelines.
- Set the `libsql` dependency requirement broadly to `0.9` instead of pinning a patch version.
- Created this durable build-state file.
- Prepared the Rust workspace with crates:
  - `authenticator-domain`;
  - `authenticator-security`;
  - `authenticator-storage`;
  - `authenticator-import`;
  - `authenticator-sync`;
  - `authenticator-ui`.
- Added path dependency to `../proton-pass-common/proton-authenticator` and reused it for entry mapping, TOTP/Steam generation, import/export, and sync operation mapping.
- Implemented Phase 0 native skeleton:
  - GPUI window boots from `cargo run`;
  - logging initializes in `src/main.rs`;
  - basic app state model exists;
  - basic Proton-like dark theme exists;
  - a native GPUI sample card renders with a code generated through the Proton Rust core.
- Implemented initial Phase 1/2 foundations:
  - domain model and mapping to/from `proton_authenticator::AuthenticatorEntry`;
  - generated current/next code view models;
  - AES-256-GCM helper with the planned domain separation tags;
  - storage key model, keyring Secret Service adapter, and in-memory test adapter;
  - Argon2id password verifier/offline verifier;
  - libSQL migrations and encrypted item repository;
  - storage key ref persistence;
  - key rotation for local items;
  - Proton-compatible import/export wrapper and backup pruning helpers;
  - sync operation wrapper around the existing core algorithm.

- Added `authenticator-app` service crate:
  - first-run storage key resolution;
  - Secret Service/keyring storage key creation;
  - explicit fallback consent path when keyring is unavailable;
  - local add/list/search/delete service methods;
  - code generation service method without logging secrets.
- Wired GPUI runtime to real local libSQL storage under the user data directory.
- Added one central GPUI ticker using `Timer::after` to refresh all displayed codes; no per-card timers.
- Added native clipboard copy on code click through GPUI clipboard APIs.
- Added explicit fallback warning screen and consent button.
- Added a temporary native local “Add sample TOTP” action that exercises the real encrypted add/list/delete flow; the full add/edit form remains next.
- Added local reorder support in storage and app service with tests.
- Replaced the temporary add action with a native GPUI add-entry panel using reusable native text inputs.
- Added UI support for creating both TOTP and Steam entries through the real service/storage path.
- Added edit-entry UI using the same native GPUI text-input form and real encrypted update service path.
- Added native search input UI backed by clear-text metadata search.
- Added delete confirmation before removing a local entry.
- Added native move-up/move-down reorder UI backed by the implemented encrypted storage reorder service.
- Fixed item reload behavior so add/edit/delete preserves the active search filter instead of showing an inconsistent full list.
- Added import/export application-service methods:
  - import from supported provider bytes through the Proton Rust core;
  - persist imported items into encrypted libSQL storage;
  - Proton Authenticator JSON export;
  - password-protected Proton export for manual encrypted export / backup use.
- Added native GPUI import/export UI:
  - provider cycling for supported import providers;
  - native GPUI/Linux portal open-file and save-file prompts;
  - optional secure import/export password fields;
  - import result notification and real encrypted storage persistence;
  - Proton JSON export with optional password encryption.
- Added automatic encrypted backup support:
  - backup configuration persisted in libSQL `backup_state`;
  - backup password encrypted with the storage key using the `authenticator;backup-password` domain tag;
  - backup directory validation keeps configured folders inside the user's home directory and rejects symlink paths;
  - daily encrypted backup writer uses Proton password-protected export format;
  - retention pruning keeps the latest five daily backup files and ignores unrelated files;
  - GPUI backup panel selects folders through native portals, enables backups, and can run a backup immediately;
  - configured backups run automatically after local add/edit/delete/reorder/import changes.
- Added password-lock service foundation:
  - Argon2id password-derived storage key;
  - encrypted offline verifier;
  - key rotation from current storage key to password-derived key;
  - locked startup detection for password-keyed storage;
  - password unlock with failed-attempt accounting.
- Added password-lock GPUI surfaces:
  - secure native text input masking for password fields;
  - locked startup unlock screen;
  - password-lock enable/change panel that rotates local encrypted storage to a password-derived key.
- Added local reset/recovery flow:
  - repository-level transaction that clears local items, remote keys, storage key references, settings, and backup state;
  - app-service reset that also removes obsolete keyring secrets when applicable and creates a fresh first-run storage key;
  - automatic destructive local reset after the configured maximum failed password unlock attempts;
  - explicit two-step GPUI reset confirmation with destructive-data warnings.
- Added Phase 4 native UX improvements:
  - issuer initials badges on item cards;
  - native countdown progress indicator on each item card while keeping one central ticker;
  - baseline keyboard shortcuts for add entry (`Ctrl+N`), focus search (`Ctrl+F`), and cancel/clear (`Escape`).
- Added Phase 6 development Flatpak packaging assets and documentation:
  - Flatpak manifest under `packaging/flatpak/`;
  - desktop entry, AppStream metadata, and scalable SVG icon;
  - minimal runtime permissions for Wayland/X11 fallback, DRI, Secret Service, and desktop portals;
  - `docs/RUNNING.md` with `cargo run`, tests, and Flatpak build/run instructions.
- Chosen Phase 5 native authentication direction:
  - use the in-workspace `crates/proton-auth-native` crate for SRP, 2FA, data-password/key-salt handling, session resume, and token refresh;
  - `proton-auth-native` is the minimal MIT-derived transplant from donor commit `0c40d52`, with notices preserved and without Drive/PDCLI code;
  - implement GPUI-native username/password and 2FA surfaces;
  - persist Proton `StoredCredentials` only through Linux Secret Service/keyring;
  - do not use browser, WebView, Tauri login, OAuth web flow, manual token entry, or plaintext token fallback.
- Added Phase 5 Proton session foundation:
  - in-workspace dependency on `crates/proton-auth-native`;
  - `authenticator-sync` session module for Secret Service-backed `StoredCredentials`;
  - native SRP login entry point using `ProtonAPISession::begin`;
  - native 2FA completion through `apply_second_factor_code` and `apply_data_password`;
  - session resume from keyring credentials;
  - token-refresh subscription that persists refreshed credentials back to the keyring;
  - no plaintext credential fallback.
- Added GPUI-native Proton authentication UI:
  - startup restores saved Proton sessions from Secret Service;
  - username/password sign-in runs through native SRP via `proton-auth-native`;
  - password input is cleared immediately after dispatching sign-in;
  - native 2FA prompt completes login without a browser/WebView/Tauri flow;
  - retryable 2FA failures keep the pending SRP session instead of forcing password re-entry;
  - sign-out removes local Secret Service credentials before attempting remote session revocation;
  - session status is visible in the Proton Sync panel.
- Added native Authenticator API client foundation:
  - default production API base `https://authenticator.proton.me/api/`;
  - typed request/response models for remote keys, paged entries, bulk create/update/delete, and reorder;
  - authenticated requests use `ProtonAPISession` token credentials directly and retry once after token refresh on HTTP 401;
  - entry contents are base64 encoded/decoded with typed helpers;
  - Proton success code validation rejects non-1000 responses.
- Added native sync crypto and orchestration:
  - remote Authenticator keys are encrypted/decrypted with Proton user keys through a direct `proton-rpgp` dependency;
  - if no remote Authenticator key exists, sync creates one and uploads it through the native API client;
  - remote entries are decrypted with the `proton-authenticator` core and converted into local sync entries;
  - local entries are encrypted with the selected remote Authenticator key for create/update requests;
  - local synced deletes are now hidden tombstones until remote deletion succeeds;
  - app-service sync fetches remote entries, calculates operations with the existing Rust core, applies local upserts/deletes, pushes creates/updates/deletes, and reapplies remote-first ordering;
  - the GPUI Proton Sync panel exposes a real native “Sync now” action for authenticated sessions.
- Added restored-session key unlock support:
  - sync failures caused by missing unlocked Proton user keys are detected in the GPUI layer;
  - authenticated sessions can show a dedicated secure Proton password prompt to run `apply_data_password`;
  - the password is cleared immediately after dispatching the unlock task;
  - no browser/WebView flow and no persisted Proton password are introduced.
- Added native Google Authenticator QR-image import:
  - the importer reuses the existing `proton-authenticator` QR parser instead of adding a new decoder;
  - the GPUI import provider picker exposes the QR-image provider;
  - invalid/non-image QR imports fail explicitly instead of falling through as UTF-8 text.
- Added native remote reorder propagation for authenticated Proton sessions:
  - local GPUI move-up/move-down still updates encrypted local ordering first;
  - when a Proton session is available, the app derives the moved remote entry and nearest previous synced entry and calls the Authenticator reorder API asynchronously;
  - unsynced local entries are skipped when deriving the remote `AfterID`, because the server can only order remote entries.
- Added durable offline reorder replay:
  - user-initiated local reorders persist a pending order marker in libSQL;
  - the pending order snapshot is restored after content upserts so stale remote entry order cannot overwrite local intent before replay;
  - Proton sync replays the full synced-entry order before clearing the marker;
  - if unsynced local entries remain, the marker is retained so their relative order can be replayed after they are uploaded;
  - stale remote ordering is not applied over a pending local order;
  - local create pushes are sorted by local order before remote creation.
- Added local Proton disconnect cleanup:
  - signing out clears local sync metadata from retained entries so future sessions can relink safely;
  - pending synced-delete tombstones are removed locally instead of being resurrected as visible entries;
  - local Secret Service session removal and remote revoke still run through the native session service.
- Expanded keyboard shortcuts:
  - `Ctrl+I` opens the native import file picker;
  - `Ctrl+E` opens the native export save dialog.
- Refreshed README/RUNNING documentation to describe the app as a native Rust + GPUI client
  rather than an experimental web-wrapper-style project, and documented useful shortcuts.
- Updated development Flatpak packaging for the native sync direction:
  - runtime network access is now declared because Proton Sync uses the native Rust API client;
  - sibling path sources include the full `proton-pass-common` tree, matching the remaining Cargo path dependency;
  - `docs/RUNNING.md` documents the required sibling checkout layout and runtime network requirement.
- Validated the development Flatpak build with `flatpak-builder 1.4.6` after the builder became available:
  - manifest now targets Freedesktop 25.08 so the Rust SDK extension provides a compiler new enough for the locked dependency graph;
  - manifest declares the Rust, Go, and LLVM 21 SDK extensions required by the native dependency stack;
  - source copies skip `.git`, `target`, `.flatpak-builder`, and `build-dir` artifacts to avoid packaging local build output;
  - AppStream metadata composes successfully with GPL-3.0-only project license metadata and a permissive metadata-file license accepted by AppStream;
  - `/app/bin/baryon` and installed desktop/metainfo assets were smoke-checked inside the Flatpak sandbox;
  - `ldd` inside the Flatpak sandbox reports no missing dynamic libraries.
- Verified with `cargo fmt --all` and `cargo test --workspace`.
- Reverted the unintended `proton-sdk-rs2` sibling checkout change (`a66b33e`) and returned that repository to donor commit `0c40d52`; the SDK is no longer part of this app's release process.
- Added `THIRD_PARTY_NOTICES.md` and `LICENSES/MIT.txt` for the MIT donor code.
- Added `crates/proton-auth-native` and replaced `authenticator-sync` imports with it; PGP imports now use direct `proton-rpgp`.
- Removed the `../proton-sdk-rs2` Cargo path dependency and Flatpak source.
- Renamed the user-facing project identity to Baryon:
  - Cargo package and binary are `baryon`;
  - Flatpak app-id is `dev.stalkerg.Baryon`;
  - `x-pm-appversion` app name is `baryon`;
  - README/AppStream clarify that Baryon is unofficial and not affiliated with, endorsed by, or sponsored by Proton AG.
- Validated the Baryon rename:
  - `cargo metadata --locked --format-version=1` reports the root package as `baryon`;
  - `cargo test --workspace --locked` passes with 73 tests;
  - `flatpak-builder --force-clean build-dir packaging/flatpak/dev.stalkerg.Baryon.yml` builds successfully;
  - sandbox smoke checks confirm `/app/bin/baryon`, the `dev.stalkerg.Baryon` desktop/metainfo/icon assets, and dynamic-library resolution.
- Ran the pre-test readiness audit after Radicle publication:
  - `cargo fmt --all -- --check` is clean;
  - `cargo metadata --locked --format-version=1` still reports root package `baryon` and no sibling `proton-sdk-rs2` path;
  - `cargo clippy --workspace --locked --all-targets -- -D warnings` is clean after small idiomatic cleanups;
  - `cargo test --workspace --locked` passes with 73 tests;
  - `flatpak-builder --force-clean build-dir packaging/flatpak/dev.stalkerg.Baryon.yml` builds successfully;
  - sandbox smoke checks confirm installed files and dynamic-library resolution.
- Fixed first manual-launch UX issues:
  - main in-app header now says `Baryon` instead of the old project name;
  - native text inputs use the dark GPUI theme instead of the unstyled white example-input appearance;
  - the root view is vertically scrollable so lower panels are reachable in the initial window size;
  - default manual export filename is now `baryon-export.json`.
- Simplified the default manual-test surface:
  - startup now shows a compact codes toolbar and empty state instead of every sync/security/import/backup panel at once;
- Started Phase 7 GPUI UI parity work after comparing the original React/Tauri app:
  - target home screen is Add + Search + sync status + Settings, then a responsive codes grid or empty state;
  - sync/security/import/export/backups belong in a Settings modal, not the default home surface;
  - add/edit/delete flows should render as modal overlays;
  - item cards should prioritize click-to-copy and hide management controls behind compact menus.
- Implemented the first Phase 7 GPUI UI parity pass:
  - default window size now matches the original Tauri Linux window baseline (800×600);
  - home screen now uses an original-style navbar with Add, Search, sync status, and Settings;
  - removed the separate Baryon header/status shell from the normal ready state;
  - add/edit, settings, delete confirmation, and local reset now render as modal overlays;
  - settings groups now contain Security, Device sync, Backups, Appearance, and Manage your data;
  - item cards now render in a wrapping grid, copy the code on card click, support right-click/overflow item actions, show issuer badge, countdown indicator, next code, search highlighting, hide-code toggle, and plain/boxed digit style.
- Implemented a follow-up UI parity cleanup after the 2026-06-02 09:31 screenshot:
  - removed the startup storage/debug notification from the empty state;
  - changed notifications into bottom-right toast overlays instead of full-width content rows;
  - made search live through a GPUI `TextInput` observer, matching the original app's immediate search behavior;
  - removed the extra `Search` button from the navbar;
  - clearing search no longer emits a noisy notification.
- Implemented a second UI parity cleanup after the 2026-06-02 10:07/10:08 screenshots:
  - constrained the navbar search width so it no longer stretches across the whole window;
  - moved Proton sign-in/2FA controls out of Settings into a dedicated Device sync modal;
  - made Settings closer to the original compact row-based modal structure, with sync represented as a row/action instead of an always-visible login form;
  - added an internal scroll area to the Settings modal so lower sections are reachable without the modal spilling below the window.
- Added UI/UX documentation for the original React/Tauri Authenticator app and the native GPUI port:
  - `docs/ORIGINAL_AUTHENTICATOR_UI_UX.md` now records factual observations only, including original scroll-container and scrollbar visibility behavior;
  - `docs/BARYON_GPUI_UI_PORT_GUIDE.md` contains Baryon's derived GPUI port requirements, checklist, accepted deviations, and scroll strategy.
- Implemented a second native GPUI UI/UX parity pass based on the separated UI docs:
  - root ready view is no longer a generic full-page scroll surface;
  - navbar is fixed to the top of the ready view with Add, bounded live search, compact clear affordance, sync status, and settings action;
  - item cards now live in an internal scrollable grid area below the navbar, matching the original grid-scroll model;
  - the Settings modal is more compact and row-based, with Security, Backups, Appearance, and Manage your data sections;
  - App lock, automatic backup configuration, import, and export now open dedicated modal flows instead of expanding Settings into a large inline form;
  - delete confirmation titles include the selected code display name;
  - modal overlays are centered and use separate GPUI element ids so nested settings/import/export/backup/lock flows do not share scroll state;
  - the main window now declares the original minimum size baseline of 420×480.
- Validated the first Phase 7 GPUI UI parity pass with:
  - `cargo fmt --all -- --check`;
  - `cargo clippy --workspace --locked --all-targets -- -D warnings`;
  - `cargo test --workspace --locked`.
- Validated the second GPUI UI/UX parity pass with:
  - `cargo fmt --all -- --check`;
  - `cargo clippy --workspace --locked --all-targets -- -D warnings`;
  - `cargo test --workspace --locked`;
  - `flatpak-builder --force-clean build-dir packaging/flatpak/dev.stalkerg.Baryon.yml`.
- Implemented screenshot-driven Settings scroll polish after the 2026-06-02 12:11/12:12 screenshots:
  - Settings content now uses a tracked GPUI `ScrollHandle` instead of invisible overflow-only scrolling;
  - the Settings modal draws a thin native scroll indicator derived from current offset, viewport height, and max scroll offset;
  - Settings content padding and gaps are more compact so the modal behaves like a scrollable settings list instead of a clipped large form.
- Validated the screenshot-driven Settings scroll polish with:
  - `cargo fmt --all -- --check`;
  - `cargo clippy --workspace --locked --all-targets -- -D warnings`;
  - `cargo test --workspace --locked`;
  - `flatpak-builder --force-clean build-dir packaging/flatpak/dev.stalkerg.Baryon.yml`.
- Validated the transplant:
  - `cargo metadata --locked` contains no `proton-sdk-rs2` package or `../proton-sdk-rs2` path;
  - `cargo test --workspace --locked` passes;
  - the development Flatpak builds without the `../../../proton-sdk-rs2` source;
  - sandbox smoke checks confirm the installed binary/assets exist and `ldd` reports no missing dynamic libraries.

## Test Coverage Snapshot

- 73 Rust unit/integration-style tests currently pass across app/domain/security/storage/import/sync/ui/proton-auth-native crates plus the root dependency-guard integration test.
- Covered areas include domain entry round trips, TOTP generation, debug redaction, AES-GCM failure paths, password verifier success/failure, libSQL migrations, encrypted storage, search over clear metadata, key rotation, destructive local reset, failed-unlock reset behavior, Proton export round trips, encrypted export round trips, encrypted backup writing, backup-state persistence, backup pruning, issuer-initial generation, local pending sync operation mapping, Proton session credential persistence, Proton auth UI status mapping, Authenticator API payload/base64/response-code mapping, remote key PGP encryption/decryption, remote entry encrypt/decrypt mapping, synced-delete tombstones, sync summary UI messaging, and restored-session key-unlock detection.
- New coverage includes Google Authenticator QR-image import success/failure, durable pending order storage, remote order replay derivation around unsynced local entries, pending-order snapshot restoration, local Proton disconnect cleanup, Authenticator reorder API payload shape, StoredCredentials JSON round trips, session restore from stored credentials, token refresh notification publishing, authenticated request header construction, user-key response mapping, 2FA response mapping, and a Cargo metadata/manifests guard against reintroducing a `proton-sdk-rs2` path dependency.
- Flatpak validation now covers a full development `flatpak-builder --force-clean` release build without `proton-sdk-rs2`, plus sandbox smoke checks for installed files and dynamic-library resolution.

## Next Actions

1. Use `docs/ORIGINAL_AUTHENTICATOR_UI_UX.md` as the checklist before any further GPUI UI edits.
2. Manually launch `cargo run` and compare the GPUI home screen, empty state, cards, settings modal, and add/edit modal against the original Tauri app.
3. Polish any remaining visual parity issues found during manual comparison.
4. Exercise native sync against a real Proton account from `cargo run` and fix any protocol mismatches cleanly.
5. Improve sync progress reporting if real-account validation shows long-running phases need separate status messages.

## Open Decisions / Blockers

- Native Proton Sync protocol validation requires a real Proton account session from `cargo run`.
