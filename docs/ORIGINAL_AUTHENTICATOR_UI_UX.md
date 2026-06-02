# Original React/Tauri Authenticator UI/UX Observations

SPDX-License-Identifier: GPL-3.0-only

This document records factual UI/UX observations from the original React/Tauri Proton Authenticator desktop app. It intentionally does **not** contain Baryon/GPUI implementation requirements. Derived porting decisions live in `docs/BARYON_GPUI_UI_PORT_GUIDE.md`.

## Source Tree

Original app root:

`/home/stalkerg/projects/proton/WebClients/applications/authenticator`

Primary files inspected:

- `src-tauri/src/lib.rs`
- `src/app/main.tsx`
- `src/app/views/AuthGuard.tsx`
- `src/app/views/App.tsx`
- `src/app/views/ItemsScreen.tsx`
- `src/app/views/SettingsScreen.tsx`
- `src/app/views/UnlockScreen.tsx`
- `src/app/views/ErrorScreen.tsx`
- `src/app/components/Layout/Navbar.tsx`
- `src/app/components/Layout/Placeholder/EmptyItemPlaceholder.tsx`
- `src/app/components/Layout/Grid/VirtualGrid.tsx`
- `src/app/components/Layout/Grid/VirtualGridItem.tsx`
- `src/app/components/Layout/Grid/hooks/useGridConfig.ts`
- `src/app/components/Layout/Grid/hooks/useGridVirtualizer.ts`
- `src/app/components/Layout/Grid/hooks/useVirtualGridAutoscroll.ts`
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

Shared Proton UI files inspected for scrolling behavior:

- `packages/components/components/modalTwo/Modal.tsx`
- `packages/components/components/modalTwo/ModalContent.tsx`
- `packages/components/components/modalTwo/Modal.scss`
- `packages/components/components/modalTwo/ModalContent.scss`
- `packages/atoms/src/Scroll/Scroll.tsx`
- `packages/atoms/src/Scroll/Scroll.scss`
- `packages/styles/scss/base/_scrollbar.scss`

## Window and Shell

The Tauri main window is created in `src-tauri/src/lib.rs` with:

- title: `Proton Authenticator`;
- initial inner size: `800x600`;
- minimum inner size: `420x480`;
- `accept_first_mouse(true)`;
- content protection enabled outside debug builds.

The React app root renders a single full-height `main` element. In `main.scss`, `#root` and `main` are constrained to full height and max viewport height. The body uses a dark gradient/background image, and overscroll is disabled on `html`/`body`.

The ready screen has no large in-app title, no sidebar, and no permanent dashboard/header area above the navbar.

## App-Level States

The app uses high-level boot/auth states before rendering the ready screen:

- `launch` — startup before initialization;
- `booting` — storage/DB boot path;
- `locked` — app lock is enabled and unlock is required;
- `ready` — main authenticator UI;
- `error` — fatal boot/init error UI.

`AuthGuard.tsx` chooses between loading, locked, ready app, and error screens.

## Ready Screen Structure

`App.tsx` renders this top-level shape in the ready state:

```text
main
├── Navbar
├── Items
├── ItemAdd modal, when open
└── Settings modal, when open
```

The main view owns three important UI state values:

- `search: string`;
- add dialog open/closed;
- settings dialog open/closed.

## Navbar

`Navbar.tsx` renders the top controls:

```text
[ Add ] [ Search input ] [sync loading indicator, when active] [settings cog]
```

Observed behavior:

- Add opens the new-code modal.
- Search input is focused by default.
- Search filters as the user types.
- Search has a magnifier prefix and a clear suffix when it contains text.
- The sync indicator appears only while sync state is loading.
- The settings cog opens the settings modal.

`main.scss` makes `.navbar` sticky at the top, with 16px vertical padding, 24px horizontal padding, and about 10px gap.

## Items Screen and Filtering

`ItemsScreen.tsx` observes local DB entries and derives the visible list:

1. Load items from local DB.
2. Filter by the search term against `name` and `issuer`.
3. Hide tombstones where `syncMetadata.state` is `PendingToDelete`.
4. Sort via `itemSort`.
5. If entries remain, render `OTPOrchestrator` and `ItemsGrid`.
6. Otherwise, render `EmptyItemPlaceholder`.

## Empty State

`EmptyItemPlaceholder.tsx` has two modes:

1. No entries and no search:
   - centered illustration;
   - title `No codes yet`;
   - short explanatory copy;
   - primary create/new-code action;
   - secondary import action.
2. Active search with no results:
   - message that no entries match the search;
   - no strong create/import emphasis.

The empty placeholder uses full remaining space and centers its content with margin/spacing classes. It is not a long scrollable page in the normal empty state.

## Items Grid

`ItemsGrid.tsx` renders `VirtualGrid` with this grid definition:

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

The grid container has full-height/max-height classes and `overflow-auto`. The virtualizer uses that grid container as its scroll element.

Observed behavior:

- The item grid is the main scroll container when there are enough items to overflow.
- The grid is virtualized with `@tanstack/react-virtual`.
- Reorder drag/drop is disabled while sync is loading or when there is only one item.
- Reorder validation prevents mixing synced and unsynced groups incorrectly.

## Item Card

`Item.tsx` renders each authenticator card as a button-like interactive surface. The primary interaction is copying the current code by clicking the card. Right-click opens a context menu.

