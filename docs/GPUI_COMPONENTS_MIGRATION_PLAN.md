# gpui-component migration plan

SPDX-License-Identifier: GPL-3.0-only

Last updated: 2026-12-20

## Current implementation notes

The migration was executed as a native `gpui-component` adoption, not as a runtime feature flag.

Implemented now:

- app startup initializes `gpui-component` and renders through `gpui_component::Root`;
- tab buttons, select boxes, switches, notifications, and destructive confirm dialogs use
  `gpui-component`;
- generic button call sites go through `components::controls` and render native
  `gpui-component::Button` instances;
- GPUI (`0.3.0`, from the standalone `zed-industries/gpui` repository), `gpui_platform` (`0.3.0`),
  and `gpui-component` (`1.0.0`, `longbridge/gpui-kit`) now use published crates.io releases pinned
  by `Cargo.lock`;
- generic buttons use the upstream native `gpui-component::Button` implementation. The old local
  hover-color patch and both vendored UI dependency trees have been removed;
- Baryon's theme setting and core palette are mirrored into `gpui-component` so native controls
  follow app dark/light mode and keep visible hover/active affordances without changing the desktop
  cursor model;
- language/theme/digit selectors use overlay selects, not in-flow expanding menus;
- app and component library locales are synchronized through `rust-i18n`;
- app translation catalogs use `rust-i18n` YAML files under `crates/authenticator-ui/i18n`;
- the old Fluent runtime dependencies (`fluent-bundle`, `unic-langid`) are removed.
- generic control builders now live in `components::controls`, selector glue lives in
  `components::selectors`, import-source/import-report logic lives in `import_flow`, and
  preference value types that are not view state live in `preferences`;
- add/import/unlock/sync/backup/export modal rendering is split under `app/modals/`, while the large
  test suite is split into `app/tests.rs`.

Intentional app-specific exceptions:

- token cards remain custom, as requested;
- password/text inputs remain on Baryon's custom `TextInput` for now because
  `gpui-component::InputState::copy`/`cut` copies the real selected text even when the input is
  masked, while Baryon's secure input explicitly blocks copy and makes cut delete-only for secrets;
- large reactive import/add/sync/backup/export modals keep Baryon's modal shell because the
  `gpui-component::Dialog` API stores a dialog layer opened through the window; these flows depend
  on live root state updates such as QR camera preview, import steps, validation feedback, and
  focus/scroll behavior. Simple destructive confirmations were migrated to `Dialog`.

## Goal

Move Baryon's generic UI layer to `gpui-component` in the most native way possible.

This is not a "wrap everything and keep both implementations forever" migration. Git is the
rollback mechanism. The desired final state is one UI component system, one i18n system, and no
duplicate local implementations for controls that `gpui-component` already provides.

Token cards are intentionally out of scope: the authenticator card grid, code rendering, drag/drop,
countdown, issuer icon behavior, and card-specific copy interactions stay custom unless explicitly
decided otherwise later.

## Non-goals

- No WebView, Tauri, HTML/CSS runtime, or React-style compatibility layer.
- No feature flag that keeps the old and new UI systems selectable at runtime.
- No "temporary adapter layer" as the final architecture.
- No duplicated i18n stack after the migration is complete.
- No redesign of token cards during this migration.
- No partial landing that leaves settings/buttons/tabs/selects split between two visual systems.

## Target architecture

### Dependency ownership

`authenticator-ui` should depend on `gpui-component` for generic controls and use its native GPUI
patterns directly.

Expected final dependency direction:

```text
authenticator-ui
  ├─ gpui
  ├─ gpui-component
  ├─ authenticator-* domain/app crates
  └─ only app-specific UI helpers
```

Expected dependency cleanup:

- remove local generic button implementations once all call sites use `gpui-component` buttons;
- remove local generic tab implementations once add/import tabs use `gpui-component` tabs;
- remove local custom select/dropdown implementation once language/theme-like selectors use
  `gpui-component`;
- remove local generic dialog/toast primitives once modal and notification flows use
  `gpui-component`;
