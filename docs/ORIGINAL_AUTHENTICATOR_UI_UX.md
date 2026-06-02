# Original Authenticator UI/UX Specification for the Native GPUI Port

SPDX-License-Identifier: GPL-3.0-only

This document describes the UI/UX structure and interaction model of the original React/Tauri Proton Authenticator desktop app. It is the product/UI source of truth for the native GPUI implementation in Baryon.

The goal is not to port React, Tauri, Dexie, WebView, or Proton UI libraries. The goal is to reproduce the original app's information architecture, screen hierarchy, interaction behavior, and visual density in native Rust + GPUI.

## Source Files Used

Original app root:

`/home/stalkerg/projects/proton/WebClients/applications/authenticator`

Key source files:

- `src/app/main.tsx`
- `src/app/views/App.tsx`
- `src/app/views/AuthGuard.tsx`
- `src/app/views/ItemsScreen.tsx`
- `src/app/views/SettingsScreen.tsx`
- `src/app/views/UnlockScreen.tsx`
- `src/app/components/Layout/Navbar.tsx`
- `src/app/components/Layout/Placeholder/EmptyItemPlaceholder.tsx`
- `src/app/components/Items/ItemsGrid.tsx`
- `src/app/components/Items/Item.tsx`
- `src/app/components/Items/ItemAdd.tsx`
- `src/app/components/Items/ItemEdit.tsx`
- `src/app/components/Items/ItemForm.tsx`
- `src/app/components/Settings/Sync/ProtonSyncModal.tsx`
- `src/app/components/Settings/Import/*`
- `src/app/components/Settings/Export/ExportModal.tsx`
- `src/app/main.scss`
- `src/store/app.ts`
- `src/store/auth.ts`
- `src/store/entries.ts`
- `src/store/settings.ts`
- `src/store/backup.ts`
- `src/store/lock.ts`

## Non-Negotiable Product Shape

The app is an authenticator code viewer first.

The default ready screen must not look like a settings panel, debug surface, admin dashboard, or feature showcase. Advanced operations must be behind modals, menus, or settings rows.

Primary screen hierarchy:

1. App boot/auth guard decides whether to show loader, unlock, error, or app.
2. Ready app shows only:
   - top navbar;
   - item grid or empty state;
   - transient notifications/update bar if needed.
3. Add/edit/settings/import/export/delete/password prompts are modal flows.
4. Item management actions are secondary interactions, not visible controls on every card.

## App-Level States

Original `app.status` values:

- `launch` — startup before crypto/WASM/DB initialization.
- `booting` — storage key/DB boot path.
- `locked` — app lock enabled; show unlock screen.
- `ready` — show main app.
- `error` — show error screen.

GPUI port should keep the same conceptual states:

- launching/booting loader;
- locked unlock screen;
- ready app;
- error panel.

The ready state should never expose all available features at once.

## Window and Global Shell

Original Tauri Linux window:

- title: `Proton Authenticator` in the official app; Baryon should use `Baryon` externally, but the in-app ready screen has no large title/header;
- initial size: `800x600`;
- minimum size: `420x480`;
- content is protected outside debug builds in the original.

Visual shell:

- dark background;
- subtle patterned/background image in the original;
- no sidebar;
- no large app title on the ready screen;
- no permanent status badge/header;
- no always-visible debug/status text.

GPUI target:

- initial window 800x600;
- ready screen starts directly with the navbar;
- no Baryon hero/header on the normal ready screen;
- transient notifications should be overlays/toasts, not content rows.

## Main Ready Screen

Original `App.tsx` structure:

```text
main
├── Navbar
├── Items
├── ItemAdd modal, when open
└── Settings modal, when open
```

State owned by the main view:

- `search: string`
- `dialogOpen: bool` for Add modal
- `settingsOpen: bool` for Settings modal

GPUI target:

- keep ready screen state minimal;
- search text filters items live;
- Add opens modal;
- Settings opens modal;
- no inline settings/sync/security/backup panels on the main screen.

## Navbar

Original file: `src/app/components/Layout/Navbar.tsx`

Layout:

```text
[ Add ] [ Search input                         ] [sync loader?] [settings cog]
```

Behavior:

