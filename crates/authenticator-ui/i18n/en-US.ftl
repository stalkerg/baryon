language-system = System
language-english = English
language-russian = Русский
language-japanese = 日本語
language-chinese-simplified = 简体中文
language-chinese-traditional = 繁體中文
language-spanish = Español
language-german = Deutsch
language-change-applied = Language updated.

search-placeholder = Search issuer or account
proton-username-placeholder = Proton username or email
proton-password-placeholder = Proton password
proton-2fa-placeholder = 2FA code
proton-key-password-placeholder = Proton password for key unlock
password-placeholder = Password
new-password-placeholder = New password
confirm-new-password-placeholder = Confirm new password
import-password-placeholder = Import password
export-password-placeholder = Optional export password
confirm-export-password-placeholder = Confirm export password
backup-password-placeholder = Backup password
confirm-backup-password-placeholder = Confirm backup password
issuer-placeholder = Issuer
title-account-placeholder = Title, account, or label
secret-key-placeholder = Secret key
authenticator-uri-placeholder = otpauth:// or steam:// URI
note-placeholder = Note

action-add = Add
action-create-new-code = Create new code
action-import = Import
action-export = Export
action-reset = Reset
action-change = Change
action-open = Open
action-secure-now = Secure now
action-unlock = Unlock
action-cancel = Cancel
action-confirm = Confirm
action-confirm-reset = Confirm reset
action-close = Close
action-enable = Enable
action-disable = Disable
action-show-codes = Show codes
action-hide-codes = Hide codes
biometric-use-fingerprint = Use fingerprint
biometric-waiting = Waiting for fingerprint…

nav-codes = Codes
nav-settings = Settings

status-syncing = Syncing…
status-connected = Connected
status-2fa-required = 2FA required
status-sync-error = Sync error
token-next-code-label = Next

empty-search-title = No entries matching your search
empty-search-message = Try a different issuer or account name.
empty-vault-title = No codes yet
empty-vault-message = Create a code or import an existing authenticator export.

unlock-title = Storage is locked
unlock-message = Enter the password used to derive the local storage key.
unlock-wrong-password = Wrong password. {$remaining} {$attempts} left; at the limit, local data and the saved Proton session are cleared.
unlock-attempt-one = attempt
unlock-attempt-other = attempts

settings-title = Settings
settings-security = Security
settings-backups = Backups
settings-appearance = Appearance
settings-manage-data = Manage your data
settings-support = Support
settings-about = About Baryon
settings-current-value = Current: {$value}
settings-language = Language
settings-language-detail = Current: {$value}
settings-sync-between-devices = Sync between devices
settings-sync-disabled = Disabled
settings-sync-enabled-for = Enabled for {$username}
settings-sync-enabled-unavailable = Enabled, temporarily unavailable
settings-sync-two-factor-required = Two-factor code required
settings-app-lock = App lock
settings-app-lock-password = Current: Password. Local storage requires this password on startup.
settings-app-lock-fallback = Current: None. Storage uses local fallback key storage.
settings-app-lock-keyring = Current: None. Storage key is kept in Secret Service.
settings-app-lock-unavailable = Current state is unavailable.
settings-biometric-unlock = Fingerprint unlock
settings-biometric-unlock-enabled = Enabled: fingerprint can unlock this device after approval.
settings-biometric-unlock-disabled = Disabled: startup still requires the app-lock password.
settings-biometric-unlock-needs-password = Enable password app lock before adding fingerprint unlock.
settings-biometric-unlock-warning = Password-only unlock is stronger. Fingerprint unlock stores an extra local unlock secret in Secret Service; safety depends on your secret manager and approval prompts.
settings-none = None
settings-password = Password
settings-change-password = Change password
settings-hide-codes = Hide codes
settings-hide-codes-detail = Mask current and next one-time codes on cards.
settings-privacy-protection = Privacy protection
settings-privacy-protection-detail = Hide sensitive content when the window is inactive or minimized.
privacy-overlay-title = Sensitive content hidden
privacy-overlay-message = Baryon is hiding sensitive content while the window is inactive.
settings-automatic-backups = Automatic backups
settings-backup-folder = Backup folder
settings-no-backup-folder = No backup folder selected
settings-backup-retention = Only the last 5 daily backups are kept.
settings-backup-not-configured = Not configured. {$retention}
settings-backup-enabled = Enabled: {$path}. {$retention}
settings-backup-enabled-with-date = Enabled: {$path}. {$date} {$retention}
settings-last-backup-today = Last backup: today.
settings-last-backup-yesterday = Last backup: yesterday.
settings-last-backup-days = Last backup: {$days} days ago.
settings-theme = Theme
settings-theme-automatic = Automatic
settings-theme-dark = Dark
settings-theme-light = Light
settings-digit-style = Digit style
settings-digit-style-plain = Plain
settings-digit-style-boxed = Boxed
settings-animate-code-change = Animate code change
settings-animate-code-change-detail = Fade the current code when a new period starts.
settings-import-detail = Choose an authenticator app export.
settings-export-detail = Save a Proton Authenticator JSON export.
settings-reset-local-data = Reset local data
settings-reset-local-data-detail = Remove local entries, keys, settings, and backup state from this device.
settings-how-to-use = How to use
settings-how-to-use-detail = Open the Baryon project page and documentation.
settings-report-issue = Report an issue
settings-report-issue-detail = Open the Baryon Radicle issue tracker.
settings-view-logs = View logs
settings-view-logs-detail = Open the native log folder containing baryon.log.
settings-storage-key-local-title = Storage key is kept locally
settings-storage-key-local-detail = Local data is encrypted, but Secret Service is safer for storing the encryption key.
about-version = Version {$version}
about-note = Unofficial native authenticator client for Proton Authenticator sync.

