// SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};
use std::process::Command;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn cargo_metadata_has_no_proton_sdk_rs2_package_or_path() {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--locked", "--format-version", "1"])
        .current_dir(workspace_root())
        .output()
        .expect("cargo metadata should run");

    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let metadata = String::from_utf8(output.stdout).expect("cargo metadata is utf-8");
    assert!(
        !metadata.contains("\"name\":\"proton-sdk-rs2\""),
        "proton-sdk-rs2 must not be part of the Cargo graph"
    );
    assert!(
        !metadata.contains("../proton-sdk-rs2"),
        "Cargo graph must not reference the sibling proton-sdk-rs2 checkout"
    );
}

#[test]
fn manifests_have_no_proton_sdk_rs2_path_dependency() {
    let root = workspace_root();
    let mut files = vec![
        root.join("Cargo.toml"),
        root.join("packaging/flatpak/com.proton.AuthenticatorGPUI.yml"),
    ];
    collect_crate_manifests(&root.join("crates"), &mut files);

    for file in files {
        let text = std::fs::read_to_string(&file)
            .unwrap_or_else(|error| panic!("failed to read {}: {error}", file.display()));
        assert!(
            !text.contains("../proton-sdk-rs2"),
            "{} references the sibling SDK checkout",
            file.display()
        );
        assert!(
            !text.contains("proton-sdk-rs2 = { path"),
            "{} declares a proton-sdk-rs2 path dependency",
            file.display()
        );
    }
}

fn collect_crate_manifests(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("crates directory should exist") {
        let entry = entry.expect("crate directory entry should be readable");
        let path = entry.path().join("Cargo.toml");
        if path.exists() {
            files.push(path);
        }
    }
}