Card structure:

```text
┌────────────────────────────────────────────┐
│ [logo] issuer/name                     OTP │
│ divider                                    │
│ CURRENT CODE                    Next CODE  │
└────────────────────────────────────────────┘
```

Observed details:

- logo/icon at the left, about 36x36;
- the logo is rendered by `OtpLogo`, which looks up issuer metadata through `issuerService.get_issuer_info(issuer)`;
- when issuer metadata has `icon_url`, the card renders that image with cover fit inside the 36x36 logo box;
- when no issuer icon is found, the fallback is the first ASCII letter/digit from the trimmed issuer, uppercased, or `-`;
- issuer title and account/name subtitle;
- OTP countdown indicator at the top right;
- divider line;
- current code displayed large;
- next code displayed smaller at the right;
- search highlighting in issuer/name;
- supports hidden-code display;
- supports plain and boxed digit styles;
- supports code-change animation setting;
- shows a small syncing indicator over the logo if sync is enabled and the item lacks sync metadata.

`main.scss` styles cards with a subtle highlighted background, thin border, shadow, 18px radius, 16px padding, and hover/active feedback.

## Add/Edit Code Modal

`ItemAdd.tsx` and `ItemEdit.tsx` render modal flows using Proton `ModalTwo` components.

Observed flow:

- Add opens a `New code` modal.
- Edit opens an `Edit code` modal.
- Modal has header/content/footer structure.
- Backdrop/close action dismisses it.
- Footer has cancel and save actions.

The form includes account/title/name, secret, issuer, algorithm, digits, period, and type-related fields.

## Delete Confirmation

`ItemsScreen.tsx` uses `ConfirmationPrompt` for delete confirmation.

Observed flow:

- Item context menu Delete opens confirmation.
- Title includes the display name.
- Message says the code cannot be recovered once deleted.
- Confirmation uses danger styling.

## Settings Modal

`SettingsScreen.tsx` renders settings as a modal, not as a persistent page or home-screen panel.

Observed section order:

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

Rows generally use an inline field layout:

```text
[label + optional detail]                         [control]
```

Observed behavior:

- Toggling sync off dispatches logout.
- Toggling sync on opens the Proton sync modal.
- App lock selection can trigger lock/password flows.
- Automatic backup toggle can open a password modal.
- Export opens an export password modal.
- Import is a dropdown/provider flow.
- Settings values persist.

## Proton Sync Modal

`ProtonSyncModal.tsx` is opened from the settings sync toggle.

Observed UI:

- modal illustration;
- title `Device sync`;
- copy explaining that a Proton account is required for end-to-end encrypted sync;
- primary create-account action;
- secondary sign-in action.

The original implementation uses the Tauri/WebView/SSO path rather than native SRP UI.

## Import/Export Flow

Observed placement and behavior:

- Import is under Settings → Manage your data.
- Import can branch by provider and may show instructions/password/multi-file flows.
- Import progress is notified.
- Export opens a modal asking for an optional password/confirmation.
- Automatic backup writes encrypted backups and prunes old backups.

## Unlock Screen

`UnlockScreen.tsx` is shown when app lock is active.

Observed behavior:

- App content is not the primary active UI underneath the lock screen.
- Unlock uses password/biometric behavior depending on selected lock mode.
- Failed-attempt copy warns about destructive reset when the configured threshold is near.

## Error Screen

`ErrorScreen.tsx` renders fatal boot/init errors as a dedicated full-screen error view, not as a small toast inside the ready UI.

## Notifications and Update Bar

The app uses Proton notifications and an `UpdateBar`. Normal feature controls are not exposed as persistent notification rows in the ready screen.

## Settings Values

Observed settings include:

- `animateCodes`;
- `hideCodes`;
- `appLock`;
- `digitStyle`: `plain` or `boxed`;
- `theme`: `auto`, `dark`, `light`;
- `backupDirectory`;
- `lastBackupEpoch`.

## Scrolling and Scrollbar Behavior

The original app does **not** make the default ready screen a generic document/body scroll page.

Observed scroll containers:

1. `html`/`body`
   - overscroll is disabled;
   - `#root` and `main` are fixed to full viewport height/max height.
2. Ready screen with entries
   - `ItemsGrid` passes `h-full max-h-full overflow-auto` to `VirtualGrid`;
   - `VirtualGrid` uses that outer grid element as the virtualizer scroll element;
   - scrolling happens inside the item grid area below the sticky navbar.
3. Empty state
   - the empty placeholder is centered in the remaining space;
   - no normal scrollbar is expected when the empty-state content fits.
4. Modals
   - `ModalTwo` itself is viewport-constrained and overflow-hidden;
   - `ModalTwoContent` wraps content in Proton's `Scroll` component;
   - Proton `Scroll` creates an internal vertical scroll container with scroll shadows.
5. Drag/reorder
   - virtual-grid drag has explicit autoscroll logic that calls the virtualizer when the pointer approaches the top/bottom edge.

Observed scrollbar visibility:

- Proton global styles enable thin custom scrollbars.
- On mouse-capable environments, scrollbar thumbs are hidden unless the scrollable element is hovered, focused, focus-within, or marked always visible.
- Therefore the original may have working scroll with no always-visible scrollbar thumb until the user interacts with the scroll area.
