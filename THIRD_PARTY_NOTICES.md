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

Used parts, adapted for `proton-authenticator-gpui`:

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
