#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
app_id="dev.stalkerg.Baryon"
data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
applications_dir="$data_home/applications"
icons_dir="$data_home/icons"
desktop_file="$applications_dir/$app_id.desktop"

mkdir -p "$applications_dir"
install -Dm644 "$repo_root/packaging/flatpak/dev.stalkerg.Baryon.desktop" "$desktop_file"

# Make the local development launcher useful too. The Icon and StartupWMClass stay identical
# to the GPUI app_id so KDE can match `cargo run` windows to this desktop entry.
python3 - "$desktop_file" "$repo_root" <<'PY'
from pathlib import Path
import sys
path = Path(sys.argv[1])
repo_root = sys.argv[2]
lines = path.read_text().splitlines()
out = []
seen_exec = False
for line in lines:
    if line.startswith("Exec="):
        out.append(f"Exec=env RUST_LOG=info cargo run --manifest-path {repo_root}/Cargo.toml")
        seen_exec = True
    else:
        out.append(line)
if not seen_exec:
    out.append(f"Exec=env RUST_LOG=info cargo run --manifest-path {repo_root}/Cargo.toml")
path.write_text("\n".join(out) + "\n")
PY

while IFS= read -r -d '' icon; do
  relative="${icon#"$repo_root/packaging/flatpak/icons/"}"
  install -Dm644 "$icon" "$icons_dir/$relative"
done < <(find "$repo_root/packaging/flatpak/icons/hicolor" -type f -name "$app_id.*" -print0)

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f "$icons_dir/hicolor" >/dev/null 2>&1 || true
fi

if command -v kbuildsycoca6 >/dev/null 2>&1; then
  kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
elif command -v kbuildsycoca5 >/dev/null 2>&1; then
  kbuildsycoca5 --noincremental >/dev/null 2>&1 || true
fi

echo "Installed $app_id desktop entry and icons into $data_home"
echo "Restart a running cargo-run Baryon window if KDE already grouped it with the fallback icon."
