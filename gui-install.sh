#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export NIRI_REPO_DIR="$REPO_DIR"
export GSK_RENDERER="${GSK_RENDERER:-gl}"

if [ -x "$REPO_DIR/bin/niri-installer" ]; then
    BIN_PATH="$REPO_DIR/bin/niri-installer"
elif command -v niri-installer >/dev/null 2>&1; then
    BIN_PATH="$(command -v niri-installer)"
else
    CACHE_DIR="${NIRI_CARGO_CACHE:-$HOME/.cache/niri-cargo-target}"
    CARGO_TARGET_DIR="$CACHE_DIR" cargo build --release --manifest-path "$REPO_DIR/src/niri-installer/Cargo.toml"
    BIN_PATH="$CACHE_DIR/release/niri-installer"
fi

exec "$BIN_PATH" 2> >(grep -vE 'GtkImage .* reported baselines|vkAcquireNextImageKHR\(\):.*VK_SUBOPTIMAL_KHR' >&2 || true)