- Add button opens new-code modal.
- Search input is focused by default.
- Search filters as the user types.
- Search input has magnifier prefix and clear suffix when non-empty.
- Sync loader is shown only while sync state is loading.
- Settings cog opens Settings modal.

Original spacing/style from `main.scss`:

- navbar is sticky at top;
- padding block: 16px;
- padding inline: 24px;
- horizontal gap around 10px / responsive gap;
- Add button is a compact pill CTA;
- search is a rounded/pill input, not a huge form field;
- settings is icon-only.

GPUI requirements:

- top bar only, no title;
- Add, search, optional sync indicator, settings icon;
- no separate Search button;
- search width should be bounded like the original, not stretched across the whole desktop window;
- clear affordance should appear only when search has text;
- keyboard shortcut `Ctrl+F` focuses search.

## Empty State

Original file: `EmptyItemPlaceholder.tsx`

Two modes:

1. No entries and no search:
   - centered empty illustration;
   - title: `No codes yet`;
   - short explanatory text;
   - primary button: create/new code;
   - secondary import action.
2. Search with no results:
   - text: no entries matching search;
   - no create/import emphasis unless needed.

GPUI requirements:

- empty state centered in remaining space under navbar;
- no storage/debug messages in empty state;
- primary action: `Create new code` / `Add entry`;
- secondary action: `Import`;
- search-empty state should say that no entries matched the query.

## Items Screen and Filtering

Original file: `ItemsScreen.tsx`

Data flow:

1. Load items from local DB.
2. Filter by search term against `name` and `issuer`.
3. Hide tombstones: `syncMetadata.state !== PendingToDelete`.
4. Sort by `itemSort`.
5. If items exist, render `OTPOrchestrator` + `ItemsGrid`.
6. Otherwise render empty state.

GPUI requirements:

- same filtering fields: issuer and account/name;
- hide pending-delete tombstones;
- maintain current search when add/edit/delete/reorder reloads data;
- search updates live;
- search match highlighting in item card issuer/name.

## Items Grid

Original file: `ItemsGrid.tsx`

Grid definition:

```text
item height: 130px
gap: 12px
columns:
  width >= 0:    1 column
  width >= 600:  2 columns
  width >= 1200: 3 columns
  width >= 1800: 4 columns
  width >= 2400: 5 columns
```

Behavior:

- grid is scrollable;
- drag/reorder is disabled while sync is loading or there is only one item;
- reorder validates synced/unsynced boundaries so groups are not mixed incorrectly;
- render item card for each entry.

GPUI target:

- use a responsive/wrapping grid approximating the original breakpoints;
- item card height around 130px;
- card gap around 12px;
- do not render a long form-like vertical list unless the window is narrow;
- if true drag/drop is not implemented yet, provide a compact secondary reorder action and keep it out of the main card surface.

## Item Card

Original file: `Item.tsx`

Card role:

- the whole card is a button;
- primary interaction is click-to-copy current code;
- right-click opens a native context menu;
- visible per-card edit/delete buttons are not part of the normal card UI.

Card anatomy:

```text
┌────────────────────────────────────────────┐
│ [logo] issuer/name                     OTP │
│ divider                                    │
│ CURRENT CODE                    Next CODE  │
└────────────────────────────────────────────┘
```

Details:

- logo/icon at left, 36x36-ish;
- issuer title;
- account/name subtitle;
- OTP countdown donut at top right;
- divider line;
- current code large, monospace-ish;
- next code small on right;
- supports search highlighting in issuer/name;
- supports `hideCodes` setting using `·` characters;
- supports digit style:
  - `plain` grouped digits;
  - `boxed` per-digit boxes;
- supports code-change animation setting;
- displays syncing indicator if sync is on and item lacks sync metadata.

Original visual style from `main.scss`:

- card background: `var(--item-background)` with subtle vertical highlight gradient;
- border: 0.5px rgba white around 0.15;
- box shadow: subtle `0 2px 8px rgba(0,0,0,0.16)`;
- border radius: 18px;
- padding: 16px;
- gap: 24px;
- hover/active brightens slightly;
- active scale around 0.99.

GPUI requirements:

- whole card copies current code;
- current code click-only is insufficient; card itself must be copy target;
- context menu or compact overflow menu contains Edit/Delete/Reorder;
- no always-visible `Edit`, `Move up`, `Move down`, `Delete` buttons on cards;
- code and next-code visual hierarchy must match original;
- countdown should be visually compact and card-local;
- search highlighting should be visible but subtle.

