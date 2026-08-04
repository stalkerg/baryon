# Third-Party Notices

SPDX-License-Identifier: GPL-3.0-only

This project is licensed under GPL-3.0-only. Some files in `crates/proton-auth-native`
are derived from MIT-licensed `proton-sdk-rs2` source code and keep their original
MIT license notice in those files.

## proton-sdk-rs2

- Repository: https://github.com/tirbofish/proton-sdk-rs2
- Donor commit: `0c40d52` (`fix(account): refresh stale address key cache`)
- License: MIT
- Original copyright: Copyright © 2026 tirbofish
- Local license text: `LICENSES/MIT.txt`

Used parts, adapted for `baryon`:

- SRP login/session flow;
- second-factor completion;
- data-password/key-salt unlocking;
- stored session credentials;
- token refresh and refresh notification;
- authenticated Proton HTTP client setup;
- user-key retrieval required by Authenticator remote-key encryption.

Not imported:

- PDCLI code;
- Proton Drive SDK crates;
- Drive file APIs;
- Drive cache/storage APIs;
- CLI storage code.

## Lucide icons

- Project: https://lucide.dev/
- Crate: `lucide-icons`
- Donor release: crates.io `lucide-icons` version `1.17.0`
- License: MIT AND ISC
- Local license text: `LICENSES/MIT.txt` and `LICENSES/ISC.txt`

Used for UI icon glyphs through the bundled Lucide icon font.

## GPUI

- Repository: https://github.com/zed-industries/zed
- Crates: `gpui`, `gpui_platform`, and the Linux GPUI backend
- Donor commit: `c6e0868cb8f2431938843c75dc37c44280267d53`
- License: Apache-2.0
- Local license text: `LICENSES/Apache-2.0.txt`

The exact Git snapshot is recorded in `Cargo.lock`. The former local GPUI 0.2.2 fork is no longer
used: current upstream tracks valid Wayland clipboard selection serials itself.

## GPUI Component

- Repository: https://github.com/longbridge/gpui-component
- Crate: `gpui-component`
- Donor commit: `bbf7650abae59e3a984d48bd120a6f9094fed1f2`
- License: Apache-2.0
- Local license text: `LICENSES/Apache-2.0.txt`

The dependency is pinned to the exact Git revision in `Cargo.toml` and `Cargo.lock`.