status-not-signed-in = Not signed in
status-working = Working
status-auth-error = Auth error
sync-modal-title = Device sync
sync-modal-unlock-title = Unlock Proton keys
sync-device-title = Device sync
sync-intro-detail-1 = Sync codes between devices with Proton's end-to-end encrypted Authenticator sync.
sync-intro-detail-2 = Baryon uses native SRP login. Proton passwords are used only for login/key unlock and are not stored.
sync-sign-in-help = Sign in with your Proton account to enable native sync.
sync-session-error-help = Sign in again after resolving the Proton session error.
sync-two-factor-required = {$account} requires a Proton two-factor code.
sync-two-factor-code = Two-factor code
sync-verify-2fa = Verify 2FA
sync-signed-in = Signed in as {$account}. Session credentials are stored in Secret Service.
sync-running = Sync is running…
sync-disable = Disable sync
sync-now = Sync now
sync-key-unlock-help = Enter your Proton password to unlock account keys for sync. It is kept only in memory for this session.
sync-key-password = Proton password / mailbox password
sync-unlock-keys = Unlock keys
sync-create-account = Create account
sync-sign-in = Sign in
username-or-email-label = Username or email
modal-app-lock-title = App lock
modal-backups-title = Automatic backups
modal-export-title = Set export password
app-lock-help = Set a password that unlocks local encrypted storage on this device.
app-lock-set-password = Set password lock
import-codes-title = Import codes
import-codes-from = Import codes from {$source}
import-no-export-title = No export available
import-protected-file-title = Protected file
import-unsupported = Not supported
import-google-help = Scan a Google Authenticator QR code with the camera, or import a QR image.
import-scanning-camera = Scanning camera…
import-scan-qr-camera = Scan QR with camera
import-cancel-scan = Cancel scan
import-qr-image = Import QR image
import-camera-waiting = Waiting for camera frame…
import-password-message = Your {$source} import file is protected by a password. Enter it to continue.
import-google-instruction-1 = Go to Settings > Transfer accounts > Export accounts.
import-google-instruction-2 = This creates one or more QR codes that can be imported here.
import-twofas-instruction-1 = Go to Settings > 2FAS Backup > Export.
import-twofas-instruction-2 = This creates a 2FAS file that can be imported here.
import-aegis-instruction-1 = Go to Settings > Import & Export > Export.
import-aegis-instruction-2 = This creates a JSON or TXT file that can be imported here.
import-bitwarden-instruction-1 = Go to Settings > Export.
import-bitwarden-instruction-2 = This creates a JSON or CSV file that can be imported here.
import-ente-instruction-1 = Go to Settings > Data > Export codes.
import-ente-instruction-2 = Choose Plain text. This creates a TXT file that can be imported here.
import-lastpass-instruction-1 = Go to Settings > Transfer accounts > Export accounts to file.
import-lastpass-instruction-2 = This creates a JSON file that can be imported here.
import-proton-authenticator-instruction-1 = Go to Settings > Export.
import-proton-authenticator-instruction-2 = This creates a JSON file that can be imported here.
import-proton-pass-instruction-1 = Go to Settings > Export.
import-proton-pass-instruction-2 = Choose ZIP. This creates a ZIP file that can be imported here.
import-authy-instruction-1 = Authy does not currently provide a supported bulk export.
import-authy-instruction-2 = Import your codes manually for now.
import-microsoft-instruction-1 = Microsoft Authenticator does not currently provide a supported bulk export.
import-microsoft-instruction-2 = Import your codes manually for now.
import-hint-twofas = Expected file: .2fas.
import-hint-aegis = Expected file: .json or .txt.
import-hint-bitwarden = Expected file: .json or .csv.
import-hint-ente = Expected file: .txt.
import-hint-google = Use the camera or select PNG/JPEG QR images.
import-hint-lastpass = Expected file: .json.
import-hint-proton-authenticator = Expected file: .json.
import-hint-proton-pass = Expected file: .zip.
import-hint-unsupported = No supported export format.
export-password-help = This password protects only this export file. It is separate from your Proton password and app unlock password.
export-password-label = Export password
confirm-password-label = Confirm password
export-use-password = Use this password
export-without-password = Export without password
backup-folder-label = Backup folder
backup-folder-empty = No backup directory selected
backup-choose-folder = Choose folder
backup-update = Update backups
backup-enable = Enable automatic backups
backup-password-label = Backup password
backup-confirm-password-label = Confirm backup password
backup-run-now = Back up now
backup-disable = Disable backups
add-edit-title = Edit code
add-new-title = New code
add-tab-enter-key = Enter key
add-tab-qr-uri = QR / URI
add-review-imported = Authenticator data imported. Review the details before saving.
add-title-label = Title
add-secret-label = Secret
add-issuer-label = Issuer
add-note-label = Note
add-advanced = Advanced options +
add-digits = Digits
add-time-interval = Time interval
add-algorithm = Algorithm
add-type = Type
add-scan-help = Scan a QR code, choose a QR image, or paste an authenticator URI.
add-start-camera = Start camera
add-choose-qr-image = Choose QR image
add-authenticator-uri-label = Authenticator URI
add-use-uri = Use URI
add-scan-again = Scan again
add-save-code = Save code
delete-title = Delete "{$name}"
delete-warning = Once deleted, this code cannot be recovered from local storage.
reset-title = Reset local data
reset-warning = This permanently removes local authenticator entries, storage keys, settings, and backup state from this device.
reset-danger-warning = Only continue if you have an external backup or accept losing the local data.
fallback-title = Secret Service keyring is unavailable
fallback-message = Fallback mode still encrypts local data, but the storage key is kept locally. Use it only if you accept that weaker key storage model.
fallback-accept = I accept fallback key storage
fatal-title = Baryon could not continue
fatal-help = Open logs for details, then restart Baryon after fixing the underlying problem.

