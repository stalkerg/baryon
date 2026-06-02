# Baryon GPUI Plan

SPDX-License-Identifier: GPL-3.0-only

Last updated: 2026-06-02

## Goal

Build **Baryon**, an unofficial fully native Linux authenticator client for Proton Authenticator sync, using **Rust + GPUI**.

Baryon is not a web wrapper, not a Tauri application, and not a WebView-based desktop shell. The application state, storage, security, sync, file access, clipboard, and UI are native Rust/Linux code.

## Non-Negotiable Constraints

- License: **GPL-3.0-only**.
- UI framework: **GPUI**.
- Supported run targets for the current stage:
  - `cargo run`;
  - Flatpak.
- No WebView, WebKitGTK, Tauri runtime, React, Redux, IndexedDB, Dexie, browser WebCrypto, JS/TS runtime, or WASM local app core.
- Local database: embedded `libsql` with the broad `0.9` dependency line:

```toml
libsql = { version = "0.9", default-features = false, features = ["core"] }
```

- Reuse the existing Rust Proton Authenticator core from:

```text
../proton-pass-common/proton-authenticator
```

- Keep the native Proton auth/session layer inside this workspace as `crates/proton-auth-native`, derived from the MIT donor code with notices preserved.
- Do not reintroduce a dependency on `../proton-sdk-rs2`.
- Store Proton session credentials only through Linux Secret Service/keyring.
- Never store Proton tokens or authenticator secrets in plaintext.

## Current Status

The original construction phases are functionally complete enough that the project has moved from **build-out** to **original-app parity, real-account validation, and polish**.

Implemented baseline:

- Rust workspace split into domain/security/storage/import/sync/app/ui crates.
- Native GPUI app shell with Baryon identity.
- Native encrypted libSQL local storage.
- Secret Service/keyring storage-key flow with explicit fallback consent.
- Password app-lock foundation and locked startup screen.
- Local add/edit/delete/search/list for TOTP and Steam codes.
- Current and next code generation through the shared Rust core.
- Native token-card UI with copy-on-click, next code, countdown donut, issuer logo/fallback, hidden-code mode, boxed/plain digit style, and code-change animation setting.
- Native drag/drop reorder plus context-menu fallback.
- Import/export through the Rust core.
- Encrypted automatic backups with pruning.
- Persisted settings for theme, digit style, hide codes, animate codes, backup directory, and last backup epoch.
- Dark/Light/Automatic theme selector.
- Native Proton SRP login, 2FA, key unlock, session resume, token refresh persistence, and Authenticator sync API client.
- Remote key handling, entry encryption/decryption, sync operation calculation, create/update/delete/reorder, and local disconnect cleanup.
- Flatpak development packaging, desktop metadata, AppStream metadata, icons, and local dev desktop-asset installer.
- GPUI Wayland clipboard patch for mouse-triggered clipboard writes.
- 111 Rust tests currently cover storage/security/import/sync/UI behavior and dependency guards.

The next phase should not rebuild the app from scratch. It should close the remaining differences with the original React/Tauri Proton Authenticator app and validate the real Proton sync path.

## Accepted Baryon Deviations from the Original App

These are deliberate product choices and should not be treated as bugs:

- User-facing identity is **Baryon**, not official Proton Authenticator.
- Baryon is clearly unofficial and must not imply Proton endorsement.
- Ready-state navigation uses a narrow left sidebar with `Tokens` and `Settings` instead of the original settings cog opening a settings modal.
- Proton login is native SRP/2FA/key-unlock in GPUI, not Tauri/WebView/SSO fork.
- Storage is native libSQL + Linux Secret Service, not Dexie/IndexedDB.
- The normal Linux packaging target is Flatpak, not AppImage/`.deb`/`.rpm` yet.
- Support/discover-Proton branding can be reduced or omitted if it would make Baryon look official.

All other original behavior should be matched unless a clean native implementation requires an explicit design decision.

## Current Primary Milestone

**Milestone: Original-app parity and real-world validation.**

Baryon should feel and behave like the original Proton Authenticator Linux app where that makes sense, while keeping the accepted Baryon deviations above.

Completion criteria for this milestone:

1. Manual UI comparison against `docs/ORIGINAL_AUTHENTICATOR_UI_UX.md` and `docs/BARYON_GPUI_UI_PORT_GUIDE.md` is complete.
2. Real `cargo run` testing covers local-only flows, import/export/backups, app lock, theming, drag/drop, and Proton sync.
3. Remaining original-app features listed below are either implemented or explicitly recorded as accepted deviations.
4. `cargo fmt --all -- --check`, `cargo clippy --workspace --locked --all-targets -- -D warnings`, and `cargo test --workspace --locked` pass.
5. Flatpak validation is rerun after code changes that affect packaging, assets, runtime permissions, or release metadata.

