# Proton Authenticator GPUI Build Plan

## License

This project will be licensed under **GPL-3.0-only**.

All new source files should use the SPDX header:

```text
SPDX-License-Identifier: GPL-3.0-only
```

## Goal

Build a fully native Linux Proton Authenticator client using **Rust + GPUI**.

This is not a web wrapper, not a Tauri application, and not a WebView-based desktop shell. The application must be native from the first commit: native Rust application state, native libSQL-backed storage, native Linux keyring integration, native file dialogs, native clipboard integration, and a GPUI interface designed specifically for Linux desktop usage.

Existing Proton Authenticator Rust code should be reused for the security-sensitive and protocol-sensitive parts: TOTP/Steam generation, imports, exports, QR parsing, entry encryption, ordering, and sync operation calculation.

## Product Direction

GPUI is the chosen UI framework for this project. We treat it as the mature, production-grade native UI foundation for the application and will build directly for it.

The architecture should be clean and modular for maintainability, testability, and a strong separation between UI, storage, security, and sync logic. GPUI is the UI direction; we are not designing a fallback UI stack.

## Non-goals

The project must not depend on:

- WebView;
- WebKitGTK;
- Tauri;
- React;
- Redux;
- IndexedDB;
- Dexie;
- browser WebCrypto;
- WASM for the local application core;
- JavaScript or TypeScript runtime code;
- web-style routing or frontend bundling.

The desktop client should feel like a native Rust/Linux application, not a packaged website.

## Repository Layout

Recommended structure:

```text
proton-authenticator-gpui/
  Cargo.toml
  LICENSE
  README.md
  src/
    main.rs
  crates/
    authenticator-domain/       # application models, use-cases, domain errors
    authenticator-storage/      # libSQL, migrations, encrypted repositories
    authenticator-security/     # keyring, app lock, HKDF/AES-GCM helpers
    authenticator-sync/         # Proton Sync client and sync orchestration
    authenticator-ui/           # GPUI windows, views, theme, components
    authenticator-import/       # import/export orchestration around Rust core
  docs/
    PLAN_GPUI.md
```

The initial implementation can start simple inside `src/`, but the target architecture should move toward the crate split above as soon as the first local-only flows are working.

## Existing Code to Reuse

### Core Rust library

Reuse from:

```text
../proton-pass-common/proton-authenticator
```

Important reusable capabilities:

- `AuthenticatorClient`;
- `AuthenticatorEntry`;
- TOTP generation;
- Steam code generation;
- TOTP URI parsing;
- entry creation and update validation;
- entry serialization/deserialization;
- encrypted entry import/export;
- password-protected export/import;
- QR code parsing;
- issuer mapping;
- `calculate_operations_to_perform`;
- `reorder_items`.

This crate should become the core dependency for the native GPUI application.

### Mobile wrapper as API reference

Use this as a design reference, not as a runtime dependency unless needed:

```text
../proton-pass-common/proton-authenticator-mobile
```

It already exposes a native-style API over the shared Rust core and is useful for:

- model naming;
- error mapping;
- importer API design;
- generator API design;
- crypto wrapper design.

### Current Tauri app as behavior reference

Use this as a behavior specification:

```text
../WebClients/applications/authenticator
```

Useful files and concepts:

- `src/lib/db/entities/items.ts` — local item model;
- `src/lib/db/entities/remote-keys.ts` — remote key model;
- `src/lib/storage-key/*` — storage key source model;
- `src/lib/entries/sync.ts` — sync flow;
- `src/store/entries.ts` — add/edit/delete/reorder behavior;
- `src/store/backup.ts` — import/export/backup behavior;
- `src/lib/backup/writer.ts` — backup naming and pruning rules;
- `src/lib/importers/*` — supported import providers;
- `src-tauri/src/storage_key.rs` — Linux keyring behavior through Rust;
- `src-tauri/src/biometrics/linux.rs` — confirms Linux biometrics are currently absent in the Tauri implementation.

Do not copy the web architecture. Extract behavior and reimplement it natively in Rust.

## Native Architecture

```text
GPUI application
  ↓ user actions / app events
Application services
  ↓ use-cases
Domain model
  ↓ repositories / adapters
libSQL | Linux Secret Service | filesystem | network
  ↓
Existing proton-authenticator Rust core
```