- remove `fluent-bundle` and `unic-langid` if `gpui-component`'s i18n path covers our needs;
- avoid adding a second translation system that survives past the migration.

### What stays app-specific

Keep custom code for:

- token cards and token grid layout;
- TOTP/Steam code formatting and animation;
- drag/drop ordering and copy-to-clipboard affordances on cards;
- Proton login/sync/import/export business flows;
- camera/QR preview surfaces;
- destructive confirmation text and security-specific flow logic.

These can use `gpui-component` controls inside them, but their product behavior remains ours.

## Migration rules

1. **Native first.** Prefer `gpui-component` types and idioms over wrapping them to imitate the old
   helpers.
2. **Delete replaced code.** When a primitive is migrated, remove the old primitive in the same
   change unless another not-yet-migrated screen still requires it.
3. **No runtime switch.** Do not keep old/new UI behind environment variables or settings.
4. **One visual language.** Buttons, tabs, selects, dialogs, toasts, inputs, and settings rows must
   look like one system after the migration.
5. **One i18n system.** The final state must not keep Fluent and `gpui-component` i18n side by side.
6. **No token-card churn.** Do not touch token card visuals except where required to make global
   theme/types compile.
7. **Validate size.** Measure binary/package size before and after; if `gpui-component` pulls heavy
   optional features, disable them or patch upstream usage rather than accepting accidental bloat.

## Phase 0 — upstream and dependency audit

Before editing UI code:

1. Confirm the current `gpui-component` crate version that matches our vendored/patched `gpui`
   version.
2. Inspect its feature flags and choose the smallest feature set that still gives us:
   - buttons;
   - tabs;
   - select/dropdown;
   - dialog/modal;
   - notifications/toasts;
   - text inputs;
   - settings/list rows;
   - i18n.
3. Run baseline size/dependency measurements:

   ```sh
   cargo metadata --locked --format-version=1
   cargo tree -p authenticator-ui --locked
   cargo build --release --locked
   ls -lh target/release/baryon
   ```

4. Record any large new dependency groups and decide before implementation whether they are
   acceptable.

Exit criteria:

- exact dependency version/features chosen;
- list of current dependencies expected to be removed;
- baseline binary size recorded in the commit or follow-up notes.

## Phase 1 — initialize `gpui-component` as the UI foundation

Tasks:

1. Add `gpui-component` to workspace dependencies with minimal/default-disabled features if
   possible.
2. Initialize it in the GPUI application startup path.
3. Replace our global theme bridge with the `gpui-component` theme provider where appropriate.
4. Keep Baryon's color choices, spacing targets, and Proton-like restraint, but express them through
   the component library's theme system.
5. Remove or shrink duplicated theme helpers that become redundant.

Exit criteria:

- app starts;
- ready screen, locked screen, and settings render;
- no visible old/new theme mismatch in generic controls.

## Phase 2 — migrate generic controls in one coherent pass

Migrate all generic controls that users repeatedly interact with:

### Buttons

Replace:

- primary buttons;
- secondary buttons;
- danger/destructive buttons;
- icon buttons;
- copy/cancel/save/delete buttons in modals;
- sidebar navigation buttons if the library has a better native primitive.

Remove old button helper functions after call sites are migrated.

### Tabs

Replace custom tab buttons in:

- add code `Entry key` / `QR / URI`;
- import flows where tab-like switching exists;
- any future settings sub-tabs.

Tabs must have clear active state, bottom indicator where used, and proper hover/focus behavior.

### Select/dropdown

Replace the custom language selector and any other select-like controls with the library select.

Requirements:

- popup overlays above content, not inside and expanding the settings block;
- language list labels are self-names, not translated names;
- keyboard navigation works;
- no invisible overflow in the settings page.

### Dialog/modal/toast

Replace generic modal panel/footer/overlay code and notification/toast code.

Security requirements:

- destructive reset confirmations remain explicit;
- failed unlock error text must wrap without changing the unlock panel geometry;
- close/cancel buttons must work in all import/add/edit dialogs;
- modal content must not be clipped at 800x600.

### Inputs

Replace generic text/password input visuals if the library input is good enough.