## Remaining Differences vs Original React/Tauri App

### P0 — Must close or validate before calling parity complete

#### 1. Real Proton sync validation matrix

The native sync code exists, but it still needs deeper real-account validation.

Test and fix cleanly:

- first login with username/password;
- 2FA login;
- restored Secret Service session;
- key unlock after restored session;
- existing remote Authenticator keys;
- account with no remote Authenticator key;
- remote entries download into an empty local vault;
- local entries upload to remote;
- local edit pushes update;
- local delete pushes delete and clears tombstone;
- remote edit/update pulls locally;
- local reorder pushes remote order;
- reorder while signed out is durably replayed after sync;
- token refresh persists refreshed credentials;
- HTTP 401 retry path refreshes the token once;
- disconnect sync keeps local codes and clears sync metadata safely;
- relinking after disconnect does not resurrect stale tombstones or duplicate entries.

#### 2. Import UX parity

Baryon can import supported formats, but the UI is simpler than the original.

Missing or incomplete:

- original-style provider dropdown grouped by product/provider instead of cycling through low-level variants;
- provider instruction modal before choosing files;
- unsupported Authy and Microsoft entries that explain manual import is required;
- Google Authenticator multi-file QR import; Baryon currently prompts for one file;
- file-picker extension filters per provider;
- password-required retry flow that stays inside the import modal instead of turning into a fatal app error;
- detailed import result UI for imported/skipped entries, not only a short toast.

#### 3. Export and backup modal parity

Baryon exports and backs up data, but the original UX has stricter password confirmation and clearer backup state.

Missing or incomplete:

- export password confirmation field;
- explicit unsafe action equivalent to `Export data without password`;
- backup password confirmation field;
- Settings backup row showing `Last backup: ...` using `lastBackupEpoch`;
- Settings backup row showing the retention copy: only the last 5 daily backups are kept;
- backup on/off toggle behavior;
- disabling automatic backups should clear backup directory, encrypted backup password, and `lastBackupEpoch`;
- separate `Change folder` behavior when backups are already enabled.

#### 4. App lock settings parity

Baryon's password-lock foundation works, but Settings does not yet match the original lock selector workflow.

Missing or incomplete:

- Settings row should show a selector/state for `None` / `Password` rather than only `Set password`;
- disabling password lock should rotate storage back to keyring/fallback as appropriate and clear password verifier data;
- changing an existing app-lock password should be an explicit flow;
- current lock mode should be persisted/displayed like the original `appLock` setting;
- Linux biometrics are not required for current parity because the original Linux implementation did not actually provide a working biometric backend, but the UI should not pretend biometrics exist unless implemented cleanly.

#### 5. Settings support/footer/logs parity

Baryon's Settings has `About Baryon`, but the original Settings footer has more operational links.

Missing or incomplete:

- `How to use` support action;
- `Report an issue` support action;
- `View logs` action;
- app logs directory/open-log integration;
- optional/reduced `Discover Proton` area decision. Because Baryon is unofficial, this should either be intentionally omitted in `docs/DESIGN_DECISIONS.md` or implemented in a way that does not imply endorsement.

#### 6. Fallback storage warning parity

The original Settings screen shows a warning when the storage key is in fallback mode and offers `Secure now`.

Baryon has explicit first-run fallback consent, but still needs:

- a Settings warning row/banner when currently using fallback storage;
- a clean `Secure now` flow to rotate from fallback storage to Secret Service/keyring when keyring later becomes available.

### P1 — Important UI/behavior polish

#### 7. Device sync modal UX parity

The native login flow is intentionally different, but the modal still needs original-style product polish.

Missing or incomplete:

- introductory `Device sync` state explaining end-to-end encrypted sync before showing credentials;
- create-account/open-Proton-account action or a documented omission due unofficial-client status;
- clearer authenticated state and error recovery in the modal;
- validation of all copy against the original security contract: no stored Proton password, no plaintext token fallback, password cleared after use.

#### 8. Keyboard and card accessibility parity

The original item card is a button-like surface. Baryon card interactions are mostly mouse-driven today.

Missing or incomplete:

- token-card focus model;
- `Enter`/`Space` copies the focused token;
- keyboard path to item context actions;
- `Delete` opens delete confirmation for a focused/selected token;
- `Ctrl+,` opens Settings if we keep that shortcut;
- initial search focus behavior should be checked against the original.