notification-proton-session-restore-failed = Proton session could not be restored. Sign in again to enable sync.

notification-failed-save-setting = Failed to save setting: {$error}

notification-backup-updated = {$message}; encrypted backup updated.

notification-backup-updated-pruned = {$message}; encrypted backup updated and pruned {$count} old backups.

notification-backup-failed = {$message}; automatic backup failed: {$error}

notification-fallback-accepted = Fallback storage key accepted explicitly

notification-opened-project-page = Opened the Baryon project page

notification-opened-issue-tracker = Opened the Baryon Radicle issue tracker

notification-opened-proton-signup = Opened Proton account signup

notification-opened-log-folder = Opened log folder: {$path}

notification-open-log-folder-failed = Could not open log folder: {$error}

notification-entry-not-found = Entry was not found

notification-camera-scan-cancelled = Camera scan cancelled.

notification-scanning-camera = Scanning camera for QR code…

notification-authenticator-data-read = Authenticator data read.

notification-authenticator-data-review = Authenticator data read. Review the details, then save.

notification-could-not-use-authenticator-data = Could not use authenticator data: {$error}

notification-choose-qr-image = Choose a PNG or JPEG QR image.

notification-open-qr-image = Open QR image

notification-file-picker-failed = Could not open file picker: {$error}

notification-qr-dialog-closed = QR image dialog channel closed

notification-qr-image-wrong-extension = {$file}: QR image expects .png, .jpg, or .jpeg.

notification-read-file-failed = failed to read {$file}: {$error}

notification-read-qr-image-failed = Could not read QR image: {$error}

notification-paste-uri-first = Paste an authenticator URI first.

notification-scan-paste-uri = Scan a QR code or paste an authenticator URI.

notification-requesting-camera-access = Requesting camera access…

notification-camera-channel-closed = Camera scan channel closed

notification-storage-not-ready = Storage is not ready

notification-unlock-or-initialize-storage-add = Unlock or initialize storage before adding items

notification-saved-local-entry = Saved local entry

notification-deleted-local-entry = Deleted local entry

notification-local-data-reset = Local app data reset

notification-proton-session-cleared = {$message}; Proton session cleared. Sign in again to sync.

