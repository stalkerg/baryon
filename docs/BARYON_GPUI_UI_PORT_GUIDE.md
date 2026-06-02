# Baryon GPUI UI Port Guide

SPDX-License-Identifier: GPL-3.0-only

This document contains Baryon's derived native GPUI porting decisions based on the factual original-app observations in `docs/ORIGINAL_AUTHENTICATOR_UI_UX.md` and the project constraints in `AGENTS.md`.

The original React/Tauri code is behavior and UX reference only. Baryon remains native Rust + GPUI: no WebView, Tauri compatibility layer, React, JS runtime, Dexie/IndexedDB, or browser login flow.

Deliberate Baryon-specific deviations are recorded in `docs/DESIGN_DECISIONS.md`.

## Product Shape

Baryon is an authenticator code viewer first.

The default ready screen must not look like a settings panel, debug surface, admin dashboard, or feature showcase. Advanced operations belong behind modals, menus, or settings rows.

Primary screen hierarchy:

1. Boot/auth guard decides between loader, unlock, error, or ready app.
2. Ready app shows a narrow left sidebar with two primary destinations:
   - `Tokens`;
   - `Settings`.
3. Tokens destination shows only:
   - top navbar;
   - item grid or empty state;
   - transient notifications/update affordance if needed.
4. Settings destination shows compact row-based settings in the main content area.
5. Add/edit/import/export/delete/password prompts are modal flows.
6. Item management actions are secondary interactions, not visible controls on every card.

## Identity and Allowed Deviations

Baryon is unofficial and must not imply Proton endorsement.

Accepted deviations from the original:

- user-facing identity is Baryon, not the official Proton Authenticator app;
- ready-state navigation uses a narrow left sidebar with `Tokens` and `Settings`, so Settings is a full content destination instead of a modal;
- login uses native SRP/2FA through `proton-auth-native`, not Tauri WebView/SSO;
- storage uses native libSQL and Linux Secret Service, not Dexie/IndexedDB;
- support/discover-Proton links may be omitted or reduced to avoid branding/trademark ambiguity.

Not accepted deviations:

- debug/control-center home screen;
- inline settings/sync/security/backup panels on the Tokens screen;
- always-visible per-card management buttons;
- search requiring a separate Search button;
- giant settings modal with a permanently embedded login form;
- app title/header occupying the ready screen above the navbar.

## Global Shell

Target behavior:

- initial window: 800x600;
- minimum window: 420x480;
- ready screen starts with the two-button left sidebar and the selected content area;
- no Baryon hero/header on the normal ready screen;
- no permanent status badge/header;
- transient notifications are overlays/toasts, not content rows.

## Left Sidebar

Target layout:

```text
┌──────────┬────────────────────────────────────────────┐
│ Tokens   │ active Tokens or Settings content          │
│ Settings │                                            │
└──────────┴────────────────────────────────────────────┘
```

Requirements:

- exactly two primary navigation buttons: `Tokens` and `Settings`;
- sidebar is narrow, permanent in the ready state, and does not become a decorative rail;
- selected destination is visually clear;
- Tokens content keeps the original navbar/grid/empty-state details;
- Settings content keeps the original compact section/row details but uses the main content area instead of a modal;
- fatal error, locked, and fallback-consent screens remain separate guarded screens, not sidebar destinations.

## Scrolling Strategy

Match the original scroll model rather than using a generic document scroll.

Home screen:

- The root ready screen should be viewport-bound.
- The left sidebar should stay fixed.
- On the Tokens destination, the navbar should stay at the top of the content area.
- With entries, the item grid area is the primary scroll container.
- With no entries, the empty state should center in the remaining space and normally not need scrolling.
- A tiny window may scroll only as a safety fallback; it should not define the normal 800x600 layout.

Settings screen:

- The Settings destination uses the main content area, not a centered modal.
- Settings content can scroll inside the active content area if the window is too small.
- Content must never be silently clipped.

Modals:

- Long modals need an internal scroll area.
- The modal overlay may scroll as a last-resort fallback for very small windows.
- Content must never be silently clipped.

