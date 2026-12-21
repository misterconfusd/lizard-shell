#!/usr/bin/env bash
set -uo pipefail

# Lizard Shell Hybrid GitHub Sync
# Public project + Private personal configuration

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [ -d "$SCRIPT_DIR/.git" ]; then
    PUBLIC_DIR="$SCRIPT_DIR"
else
    PUBLIC_DIR="${LIZARD_PUBLIC_DIR:-$HOME/lizard-shell}"
fi
PRIVATE_DIR="${LIZARD_PRIVATE_DIR:-$HOME/.local/share/lizard-shell-private}"

PUBLIC_REMOTE="https://github.com/misterconfusd/lizard-shell.git"
PRIVATE_REMOTE="https://github.com/misterconfusd/lizard-shell-private.git"

FAILED=0
PUBLIC_RESULT="NOT RUN"
PRIVATE_RESULT="NOT RUN"

notify() {
    if command -v notify-send >/dev/null 2>&1; then
        notify-send -a "Lizard Shell" "$1" "$2" || true
    fi
}

finish() {
    echo
    echo "========== HYBRID SYNC RESULTS =========="
    echo "Public repository:  $PUBLIC_RESULT"
    echo "Private repository: $PRIVATE_RESULT"

    if [ "$FAILED" -eq 0 ]; then
        echo "RESULT: ALL SYNCHRONIZED"
        notify "Hybrid Sync Complete" "Public and private repositories synchronized."
    else
        echo "RESULT: COMPLETED WITH ERRORS"
        notify "Hybrid Sync Failed" "One or more repositories could not synchronize. Check terminal."
    fi

    exit "$FAILED"
}

check_repo() {
    local dir="$1"
    local expected="$2"

    [ -d "$dir/.git" ] || {
        echo "ERROR: Git repository missing: $dir"
        return 1
    }

    local actual
    actual="$(git -C "$dir" remote get-url origin 2>/dev/null)" || {
        echo "ERROR: Missing origin remote in $dir"
        return 1
    }

    if [ "$actual" != "$expected" ]; then
        echo "ERROR: Unexpected origin remote in $dir"
        echo "Expected: $expected"
        echo "Actual:   $actual"
        return 1
    fi

    local branch
    branch="$(git -C "$dir" branch --show-current)"

    if [ "$branch" != "main" ]; then
        echo "ERROR: Expected main branch in $dir, found: $branch"
        return 1
    fi

    return 0
}

sync_push() {
    local label="$1"
    local dir="$2"
    local message="$3"

    echo
    echo "========== $label =========="

    if ! git -C "$dir" diff --cached --quiet; then
        echo "Committing changes..."

        if ! git -C "$dir" commit -m "$message"; then
            echo "ERROR: Commit failed."
            return 1
        fi
    else
        echo "No changes to commit."
    fi

    echo "Pushing to GitHub..."

    if ! git -C "$dir" push origin HEAD:main; then
        echo "ERROR: Push failed."
        return 1
    fi

    echo "$label synchronized successfully."
    return 0
}

# Prevent overlapping sync operations.
LOCK_DIR="${XDG_RUNTIME_DIR:-/tmp}/lizard-hybrid-sync-$UID.lock"

if ! mkdir "$LOCK_DIR" 2>/dev/null; then
    echo "Another hybrid sync may already be running."
    exit 1
fi

trap 'rmdir "$LOCK_DIR" 2>/dev/null || true' EXIT

echo "=========================================="
echo "       LIZARD SHELL HYBRID SYNC"
echo "=========================================="

# Validate both repositories before modifying anything.
if ! check_repo "$PUBLIC_DIR" "$PUBLIC_REMOTE"; then
    FAILED=1
    PUBLIC_RESULT="FAILED"
    finish
fi

if ! check_repo "$PRIVATE_DIR" "$PRIVATE_REMOTE"; then
    FAILED=1
    PRIVATE_RESULT="FAILED"
    finish
fi

# Ensure public exclusions are present.
PUBLIC_IGNORE="$PUBLIC_DIR/.gitignore"

for entry in \
    ".config/niri/contacts.txt" \
    ".config/niri/widget_contacts.txt" \
    ".local/share/applications/mocha-settings.desktop"
do
    if ! grep -Fqx "$entry" "$PUBLIC_IGNORE"; then
        printf '%s\n' "$entry" >> "$PUBLIC_IGNORE"
    fi
done

# ==========================================
# 1. PRIVATE CONFIGURATION
# ==========================================

echo
echo "Preparing private configuration..."

PRIVATE_FILES=(
    config.kdl
    colors.kdl
    contacts.txt
    widget_contacts.txt
    widget_apps.txt
    widgets.conf
    ime.conf
)

PRIVATE_SOURCE="$PUBLIC_DIR/.config/niri"
PRIVATE_TARGET="$PRIVATE_DIR/.config/niri"

PRIVATE_COPY_OK=1

mkdir -p "$PRIVATE_TARGET"

for file in "${PRIVATE_FILES[@]}"; do
    if [ ! -f "$PRIVATE_SOURCE/$file" ]; then
        echo "ERROR: Missing source file: $file"
        PRIVATE_COPY_OK=0
        continue
    fi

    if ! cp -f "$PRIVATE_SOURCE/$file" "$PRIVATE_TARGET/$file"; then
        echo "ERROR: Could not copy $file"
        PRIVATE_COPY_OK=0
    fi
done

if [ "$PRIVATE_COPY_OK" -eq 1 ]; then
    if git -C "$PRIVATE_DIR" add -- \
        .config/niri/config.kdl \
        .config/niri/colors.kdl \
        .config/niri/contacts.txt \
        .config/niri/widget_contacts.txt \
        .config/niri/widget_apps.txt \
        .config/niri/widgets.conf \
        .config/niri/ime.conf
    then
        if sync_push "PRIVATE REPOSITORY" "$PRIVATE_DIR" \
            "Update private Niri configuration"; then
            PRIVATE_RESULT="SUCCESS"
        else
            PRIVATE_RESULT="FAILED"
            FAILED=1
        fi
    else
        PRIVATE_RESULT="FAILED"
        FAILED=1
    fi
else
    PRIVATE_RESULT="FAILED"
    FAILED=1
fi

# ==========================================
# 2. PUBLIC PROJECT
# ==========================================

echo
echo "Preparing public project..."

# Never allow personal files into the public staging area.
git -C "$PUBLIC_DIR" add -A

FORBIDDEN=(
    ".config/niri/contacts.txt"
    ".config/niri/widget_contacts.txt"
    ".local/share/applications/mocha-settings.desktop"
)

PUBLIC_STAGE_OK=1

for file in "${FORBIDDEN[@]}"; do
    if git -C "$PUBLIC_DIR" diff --cached --name-only |
        grep -Fxq "$file"; then
        echo "SECURITY ERROR: Personal file staged: $file"
        PUBLIC_STAGE_OK=0
    fi
done

if [ "$PUBLIC_STAGE_OK" -eq 1 ]; then
    if sync_push "PUBLIC REPOSITORY" "$PUBLIC_DIR" \
        "Update Lizard Shell"; then
        PUBLIC_RESULT="SUCCESS"
    else
        PUBLIC_RESULT="FAILED"
        FAILED=1
    fi
else
    git -C "$PUBLIC_DIR" reset -q -- "${FORBIDDEN[@]}"
    PUBLIC_RESULT="FAILED - SECURITY CHECK"
    FAILED=1
fi

finish
