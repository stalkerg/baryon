# Build State

SPDX-License-Identifier: GPL-3.0-only

This file is the durable execution log for the native GPUI Proton Authenticator build. Before starting each phase or major stage, reread this file and update it with the current state, next action, and completed work.

## Current Stage

- Stage: Phase 0 — Native skeleton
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

## Next Actions

1. Prepare the Rust workspace structure from the plan.
2. Add the core path dependency to `../proton-pass-common/proton-authenticator`.
3. Implement Phase 0 native skeleton: GPUI boot window, logging, app state model, base theme.
4. Add domain/security/storage crates so Phase 1 can start cleanly.

## Open Decisions / Blockers

- Proton Sync native authentication/session design is an explicit future product/security decision. Do not invent a hacky login or WebView flow.