#### 9. Error and recovery screen polish

Baryon has a full-screen error panel, but it is still simpler than the original recovery posture.

Missing or incomplete:

- clearer fatal boot/init error screen copy;
- recovery actions where safe: open logs, reset local data, retry initialization;
- avoid treating recoverable import/export/provider errors as fatal whole-app errors.

#### 10. Window/runtime integration parity

Original Tauri window/runtime details not yet matched or reviewed:

- content protection outside debug builds;
- `accept_first_mouse(true)` equivalent, if GPUI exposes it;
- update bar / Linux update instructions equivalent;
- opening external support URLs through native desktop mechanisms;
- screenshot/privacy behavior needs an explicit GPUI feasibility decision.

### P2 — Nice-to-have or explicitly defer

#### 11. Import provider details

- exact original copy for every provider instruction;
- `Need more help?` link;
- multiple provider-specific file selection rules;
- preserving unsupported providers in the UI as disabled/informational choices.

#### 12. Native context menu fidelity

The original uses a Tauri/native OS context menu for item actions. Baryon currently uses an in-app GPUI menu.

This can remain an accepted GPUI-native deviation if documented, but should be checked for:

- no click-through;
- closes on outside click;
- no copy leakage when menu is used;
- keyboard/focus behavior.

#### 13. Update/distribution UX

The original has an update check/update bar. For Baryon's current Radicle/Flatpak development target, this may be deferred, but it needs an explicit release decision.

## Validation Checklist

Run after meaningful implementation changes:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo metadata --locked --format-version=1
```

Run after packaging or asset changes:

```bash
flatpak-builder --force-clean build-dir packaging/flatpak/dev.stalkerg.Baryon.yml
```

Dependency guard:

```bash
grep -R "proton-sdk-rs2" Cargo.toml crates packaging
```

Expected result: no runtime/path dependency on `../proton-sdk-rs2`.

## Manual Test Checklist

### Local vault

- first launch with keyring available;
- first launch with keyring unavailable and explicit fallback consent;
- add TOTP with default settings;
- add TOTP with non-default digits/period/algorithm;
- add Steam code;
- add via `otpauth://` URI;
- edit all entry fields;
- delete with confirmation;
- search by issuer/name;
- hide/show codes;
- plain/boxed digit style;
- animate-code setting;
- drag/drop reorder;
- context-menu reorder fallback;
- app restart preserves entries and settings.

### Import/export/backups

- each supported provider import;
- encrypted Proton Authenticator import;
- encrypted Ente import;
- Proton Pass ZIP import;
- Google QR image import;
- Google multi-QR import once implemented;
- skipped-entry summary;
- manual export without password;
- manual export with password;
- backup enable/configure;
- backup run now;
- backup pruning keeps the latest 5 daily backups;
- backup disable once implemented.

### Security

- no plaintext secrets in logs;
- no plaintext secrets in encrypted storage columns;
- unlock with correct password;
- failed unlock attempts increment;
- destructive reset after maximum failed unlock attempts;
- reset local data clears entries/keys/settings/backup state;
- fallback warning and secure-now rotation once implemented.

### UI parity

- compare Tokens view to original card/grid/empty-state behavior;
- compare Settings sections and row behavior;
- compare Add/Edit modal behavior;
- compare Import/Export/Backup modal behavior;
- verify Dark/Light/Automatic theme;
- verify Light theme inputs and fallback logo badges;
- verify countdown numbers in token donuts;
- verify scrolling is visible/discoverable where content overflows.

### Proton sync

Use the P0 sync validation matrix above.

## Documentation References

- `docs/BUILD_STATE.md` — durable execution log and current state.
- `docs/ORIGINAL_AUTHENTICATOR_UI_UX.md` — factual original React/Tauri observations.
- `docs/BARYON_GPUI_UI_PORT_GUIDE.md` — derived GPUI porting requirements and accepted UI deviations.
- `docs/DESIGN_DECISIONS.md` — explicit Baryon-specific design decisions.
- `docs/RUNNING.md` — run/test/Flatpak instructions.
- `THIRD_PARTY_NOTICES.md` — MIT donor and third-party notices.

## Definition of Done for Parity Milestone

This milestone is complete only when:

- all P0 items are implemented or explicitly accepted as deviations;
- P1 items are either implemented or scheduled with clear reasons;
- real Proton sync validation has been completed from `cargo run`;
- local vault/import/export/backup/app-lock flows pass manual testing;
- docs reflect current behavior, not old construction phases;
- all required validation commands pass;
- no hacks, fake completions, or misleading UI states remain.