## Add/Edit Code Modal

Original files:

- `ItemAdd.tsx`
- `ItemEdit.tsx`
- `ItemForm.tsx`

Flow:

- Add button opens `New code` modal.
- Edit action opens `Edit code` modal.
- Modal has header, content, footer.
- Backdrop click closes modal.
- Footer has cancel and save action.

Fields in item form:

- title/account/name;
- secret key;
- issuer;
- algorithm;
- digits;
- period;
- type.

GPUI requirements:

- add/edit must be modal overlays, not inline panels;
- modal titles:
  - `New code` or `Add code`;
  - `Edit code`;
- footer-style actions: Cancel and Save;
- validation errors stay inside modal;
- form should not cover or disturb the main layout permanently.

## Delete Confirmation

Original file: `ItemsScreen.tsx`, confirmation via `ConfirmationPrompt`.

Flow:

- item context menu Delete opens confirmation prompt;
- title includes display name;
- message states deletion cannot be recovered;
- danger confirm action;
- cancel action.

GPUI requirements:

- delete must be modal confirmation;
- not an inline panel under the toolbar;
- danger styling only for destructive confirm;
- if item is synced, local tombstone behavior is internal and should not leak into the UI copy.

## Settings Modal

Original file: `SettingsScreen.tsx`

Settings is a modal, not a page and not part of the home screen.

Modal structure:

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
│   ├── Import dropdown
│   └── Export button
├── Support
│   ├── How to use
│   └── Report an issue
├── Discover Proton
│   └── product buttons
└── Footer
    ├── app version
    └── View logs