Core principles:

- GPUI is the real UI layer, not a host for web content.
- Application state lives in Rust.
- Storage is native libSQL using the local embedded core engine.
- Secrets use Linux keyring/Secret Service when available.
- Filesystem access uses native Rust APIs and native file picker integration.
- Network and sync code must be native Rust.
- All security-sensitive logic must be covered by tests.

## Domain Model

Initial native model:

```rust
pub struct AuthenticatorItem {
    pub id: String,
    pub entry_type: EntryType,
    pub issuer: String,
    pub name: String,
    pub note: String,
    pub order: f64,
    pub period: u16,
    pub secret: String,
    pub uri: String,
    pub sync_metadata: Option<ItemSyncMetadata>,
}

pub enum EntryType {
    Totp,
    Steam,
}

pub struct ItemSyncMetadata {
    pub entry_id: String,
    pub revision: u32,
    pub key_id: String,
    pub modify_time: i64,
    pub state: LocalEntryState,
}

pub enum LocalEntryState {
    Synced,
    PendingSync,
    PendingToDelete,
}
```

Mapping between `AuthenticatorItem` and `proton_authenticator::AuthenticatorEntry` must be isolated in a domain adapter module.

## Local Storage

Use `libsql` instead of IndexedDB or direct `rusqlite` usage. The storage dependency should be:

```toml
libsql = { version = "0.9", default-features = false, features = ["core"] }
```

At this stage, use libSQL as an embedded local database engine. Do not add remote database features unless a future milestone explicitly needs them.

Recommended minimum schema:

```sql
CREATE TABLE items (
  id TEXT PRIMARY KEY NOT NULL,
  issuer TEXT NOT NULL,
  name TEXT NOT NULL,
  order_index REAL NOT NULL,
  encrypted_data BLOB NOT NULL
);

CREATE TABLE remote_keys (
  id TEXT PRIMARY KEY NOT NULL,
  user_key_id TEXT NOT NULL,
  encrypted_data BLOB NOT NULL
);

CREATE TABLE storage_key_ref (
  id TEXT PRIMARY KEY NOT NULL,
  source INTEGER NOT NULL,
  adapter_key_id TEXT,
  salt BLOB NOT NULL,
  unsafe_key BLOB
);

CREATE TABLE settings (
  key TEXT PRIMARY KEY NOT NULL,
  value TEXT NOT NULL
);

CREATE TABLE backup_state (
  key TEXT PRIMARY KEY NOT NULL,
  value TEXT NOT NULL
);
```

Keep searchable and sortable metadata in clear text:

- `id`;
- `issuer`;
- `name`;
- `order_index`.

Encrypt sensitive data:

- secret;
- URI;
- note;
- period;
- entry type if desired;
- sync metadata;
- remote key bytes;
- backup password.

Use AES-256-GCM with domain separation tags:

```text
authenticator;item
authenticator;remote-key
authenticator;backup-password
authenticator;offline-verifier
```

## libSQL Migrations

Implement explicit numbered migrations from the beginning.

Suggested approach:

```text
migrations/
  0001_initial.sql
  0002_backup_state.sql
  0003_sync_metadata_indexes.sql
```

Migration rules:

- every migration is idempotent at the application level;
- failed migrations must not destroy user data;
- create a recoverable backup before destructive migrations;
- test upgrades with real temporary libSQL databases.

## Storage Key Design

Support the same conceptual sources as the existing app:

```rust
pub enum StorageKeySource {
    Keyring,
    Password,
    Fallback,
}
```

### Keyring mode

Use the Rust `keyring` crate first.

Linux backend should use Secret Service where available.

Service names:

```text
com.proton.authenticator.gpui.dev
com.proton.authenticator.gpui
```

Key IDs:

```text
adapter::keyring::<uuid>
```

### Password mode

Use app password derived key material for the storage key source.

Requirements:

- Argon2id;
- random salt;
- encrypted offline verifier;
- no plaintext password persistence;
- memory clearing where practical.

### Fallback mode

Fallback mode stores key material locally and is less secure. It should only be used when keyring access is unavailable and the user explicitly accepts the warning.

