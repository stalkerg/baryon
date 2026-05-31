# Build State

SPDX-License-Identifier: GPL-3.0-only

This file is the durable execution log for the native GPUI Proton Authenticator build. Before starting each phase or major stage, reread this file and update it with the current state, next action, and completed work.

## Current Stage

- Stage: Phase 1 — Local-only authenticator
- Status: in progress
- Last updated: 2026-06-01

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
- Verified with `cargo fmt --all` and `cargo test --workspace`.

## Test Coverage Snapshot

- 26 Rust unit/integration-style tests currently pass across domain/security/storage/import/sync crates.
- Covered areas include domain entry round trips, TOTP generation, debug redaction, AES-GCM failure paths, password verifier success/failure, libSQL migrations, encrypted storage, search over clear metadata, key rotation, Proton export round trips, encrypted export round trips, backup pruning, and local pending sync operation mapping.

## Next Actions

1. Continue Phase 1: wire the app runtime to real local libSQL storage instead of the sample card.
2. Add local application service methods for add/edit/delete/search/list and code refresh.
3. Add central TOTP ticker service; do not create timers per item card.
4. Add native clipboard copy through GPUI; never log copied codes.
5. Expand GPUI from static skeleton to local-only add/edit/delete/search flows.
6. Continue Phase 2 after local flows are working: app lock UI, explicit fallback warning flow, reset/recovery flow.

## Open Decisions / Blockers

- Proton Sync native authentication/session design is an explicit future product/security decision. Do not invent a hacky login or WebView flow.