notification-proton-session-clear-failed = {$message}; Proton session clear failed: {$error}

notification-clear-search-before-reorder = Clear search before reordering entries

notification-entry-at-edge = Entry is already at that edge

notification-entries-reordered = Entries reordered

notification-entries-reordered-local-proton = Entries reordered locally and in Proton.

notification-entries-reordered-local-queued = Entries reordered locally. Remote order is queued until unsynced entries are uploaded.

notification-entries-reordered-local-proton-queued = Entries reordered locally. Synced entries were reordered in Proton; remaining local order is queued for unsynced entries.

notification-reorder-proton-failed = Entries reordered locally, but Proton order update failed: {$message}

notification-enter-app-lock-password = Enter the app-lock password

notification-storage-unlocked = Storage unlocked

notification-max-unlock-attempts-reset = Maximum unlock attempts reached; local app data was reset

notification-unlock-failed = Unlock failed: {$error}. Attempts: {$attempts}/{$max}

notification-enter-lock-password = Enter a password before enabling app lock

notification-password-confirmation-mismatch = Password confirmation does not match

notification-password-lock-updated = Password lock updated. Storage was re-encrypted with the password-derived key.
notification-biometric-touch-reader = Touch the fingerprint reader…
notification-biometric-enabled = Fingerprint unlock enabled. Password unlock remains available.
notification-biometric-disabled = Fingerprint unlock disabled.
notification-biometric-unlocked = Storage unlocked with fingerprint.
notification-biometric-failed = Fingerprint failed: {$error}
notification-biometric-requires-password-lock = Enable app lock before enabling fingerprint unlock.
notification-biometric-not-enabled = Fingerprint unlock is not enabled.

notification-proton-sync-started = Proton sync started

notification-proton-sync-already-running = Proton sync is already running

notification-sign-in-proton-before-syncing = Sign in to Proton before syncing

notification-unlock-storage-before-syncing = Unlock local storage before syncing

notification-unlock-storage-before-disabling-sync = Unlock local storage before disabling device sync

notification-sign-in-proton-before-unlocking-keys = Sign in to Proton before unlocking keys

notification-enter-proton-password-unlock-keys = Enter your Proton password to unlock keys

notification-unlocking-proton-keys = Unlocking Proton account keys…

notification-proton-keys-unlocked = Proton account keys unlocked; starting sync…

notification-sync-disabled = Sync disabled

notification-final-sync-did-not-complete = final sync did not complete

notification-remote-session-revoke-did-not-complete = remote session revoke did not complete

notification-disable-sync-failed = Failed to disable sync: {$message}

notification-enter-proton-username = Enter your Proton username or email

notification-signing-in-proton = Signing in to Proton…

notification-proton-session-stored = Proton session stored; starting sync…

notification-enter-proton-2fa-full = Enter the Proton two-factor authentication code.

notification-proton-signin-failed = Proton sign-in failed: {$message}

notification-start-proton-signin-first = Start Proton sign-in first

notification-verifying-proton-2fa = Verifying Proton 2FA…

notification-proton-2fa-accepted = Proton 2FA accepted; starting sync…

notification-proton-2fa-failed = Proton 2FA failed: {$message}

notification-proton-signin-cancelled = Proton sign-in cancelled

notification-device-sync-busy = Device sync is currently busy

notification-code-copied = Code copied to clipboard

notification-sync-key-unlock-required = Enter your Proton password to unlock account keys for sync.

notification-proton-sync-failed = Proton sync failed: {$message}

notification-app-lock-disabled = App lock disabled; storage now uses Secret Service.

notification-storage-key-secured = Storage key moved to Secret Service.

notification-storage-key-secure-failed = Could not secure storage key: {$error}

import-camera-google-only = Camera import is available for Google Authenticator QR codes.

import-camera-point-google = Point the camera at the Google Authenticator QR code.

export-enter-password-or-without = Enter an export password or choose export without password

export-password-confirmation-mismatch = Export password confirmation does not match

export-dialog-closed = Export dialog channel closed

export-success = Exported entries to {$file}

export-write-failed = Failed to write export file: {$error}

backup-use-folder = Use folder

backup-dialog-closed = Backup directory dialog channel closed

backup-choose-folder-first = Choose a backup directory first

backup-enter-password = Enter a backup password before enabling automatic backups

backup-password-mismatch = Backup password confirmation does not match

backup-configured = Automatic encrypted backup configured

backup-disabled-notification = Automatic encrypted backup disabled

backup-written = Encrypted backup written to {$file}. Pruned {$count} old backups.

backup-not-configured-notification = Automatic encrypted backup is not configured