Scrollbar visibility:

- The original uses thin custom web scrollbars whose thumbs can be hidden until hover/focus.
- GPUI `overflow_y_scroll()` enables scrolling but does not by itself create a Proton-like visible custom scrollbar thumb.
- If a Baryon area can overflow in normal use, it should either:
  - fit without scroll at 800x600;
  - show an explicit thin native scroll indicator/scroll shadow; or
  - reserve/draw a clear scrollbar using GPUI primitives.
- Do not leave important content reachable only by invisible scrolling unless that exactly matches a deliberate original interaction and is still discoverable.

## Navbar

Target layout:

```text
[ Add ] [ Search input ] [sync loading/status affordance, if needed]
```

Requirements:

- no title in the navbar;
- Add opens the add-code modal;
- search filters live as the user types;
- search width is bounded and pill-like, not stretched across the full desktop window;
- clear affordance appears only when search has text;
- optional sync status remains compact;
- Settings navigation lives in the left sidebar, so the Tokens navbar has no separate settings cog;
- `Ctrl+F` focuses search.

## Empty State

Requirements:

- centered in remaining space under the navbar;
- no storage/debug messages;
- no feature showcase panels;
- no scrollbars in a normal 800x600 empty state;
- no-code empty state may show the small Baryon app icon as a quiet identity mark;
- primary action: create/add code;
- secondary action: import;
- search-empty mode says no entries matched the query and should not become a brand/hero panel.

## Items Grid

Requirements:

- responsive/wrapping grid approximating original breakpoints;
- card height around 130px;
- gap around 12px;
- grid is the normal item-list scroll container;
- no long form-like vertical list unless the window is narrow;
- pending-delete tombstones are hidden;
- current search is preserved after add/edit/delete/reorder reloads.

Drag/drop reorder is implemented on token cards with the existing context-menu move actions retained as a compact fallback.

## Item Card

Requirements:

- whole card copies the current code;
- card itself is the copy target, not only the code text;
- context menu or compact overflow menu contains Edit/Delete/Reorder;
- no always-visible `Edit`, `Move up`, `Move down`, or `Delete` buttons on every card;
- current code and next code have the same visual hierarchy as the original;
- countdown is compact and card-local;
- issuer logos use the same Rust issuer-mapper catalog as the original WASM service and may load the catalog-provided remote `icon_url`;
- if no issuer logo is available or the image load fails, the fallback is the original single-character issuer fallback, not a custom per-token icon;
- unsynced items show a small logo-corner sync indicator when device sync is enabled;
- search highlighting appears in issuer/account text;
- hidden-code and digit-style settings are respected when implemented.

## Add/Edit Modal

Requirements:

- add/edit are modal overlays, not inline panels;
- titles are `New code`/`Add code` and `Edit code`;
- footer-style actions: Cancel and Save;
- validation errors stay inside the modal;
- the form does not permanently disturb the home layout.

## Delete and Reset Confirmations

Requirements:

- destructive actions are modal confirmations;
- danger styling appears only on destructive confirm controls;
- copy should be user-facing and not expose internal sync/tombstone details.

## Settings Destination

Settings must be compact and row-based. It is a main ready-state destination selected from the left sidebar, not a centered modal.

Section order:

```text
Settings
├── Security
│   ├── Sync between devices
│   ├── App lock
│   └── Hide codes
├── Backups
│   ├── Automatic backups
│   └── Backup folder, only when configured
├── Appearance
│   ├── Theme
│   ├── Digit style
│   └── Animate code change
├── Manage your data
│   ├── Import
│   └── Export
├── About Baryon
└── Support/footer status, optional/reduced for Baryon
```

Requirements:

- Rows use label/detail on the left and control/action on the right.
- Proton login form is not permanently embedded in Settings.
- `Sync between devices` uses an original-style right-side toggle: off opens the Device Sync modal, on disables sync.
- Settings should use the available content area well at 800x600 and scroll inside that area if content is longer.
- Unimplemented settings must not be faked as persistent.

## Device Sync Modal

Baryon intentionally differs from the original implementation path, but should keep the original product flow shape.

