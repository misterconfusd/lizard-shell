#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

selected=$(zenity --list --checklist \
  --title="Niri Mocha Installer" \
  --text="Select installation options:" \
  --column="Pick" --column="Option" --column="Description" \
  TRUE "PREBUILT_BINS" "Install prebuilt Rust utilities from bin/ to ~/.local/bin" \
  FALSE "FORCE_BUILD" "Force compile Rust utilities from source (installs rustup if needed)" \
  FALSE "SKIP_RUST_APPS" "Skip installing/building Rust utilities" \
  FALSE "SKIP_ICONS" "Skip installing icon themes to /usr/share/icons" \
  FALSE "SKIP_QT_THEMES" "Skip installing Kvantum and qt6ct themes" || true)

[ -z "$selected" ] && exit 0

skip_rust=0
force_build=0
skip_icons=0
skip_qt_themes=0

if [[ "$selected" == *"SKIP_RUST_APPS"* ]]; then
    skip_rust=1
elif [[ "$selected" == *"FORCE_BUILD"* ]]; then
    force_build=1
fi

if [[ "$selected" == *"SKIP_ICONS"* ]]; then
    skip_icons=1
fi

if [[ "$selected" == *"SKIP_QT_THEMES"* ]]; then
    skip_qt_themes=1
fi

exec foot -e bash -c "cd '$REPO_DIR' && SKIP_RUST_APPS=$skip_rust FORCE_BUILD=$force_build SKIP_ICONS=$skip_icons SKIP_QT_THEMES=$skip_qt_themes ./install.sh; echo 'Press Enter to close...'; read -r"
