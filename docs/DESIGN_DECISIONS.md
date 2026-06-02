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

## DD-002 — Token Cards Prefer Fast Native Surfaces Over Decorative Effects

- Status: accepted
- Date: 2026-06-02

### Context

The original React/Tauri token card uses a subtle gradient and shadow. In the GPUI port, the same visual treatment on every token card is not essential to the authenticator workflow and can add avoidable per-frame render work, especially because the code list also refreshes countdown indicators.

### Decision

Baryon token cards use a solid native surface with a thin border, compact radius, fixed content rhythm, and a lightweight local countdown indicator. Per-card gradients and shadows are intentionally avoided.

### Consequences

- The cards stay close to the original structure and behavior: issuer/name, countdown, divider, current code, next code, whole-card copy, and right-click item actions.
- The card face is less decorative than the original, but more predictable for native GPUI rendering.
- Countdown refresh should stay at one central once-per-second tick unless a future measured profile proves that a different cadence is needed.

## DD-003 — Token Issuer Logos Use the Original Issuer Catalog

- Status: accepted
- Date: 2026-06-02

### Context

The original React/Tauri app did not store custom per-token icons. Its `OtpLogo` component resolved issuer metadata through the shared issuer mapper and rendered the matched `icon_url`, falling back to a single issuer character.

### Decision

Baryon resolves token-card logos through the Rust `TOTPIssuerMapper` catalog reused from `proton-authenticator`. Catalog matches render the catalog-provided remote `icon_url` through GPUI's native image element and Baryon's GPUI HTTP client.

Missing or failed icons fall back to the original single ASCII issuer initial, or `-`.
Baryon renders that fallback glyph as native GPUI text clipped into small horizontal slices,
with each slice interpolating from the theme accent purple at the top to a muted warm amber at the bottom. This gives the glyph a gradient without relying on SVG text rendering and keeps the logo background solid.

### Consequences

- These are issuer-based service logos, not user-custom per-token icons.
- The logo request is limited to the fixed catalog URL for the matched issuer and does not include token secrets or account names.
- The fallback gradient is limited to the glyph itself; it does not reintroduce per-card gradients or decorative card effects.
- This keeps the GPUI port aligned with the original app without introducing a browser, WebView, Tauri, React, or JS image path.

## DD-004 — App Icon Uses a Three-Quark Baryon Motif

- Status: accepted
- Date: 2026-06-02

### Context

Baryon is an unofficial app name derived from particle physics: a baryon is a hadron made from
three quarks. The app icon should reflect Baryon's own name and identity, not Proton branding.

### Decision

The app icon uses a dark rounded-square native-app shape with three quark nodes connected by a
Y-shaped strong-force flux tube. The colors reuse Baryon's UI palette direction: purple accent,
muted warm amber, soft lavender, and the existing dark background.

### Consequences

- The icon signals "Baryon" through the three-quark structure.
- It does not use Proton marks, Proton colors as a brand signal, or a generic authenticator lock/key metaphor.
- Flatpak packaging installs both the scalable SVG and generated hicolor PNG sizes for desktop compatibility.
- The same icon may appear as a small quiet identity mark in the no-code empty state and in Settings → About Baryon; it should not become a persistent Tokens-screen header.

## DD-005 — Discover Proton Is Omitted From Settings

- Status: accepted
- Date: 2026-06-02

### Context

The original Proton Authenticator Settings screen includes a `Discover Proton` area with product
links. Baryon is an unofficial client and must not look like a Proton-owned product or a marketing
surface endorsed by Proton AG.

### Decision

Baryon does not implement a `Discover Proton` product-promotion section. Settings keeps operational
support actions instead:

- `How to use` opens the Baryon project page/documentation.
- `Report an issue` opens the Baryon Radicle issue tracker.
- `View logs` opens Baryon's native log folder.

The Device sync modal may offer a plain `Create account` action to Proton's account signup page,
because that is directly required for the sync workflow and does not imply Baryon endorsement.

### Consequences

- The Settings information architecture remains close to the original app without adding official
  Proton marketing blocks.
- Baryon's unofficial status remains visible in `About Baryon`.
- Support and logs are focused on this project and on local troubleshooting.
- Issue reporting points directly to the Radicle issue tracker for this project.