notification-enter-proton-password = Enter your Proton password

notification-enter-proton-2fa = Enter the Proton 2FA code

action-clear-search = Clear search

action-edit = Edit

action-move-up = Move up

action-move-down = Move down

action-delete = Delete

import-action-label = Import

import-dialog-closed = Import dialog channel closed

import-password-required-feedback = Enter the file password to continue.

import-choose-file-again = Choose an import file again.

import-wrong-password-feedback = Failed to import due to wrong password. Please try again.

import-unsupported-source-file = {$source} does not provide a supported import file.

import-file-picker-failed = Could not open file picker: {$error}

import-extension-unsupported = {$file}: {$source} import is not supported.
import-extension-expected = {$file}: {$source} import expects {$extensions}.
import-provider-unsupported = {$file}: {$source} is not supported.
import-read-file-failed = {$file}: failed to read file: {$error}
import-run-detail = Imported {$imported} entries from {$files} file(s). Skipped {$skipped}.
import-run-failed-files = Failed files: {$count}.
import-run-details = Details: {$details}
import-run-examples = Examples: {$examples}
import-notification-success = Imported {$codes}
import-notification-skipped = {$items} skipped
import-notification-failed = {$files} failed
import-empty-selected-file-failed = Codes from the selected file could not be imported
import-empty-files-failed = Codes from {$files} could not be imported
import-empty-nothing-skipped = Nothing to import; {$items} skipped
import-empty-nothing = Nothing to import
import-code-count =
    { $count ->
        [one] 1 code
       *[other] {$count} codes
    }
import-item-count =
    { $count ->
        [one] 1 item
       *[other] {$count} items
    }
import-file-count =
    { $count ->
        [one] 1 file
       *[other] {$count} files
    }
import-failure-needs-password = {$source} needs a password. Enter it and choose the file again.
import-failure-protected-not-supported = {$file}: protected {$source} exports are not supported. Export an unprotected file and try again.
import-failure-wrong-password = Wrong password. Please try again.
import-failure-generic = {$file}: {$error}
import-camera-scan-source = camera scan
add-uri-wrong-tab = Paste authenticator links from the QR / URI tab.
add-google-export-qr-use-import = This is a Google Authenticator export QR. Use Import to add multiple codes.
add-uri-expected = Expected an otpauth:// or steam:// authenticator URI.
option-custom = Custom
option-30-seconds = 30 seconds
option-60-seconds = 60 seconds
sync-summary-primary = Proton sync complete: {$fetched} remote entries fetched, {$upserts} local upserts, {$deletes} local deletes.
sync-summary-remote = Remote changes: {$creates} remote creates, {$updates} remote updates, {$deletes} remote deletes.
sync-summary-reorders = {$count} remote reorder requests replayed.
sync-summary-order-queued = Local order is still queued for unsynced entries.
proton-key-unlock-failed-password = Proton key unlock failed. Check the Proton mailbox password / second password and try again.
proton-password-not-accepted = Proton password was not accepted. Try again.
proton-reauth-required = Proton requires account re-authentication before key sync. Sign in again if this keeps happening.
proton-key-unlock-failed-generic = Proton key unlock failed: {$error}
proton-error-unknown = unknown Proton error
proton-account-fallback = Proton account

camera-error-no-qr-in-image = No authenticator QR code was found in the image.
camera-status-opening-device = Opening camera device…
camera-status-portal-fallback = Camera portal did not return frames. Trying direct camera access…
camera-status-requesting-access = Requesting camera access…
camera-status-connected = Camera connected. Looking for QR code…
camera-status-waiting-frames = Camera stream found. Waiting for frames…
camera-status-receiving-frames = Receiving camera frames: {$size}
camera-error-cancelled = Camera scan was cancelled.
camera-error-no-portal-camera = No camera is available through the desktop portal.
camera-error-timeout = Camera scan timed out before a QR code was found.
camera-error-stream-ended = Camera stream ended before a QR code was found.
camera-error-no-portal-stream = Camera portal did not expose a camera stream.
camera-error-no-device = No camera device was found. In Flatpak, make sure the camera portal is available.
camera-error-linux-only = Camera import is currently available only on Linux.
camera-error-task-failed = Camera scan task failed: {$error}
camera-error-portal-stream-failed = Camera portal stream failed: {$error}
camera-error-open-portal-failed = Failed to open camera portal: {$error}
camera-error-query-portal-failed = Failed to query camera portal: {$error}
camera-error-google-qr-not-found = Camera scan did not find a Google Authenticator QR code. {$details}
camera-error-scan-failed = Camera scan failed. {$details}
