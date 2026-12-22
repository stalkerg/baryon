# Running Baryon

SPDX-License-Identifier: GPL-3.0-only

## Local development

```sh
cargo run
```

The app stores its local libSQL database under the platform-specific user data directory for
`app/baryon/Baryon`: `authenticator.libsql` for release builds (`app.baryon.baryon` keyring
namespace) and `authenticator-dev.libsql` for debug builds (`app.baryon.baryon.dev` keyring
namespace). If you have a pre-release local dev database stored at `authenticator.libsql`, move it
to `authenticator-dev.libsql` for debug runs or pass
`BARYON_KEYRING_FALLBACK_SERVICES=app.baryon.baryon.dev` for a release build. Native logs are
written to the platform-specific state directory under `app/baryon/Baryon/logs/baryon.log`;
Settings → Support → View logs opens that folder.

For KDE/other desktop shells to show Baryon's icon for `cargo run`, install the development
desktop entry and hicolor icons into your user icon theme once:

```sh
./scripts/install-dev-desktop-assets.sh
```

Restart any already-running Baryon window after installing the assets. The script writes only under
`${XDG_DATA_HOME:-$HOME/.local/share}` and keeps the desktop entry id, icon name, and GPUI app-id as
`app.baryon.Baryon`.

Run tests with:

```sh
cargo fmt --all
cargo test --workspace --locked
```

Check that the release dependency graph has no sibling `proton-sdk-rs2` dependency:

```sh
cargo metadata --locked
```

## Useful shortcuts

- `Ctrl+N` — add a new entry.
- `Ctrl+F` — focus search.
- `Ctrl+I` — import from a file.
- `Ctrl+E` — export to a file.
- `Ctrl+,` — open Settings.
- `Escape` — close the current panel or clear search.

## Flatpak development build

The current supported package target is Flatpak. The development manifest is:

```text
packaging/flatpak/app.baryon.Baryon.yml
```

This checkout is self-contained. The shared Proton Authenticator Rust core is vendored
under `third_party/proton-pass-common/`, and the Proton auth/session layer is vendored
as `crates/proton-auth-native` with MIT notices preserved.

Install the Freedesktop runtime, SDK, and build-tool extensions used by the manifest:

```sh
flatpak install --user flathub \
  org.freedesktop.Platform//25.08 \
  org.freedesktop.Sdk//25.08 \
  org.freedesktop.Sdk.Extension.rust-stable//25.08 \
  org.freedesktop.Sdk.Extension.llvm21//25.08
```

Build locally with:

```sh
flatpak-builder --force-clean build-dir packaging/flatpak/app.baryon.Baryon.yml
```

Smoke-check installed files inside the sandbox with:

```sh
flatpak-builder --run build-dir packaging/flatpak/app.baryon.Baryon.yml \
  sh -lc 'test -x /app/bin/baryon && echo flatpak-smoke-ok'
```

Run the app from the build dir with:

```sh
flatpak-builder --run build-dir packaging/flatpak/app.baryon.Baryon.yml baryon
```

### Runtime permissions

The Flatpak runtime sandbox uses the following permissions:

- network access for Proton Sync;
- Wayland with fallback X11;
- GPU/DRI access for native GPUI rendering;
- Secret Service D-Bus access for the Linux keyring;
- desktop portal D-Bus access for user-driven file import/export/backups.

The app does not request broad filesystem access. File access is user-driven through portals.

### Release packaging note

The Flatpak manifest currently uses build-time network access so Cargo can fetch crates during development. Runtime network access is required for Proton Sync. The manifest also declares the Rust and LLVM SDK extensions needed by the current native dependency stack.

For a fully offline/reproducible release build, generate Flatpak Cargo sources from `Cargo.lock` and remove the build-time network permission from the manifest. Do not remove runtime network access while Proton Sync is enabled.

Baryon is unofficial and is not affiliated with, endorsed by, or sponsored by Proton AG.
