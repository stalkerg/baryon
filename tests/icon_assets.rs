// SPDX-License-Identifier: GPL-3.0-only

use std::fs;
use std::path::PathBuf;

const ICON_SIZES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn baryon_app_icon_uses_three_quark_motif() {
    let svg_path =
        repo_root().join("packaging/flatpak/icons/hicolor/scalable/apps/dev.stalkerg.Baryon.svg");
    let svg = fs::read_to_string(svg_path).expect("scalable app icon should exist");

    assert!(svg.contains("<title id=\"title\">Baryon</title>"));
    assert!(svg.contains("Three quarks connected by a Y-shaped strong-force flux tube"));
    assert!(svg.contains("id=\"fluxTop\""));
    assert!(svg.contains("id=\"fluxLeft\""));
    assert!(svg.contains("id=\"fluxRight\""));
    assert!(svg.contains("#6d4aff"));
    assert!(svg.contains("#f1c77a"));
}

#[test]
fn hicolor_png_icons_exist_at_expected_sizes() {
    for size in ICON_SIZES {
        let icon_path = repo_root().join(format!(
            "packaging/flatpak/icons/hicolor/{size}x{size}/apps/dev.stalkerg.Baryon.png"
        ));
        let bytes = fs::read(&icon_path)
            .unwrap_or_else(|error| panic!("{} should be readable: {error}", icon_path.display()));

        assert_eq!(&bytes[0..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(u32::from_be_bytes(bytes[16..20].try_into().unwrap()), size);
        assert_eq!(u32::from_be_bytes(bytes[20..24].try_into().unwrap()), size);
    }
}

#[test]
fn flatpak_manifest_installs_hicolor_icon_set() {
    let manifest_path = repo_root().join("packaging/flatpak/dev.stalkerg.Baryon.yml");
    let manifest = fs::read_to_string(manifest_path).expect("Flatpak manifest should exist");

    assert!(manifest.contains("path: icons"));
    assert!(manifest.contains("find icons/hicolor -type f -name 'dev.stalkerg.Baryon.*'"));
}

#[test]
fn desktop_entry_matches_gpui_app_id_for_kde_icon_lookup() {
    let desktop_path = repo_root().join("packaging/flatpak/dev.stalkerg.Baryon.desktop");
    let desktop = fs::read_to_string(desktop_path).expect("desktop entry should exist");

    assert!(desktop.contains("Icon=dev.stalkerg.Baryon"));
    assert!(desktop.contains("StartupWMClass=dev.stalkerg.Baryon"));
}

#[test]
fn dev_desktop_asset_installer_registers_icons_for_cargo_run() {
    let script_path = repo_root().join("scripts/install-dev-desktop-assets.sh");
    let script = fs::read_to_string(script_path).expect("dev desktop asset installer should exist");

    assert!(script.contains("XDG_DATA_HOME"));
    assert!(script.contains("applications"));
    assert!(script.contains("icons/hicolor"));
    assert!(script.contains("kbuildsycoca6"));
    assert!(script.contains("cargo run --manifest-path"));
}