```

Rows use inline field layout:

```text
[label + optional detail]                         [control]
```

Important behavior:

- toggling sync off signs out/disables sync;
- toggling sync on opens Proton sync modal;
- app lock selection can trigger password/biometric flows;
- automatic backup toggle can open password modal;
- export opens export password modal;
- import is a dropdown/provider flow;
- settings values persist.

GPUI requirements:

- Settings must be compact and row-based;
- Settings should fit inside 800x600 with internal scrolling if needed;
- Proton login form must not be permanently embedded in Settings;
- Settings `Sync between devices` row should open a dedicated sync modal when needed;
- Settings should expose preferences as rows/toggles/selects, not prose-heavy panels.

## Proton Sync Modal

Original file: `ProtonSyncModal.tsx`

Original flow:

- Settings sync toggle opens a modal.
- Modal shows sync illustration.
- Title: `Device sync`.
- Copy says a Proton account is required for end-to-end encrypted sync.
- Primary action: create account.
- Secondary action: sign in.
- Original implementation uses Tauri WebView/SSO fork.

GPUI/Baryon intentional deviation:

- Baryon must not use browser/WebView/Tauri.
- Baryon uses native SRP/2FA via `proton-auth-native`.

GPUI target despite implementation difference:

- keep sync as a separate modal flow;
- opening sync from Settings should not expand Settings into a login page;
- native username/password/2FA fields belong in the dedicated Device Sync modal;
- after successful sign-in, close the sync modal and update Settings row state;
- if 2FA is needed, same modal transitions to 2FA prompt;
- if restored session needs key unlock, same modal can prompt for Proton password to unlock keys.

## Import/Export Flow

Original files:

- `ImportButton.tsx`
- `ImportDropdown.tsx`
- `ImportModal.tsx`
- `ImportInstructionsModal.tsx`
- `ExportModal.tsx`
- `backup.ts`

Original behavior:

- Import is under Settings -> Manage your data.
- Import provider can require instructions/password/multiple files.
- Import progress is notified.
- Export opens modal asking for optional password/confirmation.
- Automatic backup writes encrypted backups and prunes old backups.

GPUI requirements:

- main empty state may have Import as a convenience shortcut;
- full import/export controls belong in Settings;
- provider selection should be compact/dropdown-like;
- password-protected imports/exports should use modal fields;
- automatic backup configuration belongs in Settings -> Backups.

## Unlock Screen

Original file: `UnlockScreen.tsx`

Behavior:

- shown only when app lock is active;
- app content is not shown underneath as the primary interaction;
- unlock with password/biometric depending lock mode;
- successful unlock boots app.

GPUI requirements:

- locked screen is separate from ready app;
- no code list/settings controls visible as active UI;
- failed attempts and destructive reset warnings must be clear.

## Error Screen

Original file: `ErrorScreen.tsx`

Behavior:

- fatal boot/init errors show a dedicated error view;
- not a toast buried among other controls.

GPUI requirements:

- unrecoverable storage/crypto/init errors should replace main content;
- recoverable action errors should be notifications/toasts or inline modal errors.

## Notifications and Update Bar

Original app uses Proton notifications and an `UpdateBar`.

GPUI requirements:

- notifications are transient overlays, not permanent layout rows;
- no startup debug notification in normal ready state;
- long-running sync/update states can show small navbar/status affordance;
- update bar is optional/later, but if added it should be a narrow app-level bar, not a large panel.

## Settings Persistence

Original settings:

- `animateCodes`
- `hideCodes`
- `appLock`
- `digitStyle`: `plain` or `boxed`
- `theme`: `auto`, `dark`, `light`
- `backupDirectory`
- `lastBackupEpoch`

GPUI requirements:

- these should be persisted in native storage, not just in memory;
- if a setting is not implemented yet, do not fake it as persistent;
- unavailable settings can be omitted temporarily, but the Settings layout must leave a clean place for them.

## Intentional Baryon Differences

These are accepted deviations from the original app:

- user-facing app identity is Baryon, not official Proton Authenticator;
- Baryon is unofficial and must not imply Proton endorsement;
- login uses native SRP/2FA, not Tauri WebView/SSO fork;
- storage uses native libSQL and Linux Secret Service, not Dexie/IndexedDB;
- GPUI is native; no React/Tauri/WebView/WASM UI core;
- support/discover-Proton links may be omitted or reduced if they create branding/trademark ambiguity.

These are not accepted deviations:

- debug/control-center home screen;
- inline settings/sync/security/backup panels on the main screen;
- always-visible per-card management buttons;
- search requiring a separate Search button;
- giant settings modal with permanent login form inside it;
- app title/header occupying the ready screen above the navbar.

## GPUI Implementation Checklist

Before changing GPUI UI code, read this checklist.

Home:

- [ ] 800x600 launch looks like the original app shape.
- [ ] Navbar is the first visible app element.
- [ ] Navbar has Add, search, optional sync status, settings cog.
- [ ] Search is live and bounded in width.
- [ ] No title/header/debug notification on empty ready screen.
- [ ] Empty state is centered and compact.

Items:

- [ ] Cards are grid/wrap layout with roughly 130px height.
- [ ] Whole card copies current code.
- [ ] Item actions are in context/overflow menu.
- [ ] No visible Edit/Move/Delete buttons on every card.
- [ ] Current code and next code hierarchy matches original.
- [ ] Search highlighting appears in issuer/account text.
- [ ] Pending-delete tombstones are hidden.

Modals:

- [ ] Add/edit are modals with header/body/footer-like action placement.
- [ ] Delete/reset confirmations are modals.
- [ ] Settings is modal with internal scroll.
- [ ] Settings uses compact rows, not large explanatory panels.
- [ ] Device sync login/2FA/key-unlock is a separate modal flow.

Settings:

- [ ] Security includes sync row, app lock row, hide codes row.
- [ ] Backups includes automatic backups and folder state.
- [ ] Appearance includes theme, digit style, animate code changes when implemented.
- [ ] Manage data includes import/export.
- [ ] Support/discover/footer are optional for Baryon but must not crowd the critical settings.

Notifications:

- [ ] Normal startup has no notification.
- [ ] Action results are transient overlays/toasts.
- [ ] Errors inside modals stay near the relevant controls.

## Acceptance Criteria for UI Parity

A GPUI build is considered UI/UX-parity-ready when:

1. A first launch with no items visually matches the original app structure: navbar + centered empty state.
2. Settings opens as a compact modal and does not expose a login form unless the user explicitly opens sync.
3. Add/Edit/Delete are modal flows.
4. Item cards copy on click and hide actions behind context/overflow menus.
5. Search filters immediately as the user types.
6. The main screen remains a code viewer even after all features are implemented.
7. No implementation-only details are visible to a normal user.
