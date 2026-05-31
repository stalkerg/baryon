# Running Proton Authenticator GPUI

SPDX-License-Identifier: GPL-3.0-only

## Local development

```sh
cargo run
```

The app stores its local libSQL database under the platform-specific user data directory for `com/Proton/Authenticator GPUI`.

## Tests

```sh
cargo fmt --all
cargo test --workspace
```

## Flatpak development build

The current supported package target is Flatpak. The development manifest is:

```text
packaging/flatpak/com.proton.AuthenticatorGPUI.yml
```

It expects this checkout to live next to `proton-pass-common`, because the app deliberately reuses the shared Proton Rust authenticator core through the sibling path dependency:

```text
proton/
  proton-authenticator-gpui/
  proton-pass-common/proton-authenticator/
```

Build locally with:

```sh
flatpak-builder --force-clean build-dir packaging/flatpak/com.proton.AuthenticatorGPUI.yml
```

Run the built app with:

```sh
flatpak-builder --run build-dir packaging/flatpak/com.proton.AuthenticatorGPUI.yml proton-authenticator-gpui
```

### Runtime permissions

The Flatpak runtime sandbox is intentionally small:

- Wayland with fallback X11;
- GPU/DRI access for native GPUI rendering;
- Secret Service D-Bus access for the Linux keyring;
- desktop portal D-Bus access for user-driven file import/export/backups.

The app does not request broad filesystem access. File access is user-driven through portals.

### Release packaging note

The development manifest grants build-time network access so Cargo can fetch crates. Runtime network access is not granted.

For a fully offline/reproducible release build, generate Flatpak Cargo sources from `Cargo.lock` and remove the build-time network permission from the manifest.
