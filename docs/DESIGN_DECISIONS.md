# Baryon Design Decisions

SPDX-License-Identifier: GPL-3.0-only

This file records deliberate Baryon UI/UX decisions that differ from the original React/Tauri Authenticator app. The original app remains the behavior and visual reference for all details not explicitly overridden here.

## DD-001 — Ready Screen Uses a Left Sidebar for Primary Navigation

- Status: accepted
- Date: 2026-06-02

### Context

The original desktop app opens Settings as a modal over the token list. In the native GPUI port, that made the normal `800x600` Linux window feel cramped: the centered modal left inactive space around it while its own content needed internal scrolling.

### Decision

Baryon uses a permanent, narrow left sidebar in the ready state with exactly two primary navigation buttons:

1. `Tokens` — the authenticator code list and original-style navbar.
2. `Settings` — the full settings surface.

The Settings surface is no longer a modal. It occupies the main content area to the right of the sidebar and uses the same compact section/row structure observed in the original app.

### Consequences

- The ready-state shell is:

  ```text
  main
  ├── left sidebar
  │   ├── Tokens
  │   └── Settings
  └── active content
      ├── Tokens page: Add + Search + sync status, then grid/empty state
      └── Settings page: compact settings sections and rows
  ```

- Add/edit/delete/reset remain modal flows.
- Device sync, import, export, app-lock, and backup configuration may still open focused modal flows from Settings.
- The left sidebar is Baryon's accepted native deviation from the original app.
- All other UI details should continue to follow the original app as closely as possible:
  - live bounded search;
  - centered empty state;
  - grid-based token cards;
  - compact row-based settings;
  - no debug/dashboard panels on the default Tokens page;
  - no web, Tauri, WebView, React, or browser UI.

