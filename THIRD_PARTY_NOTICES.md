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

- Repository: https://github.com/zed-industries/gpui
- Crates: `gpui` (`0.3.0`), `gpui_platform` (`0.3.0`), and the Linux GPUI backend
- License: Apache-2.0
- Local license text: `LICENSES/Apache-2.0.txt`

The exact crates.io release and transitive dependency graph are recorded in `Cargo.lock`.

## GPUI Component

- Repository: https://github.com/longbridge/gpui-kit
- Crate: `gpui-component` (`1.0.0`)
- License: Apache-2.0
- Local license text: `LICENSES/Apache-2.0.txt`

The dependency version and lockfile checksums are recorded in `Cargo.toml` and `Cargo.lock`.
