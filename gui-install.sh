#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

selected=$(zenity --list --checklist \
  --title="Niri Mocha Installer" \
  --text="Select installation options:" \
  --column="Pick" --column="Option" --column="Description" \
  TRUE "PREBUILT_BINS" "Install prebuilt Rust utilities from bin/ to ~/.local/bin" \
  FALSE "FORCE_BUILD" "Force compile Rust utilities from source (installs rustup if needed)" \
  FALSE "SKIP_RUST_APPS" "Skip installing/building Rust utilities" || true)

[ -z "$selected" ] && exit 0

skip_rust=0
force_build=0

if [[ "$selected" == *"SKIP_RUST_APPS"* ]]; then
    skip_rust=1
elif [[ "$selected" == *"FORCE_BUILD"* ]]; then
    force_build=1
fi

exec foot -e bash -c "cd '$REPO_DIR' && SKIP_RUST_APPS=$skip_rust FORCE_BUILD=$force_build ./install.sh; echo 'Press Enter to close...'; read -r"
