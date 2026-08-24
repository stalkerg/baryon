# Code Quality Plan

This document records the agreed code-quality work for Baryon. The order is intentional:
correctness and secret safety come before structural cleanup, and structural cleanup comes before
cosmetic refactoring.

The governing rules are KISS, YAGNI, and DRY. Changes should be incremental, covered by regression
tests, and must not introduce a generic framework where a small explicit type or function is enough.

## Current assessment

The workspace boundaries (`domain`, `security`, `storage`, `import`, `sync`, `app`, and `ui`) are
useful and should be preserved. The lower layers are generally typed and testable. Most accumulated
complexity is in UI orchestration, especially `authenticator-ui/src/app.rs`.

Existing strengths that must not regress:

- native Rust and GPUI only;
- reuse of the Proton Authenticator core rather than duplicated OTP/import/export logic;
- centralized encryption and storage-key handling;
- redaction and zeroization of secrets;
- transactional SQLite mutations where data consistency requires them;
- meaningful unit and integration tests for security, storage, import, and sync behavior.

## Phase 0 — correctness and secret safety

### Proton session refresh

- [x] Propagate token-refresh failures instead of returning rejected tokens.
- [x] Distinguish an invalid/expired refresh token from network and server failures with typed errors.
- [x] Forget persisted Proton credentials only after a confirmed terminal authentication failure.
- [x] Add regression tests for successful refresh, invalid refresh token, network failure, and 5xx.
- [x] Simplify refresh synchronization and remove unused refresh APIs/state where possible.

### SQLite and secret-store consistency

- [x] Remove the previous keyring secret after a successful transition to password storage.
- [x] Remove newly created keyring secrets when the corresponding SQLite write fails.
- [x] Do not delete the only usable key before a destructive SQLite transaction commits.
- [x] Make replacement of `storage_key_ref` atomic.
- [x] Add failure-injection tests for first-run creation, password locking, biometric enablement, and
      local reset.

Exit criteria:

- transient Proton failures never erase a resumable session;
- terminal refresh-token rejection is reported as reauthentication-required;
- failed cross-store operations do not leave live data unreadable;
- known orphan-secret paths are covered by tests.

Phase 0 was completed on 2026-08-24. The same change removed all explicit
`#[allow(dead_code)]` annotations in owned code and the unused APIs directly associated with them;
the broader public-API and dependency audit remains in Phase 3.

## Phase 1 — UI state and orchestration

- [x] Add GPUI regression tests for add-token and delete-confirmation flows before restructuring.
- [x] Split `RootView` behavior into focused feature modules without changing visual behavior.
- [x] Group related state into small explicit structures such as `ProtonUiState`, `ImportUiState`,
      `SecurityUiState`, and `BackupUiState`.
- [x] Replace independent modal booleans with one explicit active-modal state if only one modal may
      be visible.
- [x] Remove duplicate sources of truth such as `AppStatus::Syncing` versus
      `proton_sync_in_progress`.
- [x] Move Argon2, import/export, backup, and other heavy work off the GPUI event thread.
- [x] Keep `RootView` responsible for rendering and interaction; move orchestration to the app layer.

Exit criteria:

- UI state cannot represent known invalid modal or Proton-session combinations;
- feature flows can be read without navigating one monolithic implementation;
- long-running work does not block the GPUI event thread;
- current user-visible behavior is protected by regression tests.

Phase 1 was completed on 2026-08-24. Add-token, import, export, backup, security, and Proton flows
now live in focused feature modules. Their related UI state is grouped, all custom modal windows
share one explicit `ModalState`, and authenticated versus pending-two-factor Proton sessions are
mutually exclusive in `ProtonSessionState`. `AppStatus::Syncing` was removed in favor of the single
Proton progress state. Password KDFs, imports, exports, backups, QR image decoding, local resets,
storage-key rotations, and biometric secret operations now run outside the GPUI event thread;
conflicting storage operations are serialized explicitly. The UI remains responsible for rendering,
input, and task completion while storage, security, import/export, backup, and sync behavior remains
in the existing application services.

## Phase 2 — typed boundaries and DRY cleanup

- [x] Preserve typed Proton/import/camera errors until the localization boundary.
- [x] Remove UI decisions based on matching English error strings or serialized JSON fragments.
- [x] Centralize Proton HTTP error-body reading, redaction, truncation, and classification.
- [x] Centralize authenticator URI recognition.
- [x] Consolidate duplicate add/update/form payload knowledge into one simple item draft type where
      that makes call sites clearer.
- [x] Split sync planning from remote execution and local application so the plan is directly
      testable.

Exit criteria:

- changing an error message does not change application behavior;
- security-sensitive redaction logic has one implementation;
- duplicated domain-field mappings and URI rules have one source of truth;
- sync decision logic is testable without a network session.

Phase 2 was completed on 2026-08-24. Import password failures, camera statuses/errors, Proton session
failures, and Proton key-unlock categories now remain typed through the localization boundary.
Proton HTTP error bodies have one redaction, truncation, and response-code classification path; the
UI no longer classifies failures from English text or serialized JSON fragments. Authenticator URI
scheme recognition is shared by domain conversion, imports, add-token flows, image scanning, and
live camera scanning. Add, edit, URI review, and service mutation paths now share the domain
`ItemDraft`; its debug output redacts the secret. Proton sync now builds a pure, directly tested plan
before any network mutation, then executes remote work and applies local changes in explicit
separate steps. The plan covers remote creates, updates, local upserts, tombstone cleanup, duplicate
remote deletion, and ordering.

## Phase 3 — YAGNI and dependency cleanup

- [x] Remove unused APIs and `#[allow(dead_code)]` annotations.
- [x] Remove the one-implementation repository trait unless a real substitution point exists.
- [x] Remove unused direct dependencies and move test-only dependencies to `dev-dependencies`.
- [x] Use workspace package metadata and the Cargo package version instead of repeated or hardcoded
      versions.
- [x] Split the Linux camera implementation mechanically into focused files and document unsafe
      invariants; do not introduce a camera framework.

The custom secure `TextInput` remains justified until the upstream component prevents copying real
masked text. Explicit storage/settings SQL should remain explicit rather than becoming a generic
table abstraction.

Exit criteria:

- no unexplained dead-code allowances remain;
- every public abstraction has a current concrete use;
- no known unused direct dependencies remain;
- unsafe camera blocks state their safety invariants and cleanup is panic-safe where practical.

Phase 3 was completed on 2026-08-24. Owned crate modules now expose only their intentional root
API, the last unused `TextInput` method was deleted, and owned code has no `#[allow(dead_code)]`
annotations. The unused repository trait was replaced by direct `LibsqlItemRepository` methods.
Direct dependencies were checked with Rust's `unused_crate_dependencies` lint; unused entries were
removed and storage's test-only Tokio dependency moved to `dev-dependencies`. Package version,
edition, and GPL license metadata now come from `[workspace.package]` (the derived Proton auth crate
keeps its MIT license). Linux camera code is split into orchestration, portal/PipeWire, V4L2, and
frame-conversion modules without a new framework. The fd-backed PipeWire mapping now owns its
mapping through an RAII guard, documents each unsafe invariant, and unmaps even if frame processing
unwinds.

## Validation required for every phase

Run at minimum:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Every bug fix must include a regression test. If a clean test requires extracting pure logic, prefer
that small extraction over mocks or a broad new abstraction.