Requirements:

- turning the Settings sync toggle on opens a separate `Device sync` modal;
- native username/password/2FA/key-unlock controls live in that modal;
- after successful sign-in, close the sync modal and update the Settings row toggle/detail state;
- retryable 2FA failures keep the pending login session;
- disabling sync follows the original logout contract as closely as native Rust allows: best-effort final sync, best-effort remote session revoke, local sync metadata removal, local remote-key/pending-order cleanup, and Secret Service session deletion;
- no browser, WebView, Tauri SSO fork, manual token entry, or plaintext token fallback.

## Import/Export

Requirements:

- main empty state may include Import as a convenience shortcut;
- full import/export controls belong in Settings → Manage your data;
- provider selection is compact/dropdown-like;
- password-protected import/export fields are modal-local;
- automatic backup configuration belongs in Settings → Backups.

## Lock and Error Screens

Requirements:

- locked screen is separate from ready app;
- no code list/settings controls are active in the locked UI;
- failed attempts and destructive reset warnings are clear;
- fatal boot/storage/crypto errors replace main content;
- recoverable action errors use toasts or inline modal errors.

## Notifications

Requirements:

- normal startup has no notification;
- action results are transient overlays/toasts;
- modal errors stay near the relevant controls;
- long-running sync/update state can use small navbar/status affordances.

## Implementation Checklist

Home:

- [ ] 800x600 launch matches original app shape.
- [ ] Left sidebar has exactly Tokens and Settings primary navigation.
- [ ] Tokens navbar is the first visible element in the active Tokens content.
- [ ] Navbar has Add, search, and optional sync status.
- [ ] Search is live and bounded in width.
- [ ] No title/header/debug notification on empty ready screen.
- [ ] Empty state is centered and compact.
- [ ] The root does not feel like a generic scrolling settings page.

Items:

- [ ] Cards are grid/wrap layout with roughly 130px height.
- [ ] Item grid scrolls when item count overflows.
- [ ] Whole card copies current code.
- [ ] Item actions are in context/overflow menu.
- [ ] No visible Edit/Move/Delete buttons on every card.
- [ ] Current code and next code hierarchy matches original.
- [ ] Issuer-logo lookup/fallback behavior matches original `OtpLogo`.
- [ ] Unsynced-item sync indicator appears over the issuer logo when device sync is enabled.
- [ ] Search highlighting appears in issuer/account text.
- [ ] Pending-delete tombstones are hidden.

Modals:

- [ ] Add/edit are modals with header/body/footer-like action placement.
- [ ] Delete/reset confirmations are modals.
- [ ] Settings is a full ready-state destination, not a modal.
- [ ] Settings uses compact rows, not large explanatory panels.
- [ ] Device sync login/2FA/key-unlock is a separate modal flow.
- [ ] Scrollable modal content has an explicit visual affordance or cannot silently clip.

Settings:

- [ ] Security includes sync row, app lock row, hide codes row.
- [ ] Backups includes automatic backups and folder state.
- [ ] Appearance includes theme, digit style, animate code changes when implemented.
- [ ] Manage data includes import/export.
- [ ] Support/discover/footer are optional for Baryon but do not crowd critical settings.

Notifications:

- [ ] Normal startup has no notification.
- [ ] Action results are transient overlays/toasts.
- [ ] Errors inside modals stay near the relevant controls.

## UI Parity Acceptance Criteria

A GPUI build is considered UI/UX-parity-ready when:

1. First launch with no items visually matches the accepted Baryon shell: two-button left sidebar plus original-style Tokens navbar and centered empty state.
2. Settings is a compact full content destination and does not expose a login form unless the user explicitly opens sync.
3. Add/Edit/Delete are modal flows.
4. Item cards copy on click and hide actions behind context/overflow menus.
5. Search filters immediately as the user types.
6. The main screen remains a code viewer after all features are implemented.
7. Scroll behavior matches the accepted shell: item grid, Settings destination, and long modal content scroll in their own containers, not as a default full-page feature list.
8. No implementation-only details are visible to a normal user.
