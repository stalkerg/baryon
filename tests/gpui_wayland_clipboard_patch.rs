// SPDX-License-Identifier: GPL-3.0-only

use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn gpui_wayland_clipboard_uses_patched_serial_lookup() {
    let root = workspace_root();
    let manifest = std::fs::read_to_string(root.join("Cargo.toml"))
        .expect("workspace manifest should be readable");
    assert!(
        manifest.contains("gpui = { path = \"vendor/gpui-0.2.2\" }"),
        "workspace must patch gpui to the local Wayland clipboard fix"
    );

    let serial = std::fs::read_to_string(
        root.join("vendor/gpui-0.2.2/src/platform/linux/wayland/serial.rs"),
    )
    .expect("vendored gpui serial tracker should be readable");
    assert!(
        serial.contains("pub fn get_latest(&self) -> u32"),
        "vendored gpui must expose the upstream get_latest serial helper"
    );

    let client = std::fs::read_to_string(
        root.join("vendor/gpui-0.2.2/src/platform/linux/wayland/client.rs"),
    )
    .expect("vendored gpui Wayland client should be readable");
    assert!(
        client.matches("state.serial_tracker.get_latest()").count() >= 2,
        "Wayland clipboard and primary-selection writes must use the latest input serial"
    );
    assert!(
        !client.contains("let serial = state.serial_tracker.get(SerialKind::KeyPress);"),
        "Wayland clipboard writes must not rely exclusively on KeyPress serials"
    );
}