Fallback mode must still encrypt the database. The risk is key storage, not plaintext local data.

## Key Rotation

Key rotation is required for:

- switching from fallback to keyring;
- enabling password lock;
- disabling password lock;
- recovering from missing keyring entries;
- future migration scenarios.

Rotation algorithm:

1. Load and decrypt all encrypted records with current key.
2. Generate or resolve the new storage key source.
3. Start a libSQL transaction.
4. Clear encrypted tables.
5. Store new `storage_key_ref`.
6. Re-encrypt all records with new key.
7. Commit transaction.
8. Roll back on any error.

## App Lock

MVP lock modes:

- `None`;
- `Password`.

Later lock modes:

- `Biometrics`, using Linux `fprintd` over D-Bus when available.

Password lock behavior:

- Argon2id password derivation;
- encrypted offline verifier;
- configurable maximum failed attempts;
- destructive local reset after too many failures, matching the current app's security posture;
- clear error messages before destructive reset.

## GPUI Application Model

The GPUI application should be organized around native windows, views, actions, and state subscriptions.

Suggested high-level state:

```rust
pub enum AppStatus {
    Launching,
    Locked,
    Ready,
    Syncing,
    Error(AppError),
}

pub struct AppState {
    pub status: AppStatus,
    pub settings: Settings,
    pub auth: AuthState,
    pub items: Vec<AuthenticatorItemViewModel>,
    pub search_query: String,
}
```

Use application services to mutate state. GPUI views should dispatch typed commands rather than directly editing storage.

## GPUI Screens

### 1. Launch screen

- initialize logging;
- initialize storage;
- resolve storage key;
- open database;
- load settings;
- decide locked vs ready state.

### 2. Unlock screen

- password field;
- failed attempt warning;
- unlock action;
- reset/recovery entry point.

### 3. Main window

- native GPUI layout;
- search input;
- add button;
- settings button;
- item grid/list;
- sync status indicator;
- update/notification area if needed.

### 4. Item card

Each card should show:

- issuer;
- account/name;
- current code;
- next code;
- countdown ring;
- sync pending state;
- copy-on-click behavior;
- context actions: edit/delete.

### 5. Add/edit modal

Fields:

- title/name;
- secret;
- issuer;
- type: TOTP/Steam;
- digits;
- period;
- algorithm;
- note.

Validation must use the existing Rust core where possible.

### 6. Settings screen

Sections:

- Security;
- App lock;
- Storage key status;
- Sync;
- Backups;
- Appearance;
- Import/export;
- Support/logs.

### 7. Import/export dialogs

- provider picker;
- file picker;
- password prompt for encrypted imports;
- import result summary;
- skipped item summary;
- export with optional password.

### 8. Error/recovery screen

- database migration failure;
- missing storage key;
- corrupted local data;
- keyring unavailable;
- reset local app data;
- export recoverable backup where possible.

## TOTP Ticker

Do not create a timer per item card.

Use one central `OtpTicker` service:

- tracks current Unix time;
- emits period boundary events;
- recalculates codes only when needed;
- requests GPUI repaint for countdown visuals;
- supports hidden code mode without skipping generation.

Suggested timing:

- code generation check every 250-500 ms;
- visual countdown repaint can be smoother if GPUI rendering cost is acceptable;
- avoid expensive recomputation for large item lists.

## Clipboard

Clicking a code card should copy the current code to clipboard.

Requirements:

- native clipboard integration;
- temporary success notification;
- no logging of copied code;
- no clipboard write if app is locked;
- optional setting to auto-clear clipboard later.

## Search

Search should work locally over clear-text fields:

- issuer;
- name/account label.

Do not decrypt all records just to search.

Future improvement:

- fuzzy search;
- keyboard navigation;
- command palette.

## Import Support

Use existing Rust parser functionality.

Supported providers:

- 2FAS;
- Aegis JSON/TXT;
- Bitwarden CSV/JSON;
- Ente TXT/encrypted;
- Google Authenticator QR/migration URI;
- LastPass JSON;
- Proton Authenticator JSON;
- Proton Authenticator encrypted JSON;
- Proton Pass ZIP.

