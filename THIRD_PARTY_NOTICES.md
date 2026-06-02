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

## GPUI

- Repository: https://github.com/zed-industries/zed
- Crate: `gpui`
- Donor release: crates.io `gpui` version `0.2.2`
- License: Apache-2.0
- Local license text: `LICENSES/Apache-2.0.txt` and `vendor/gpui-0.2.2/LICENSE-APACHE`

Vendored local patch:

- `vendor/gpui-0.2.2` is a local patch crate used through `[patch.crates-io]`;
- only the Wayland clipboard serial handling is changed;
- the change follows the upstream Zed/GPUI fixes for mouse-triggered clipboard writes on Wayland:
  - https://github.com/zed-industries/zed/pull/52053
  - https://github.com/zed-industries/zed/pull/50406

Reason for vendoring:

- `gpui = 0.2.2` from crates.io still writes Wayland clipboard selections with only
  `SerialKind::KeyPress`;
- mouse-triggered copy before any key press can therefore be silently rejected by Wayland
  compositors, especially on KDE Plasma Wayland;
- Baryon needs native click-to-copy behavior without adding a separate clipboard backend.
