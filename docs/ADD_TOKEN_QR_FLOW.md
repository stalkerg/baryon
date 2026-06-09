# Add token QR flow

## Goal

Keep the original Proton Authenticator `New code` modal structure for manual entry, but add an optional QR-based add flow because Baryon already has camera/image QR scanning support.

## Modal structure

Use one modal, not a separate window.

```text
New code                                      X
──────────────────────────────────────────────
[ Enter key ] [ QR / URI ]

Scrollable body:
  Enter key:
    Title
    Secret
    Issuer
    Advanced options

  QR / URI:
    Camera preview
    Status
    Choose image fallback
    Paste otpauth:// or steam:// URI

  Review:
    Parsed Title
    Parsed Issuer
    Secret hidden/filled
    Advanced options

Fixed footer:
  Cancel / Back / Scan again             Save code
```

## Behavior

- The modal can be cancelled/closed at any step.
- Closing or cancelling stops any active camera scan.
- Starting a new Add flow starts with clean state.
- Manual entry remains the default mode and accepts a plain secret only.
- `otpauth://` and `steam://` links are handled only in the `QR / URI` mode.
- Camera access starts only after pressing `Start camera`; entering `QR / URI` mode does not request permissions by itself.
- QR scanning must not add camera preview into the manual form.
- After QR detection, image scanning, or pasted URI, parse the `otpauth://`/`steam://` URI and switch to review instead of saving immediately.
- Review reuses the same form fields and validation as manual add.
- Body scrolls inside the modal; header/footer stay fixed.

## Rationale

The original desktop Proton Authenticator used a modal for `New code` with manual fields and advanced options. This is still the right shape for Baryon. QR support should be an optional mode inside the same modal rather than a separate window or a longer form.