Unsupported providers should be visible but disabled if we want parity with current UX:

- Authy;
- Microsoft Authenticator.

## Export and Backups

Manual export:

- Proton Authenticator JSON;
- optional password encryption;
- native save dialog.

Automatic backup:

- encrypted only;
- user-selected backup directory;
- default filename:

```text
Proton Authenticator_export_YYYY-MM-DD.json
```

Backup retention:

- keep last 5 daily automatic backups;
- ignore unrelated files;
- avoid symlink traversal;
- backup directory should be inside the user's home directory unless a later security review expands this.

## Proton Sync

Sync should be built after local-only security and storage are solid.

Port the behavior of the existing Tauri/web app into native Rust.

Required API operations:

```text
GET    authenticator/v1/key
POST   authenticator/v1/key
GET    authenticator/v1/entry
POST   authenticator/v1/entry/bulk
PUT    authenticator/v1/entry/bulk
DELETE authenticator/v1/entry/bulk
PUT    authenticator/v1/entry/{entry_id}/order
```

Native sync responsibilities:

- authenticate Proton session;
- decrypt user keys;
- fetch remote authenticator keys;
- create remote authenticator key if missing;
- encrypt/decrypt remote entries with `proton-authenticator` core;
- calculate local/remote operations;
- apply local upserts/deletes;
- push creates/updates/deletes;
- persist local order changes made while offline or signed out and replay the remote order when
  Proton Sync is available again;
- preserve revisions and modify times;
- recover gracefully from partial sync failures.

Chosen implementation direction:

- use the in-workspace `crates/proton-auth-native` native SRP/session implementation transplanted from the MIT-licensed `proton-sdk-rs2` donor commit with notices preserved;
- treat the browserless `proton-auth-native` flow as the canonical Linux desktop login path:
  SRP, 2FA, key-salt/data-password handling, session resume, and token refresh all stay in
  native Rust;
- keep the login UI fully native in GPUI;
- do not use an embedded browser, external browser, OAuth WebView, Tauri login window, or manual token entry;
- persist Proton session credentials only through Linux Secret Service/keyring;
- never fall back to plaintext session-token storage;
- subscribe to token refresh events and update the keyring credentials immediately;
- implement the Authenticator-specific sync API client natively on top of the restored `ProtonAPISession`;
- when Proton Sync is disconnected, clear local sync metadata and remove pending synced-delete
  tombstones so the local vault stays valid for offline use and can safely relink later.

## Native Login Direction

Avoid embedding a web login view in the application.

Chosen direction:

- native SRP login using `proton-auth-native`;
- no browser is required for the normal Proton Authenticator desktop flow because
  `proton-auth-native` provides the native session machinery we need inside this workspace;
- username/password form rendered in GPUI;
- native 2FA prompt rendered in GPUI when required;
- data-password/key-salt handling through `proton-auth-native`;
- session resume and token refresh through `proton-auth-native`;
- Secret Service/keyring persistence for `StoredCredentials`;
- no plaintext token fallback.

## Issuer Icons

Use the existing issuer mapper from Rust core for domain/icon URL mapping.

Icon strategy:

1. MVP: generated initials or local symbolic icons.
2. Later: optional favicon download/cache.

Icon cache requirements:

- no secret leakage in URLs;
- cache by issuer/domain only;
- size limit;
- offline fallback;
- no blocking UI on icon fetch.

## Appearance

Design native GPUI components from the beginning.

Initial theme:

- Proton-like palette;
- light/dark mode;
- system theme detection if available;
- high-contrast-ready color choices;
- readable monospace code rendering;
- compact and spacious layout options later.

Avoid web CSS mental models. Build reusable GPUI components:

- `OtpCard`;
- `CountdownRing`;
- `SearchBar`;
- `SettingsRow`;
- `Modal`;
- `Toast`;
- `ProviderPicker`;
- `SecureTextInput`.

## Keyboard UX

Baseline shortcuts:

```text
Ctrl+N        Add new code
Ctrl+F        Focus search
Ctrl+,        Open settings
Escape        Close modal / clear focus
Enter         Activate selected item
Delete        Delete selected item after confirmation
Ctrl+E        Export
Ctrl+I        Import
```