Security requirements:

- password reveal button remains available where needed;
- unlock password field still auto-focuses;
- wrong-password state remains accessible and visually stable.

Exit criteria:

- old generic helpers deleted or reduced to app-specific glue only;
- no screen mixes old hand-rolled generic controls with `gpui-component` equivalents;
- token cards still custom.

## Phase 3 — migrate settings layout to native component rows

Replace custom settings rows/sections with `gpui-component` settings/list primitives if available.

Settings must remain:

- compact;
- scrollable only inside the main content area when needed;
- not a modal;
- visually stable at 800x600;
- usable with long translated strings.

Exit criteria:

- settings page no longer has custom ad-hoc row/button/select layout code except app-specific
  content;
- language selector and toggles use the same control system as the rest of the app.

## Phase 4 — migrate i18n completely

Status: implemented. The app no longer loads Fluent resources at runtime; catalogs live in
`rust-i18n` YAML format and the remaining app wrapper only resolves language preferences, plural
keys, and interpolation.

This phase must end with exactly one translation system.

Preferred target:

- use `gpui-component`'s i18n system if it supports:
  - runtime language switching;
  - variable interpolation;
  - plural/count-sensitive strings;
  - fallback to English;
  - loading all supported app languages from repository files;
  - stable packaging inside Flatpak.

If it does, migrate all existing `.ftl` strings to the library's expected format and remove:

- `crates/authenticator-ui/src/i18n.rs` Fluent-specific implementation;
- `fluent-bundle`;
- `unic-langid`;
- obsolete `.ftl` assets.

If it does not cover a required feature, document the missing feature and either:

- extend/patch the library i18n path; or
- keep our i18n only temporarily while still planning removal before the migration is called done.

Exit criteria:

- all existing user-facing strings still translated where they were translated before;
- no known English-only regressions in Russian, Japanese, Chinese simplified/traditional, Spanish,
  and German;
- language switching remains fast;
- CJK font fallback remains cached/fast and does not regress.

## Phase 5 — remove old UI infrastructure

After the migrated app compiles and works:

1. Remove unused helper functions from `app.rs`.
2. Split remaining app-specific UI into focused files only if that reduces complexity:
   - `token_card.rs`;
   - `qr_import.rs`;
   - `proton_sync.rs`;
   - `vault_lock.rs`;
   - `settings.rs`.
3. Remove unused dependencies from workspace and crate manifests.
4. Run dependency and size checks again.
5. Compare release binary and Flatpak size to the baseline.

Exit criteria:

- `cargo tree -p authenticator-ui --locked` shows no old duplicate i18n deps unless explicitly
  justified;
- no dead local button/tab/select/dialog helpers remain;
- no unused dependencies remain in `Cargo.toml`;
- binary/package size delta is understood.

## Validation checklist

Run after the full migration:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo metadata --locked --format-version=1
cargo build --release --locked
```

Manual UI checks:

- locked screen:
  - password field auto-focuses;
  - show-password button works;
  - wrong-password error wraps without resizing/breaking the panel;
  - reset data requires confirmation;
- token screen:
  - token cards unchanged;
  - copy cursor/drag cursor behavior unchanged;
  - search and add still work;
- add token:
  - entry and QR/URI tabs look like tabs;
  - URI action is obviously clickable;
  - camera/image QR flow can be cancelled;
- import:
  - all close/cancel buttons work;
  - long content scrolls visibly when needed;
- settings:
  - language select opens as an overlay;
  - language names are shown in their own language;
  - theme/security/sync/backup controls fit at 800x600;
- translations:
  - English;
  - Russian;
  - Japanese;
  - Chinese simplified;
  - Chinese traditional;
  - Spanish;
  - German;
- Flatpak:
  - app starts;
  - fonts render CJK without slow fallback scans;
  - dialogs/select popups are not clipped.

## Done means done

The migration is complete only when:

- generic controls are from `gpui-component`;
- old generic controls are deleted;
- i18n is single-system;
- token cards remain visually stable;
- release binary/package size impact is measured;
- the validation checklist passes.
