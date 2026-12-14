#!/usr/bin/env bash
set -euo pipefail

REPO_URL="https://github.com/misterconfusd/niri-mocha-dotfiles.git"
TARGET_DIR="${NIRI_REPO_DIR:-$HOME/.local/share/niri-mocha-dotfiles}"

command -v git >/dev/null 2>&1 || { echo "git is required"; exit 1; }

if [ -d "$TARGET_DIR/.git" ]; then
    git -C "$TARGET_DIR" pull --ff-only
else
    mkdir -p "$(dirname "$TARGET_DIR")"
    git clone --depth=1 "$REPO_URL" "$TARGET_DIR"
fi

cd "$TARGET_DIR"
exec ./gui-install.sh