Later:

- command palette;
- keyboard reordering;
- full list navigation.

## Linux Integration

Native Linux integrations to implement:

- Secret Service keyring;
- clipboard;
- file picker;
- open logs folder;
- desktop file metadata;
- Flatpak packaging;
- optional fprintd biometrics;
- system theme detection where practical.

Do not depend on WebKitGTK or browser storage for any Linux integration.

## Packaging and Run Targets

Supported targets at this stage:

- `cargo run` for local development;
- Flatpak for packaged Linux distribution.

Do not spend time on AppImage, `.deb`, or `.rpm` packaging right now. Those targets are intentionally out of scope for the current stage.

Flatpak packaging requirements:

- include GPL-3.0-only project license metadata;
- include desktop entry;
- include app icon;
- declare Secret Service/D-Bus expectations;
- document GPUI graphics/runtime requirements and Flatpak SDK extensions;
- keep sandbox permissions minimal and explicit;
- make filesystem access user-driven through native portals where possible.

## Testing Strategy

### Unit tests

- TOTP model mapping;
- item encryption/decryption;
- remote key encryption/decryption;
- storage key derivation;
- password verifier;
- backup filename sorting/pruning;
- import provider dispatch;
- sync operation mapping.

### Integration tests

- libSQL migrations;
- key rotation;
- import/export round trips;
- encrypted export round trips;
- local add/edit/delete/reorder flows;
- sync operation application with fake remote API.

### Security tests

- no plaintext secret in libSQL encrypted columns;
- no secret in logs;
- failed unlock attempt behavior;
- fallback key warning path;
- corrupted storage key behavior;
- migration rollback behavior.

## Roadmap

### Phase 0 — Native skeleton

- GPUI window boots.
- GPL-3.0-only license committed.
- Logging initialized.
- Basic app state model.
- Basic native theme.
- Workspace structure prepared.

### Phase 1 — Local-only authenticator

- libSQL repository.
- Secret Service/keyring storage key.
- Add TOTP entry.
- Add Steam entry.
- List entries.
- Generate current and next codes.
- Copy code to clipboard.
- Search.
- Delete entry.
- Edit entry.

### Phase 2 — Security parity

- Encrypted local storage.
- Password app lock.
- Key rotation.
- Reset/recovery flow.
- Fallback storage key warning.
- No plaintext secret leakage in logs/storage.

### Phase 3 — Import/export/backups

- Manual import.
- Manual export.
- Password-protected export.
- Encrypted automatic backup.
- Backup pruning.
- Import result summary UI.

### Phase 4 — GPUI UX completion

- Polished card grid/list.
- Countdown ring.
- Settings screen.
- Modal system.
- Toast notifications.
- Keyboard shortcuts.
- Reorder support.
- Issuer icons or initials.

### Phase 5 — Proton Sync

- Native Proton auth/session.
- Remote key fetch/store.
- Entry sync.
- Conflict resolution.
- Offline queue.
- Sync status UI.

### Phase 6 — Flatpak packaging

- Flatpak manifest.
- Desktop entry.
- Icons.
- AppStream metadata.
- Portal-based file access.
- Minimal sandbox permissions.
- Documentation for `cargo run` and Flatpak usage.

## MVP Acceptance Criteria

The first serious MVP is accepted when:

- the app is a native GPUI application with no WebView;
- the app can add, edit, delete, search, and list TOTP/Steam codes;
- generated codes match the existing Proton Authenticator Rust core;
- local data is encrypted at rest;
- the storage key is stored through Linux Secret Service when available;
- import/export is compatible with current Proton Authenticator exports;
- manual encrypted export works;
- no secret is logged;
- the project is GPL-3.0-only;
- core storage/security paths have tests.

## Immediate Next Steps

1. Add GPUI dependency and create the first native window.
2. Add GPL-3.0-only license file and Cargo metadata.
3. Add path dependency to `../proton-pass-common/proton-authenticator`.
4. Build a minimal `AuthenticatorClient` wrapper.
5. Render a hardcoded test TOTP card in GPUI.
6. Add libSQL storage crate.
7. Add keyring storage key service.
8. Replace hardcoded card with real encrypted local item storage.
