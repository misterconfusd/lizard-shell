#!/usr/bin/env bash
set -e

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$REPO"

echo "🔄 Syncing tracked .config folders..."
for dir in .config/*/; do
    name=$(basename "$dir")
    if [ -d "$HOME/.config/$name" ]; then
        find "$HOME/.config/$name" -maxdepth 3 -not -type l | while read -r src; do
            rel="${src#$HOME/.config/$name}"
            [ -z "$rel" ] && continue
            [ "$rel" = "/last-theme.sh" ] && continue
            dst="$dir${rel#/}"
            if [ -d "$src" ]; then
                mkdir -p "$dst"
            elif [ -f "$src" ]; then
                mkdir -p "$(dirname "$dst")"
                cp -f "$src" "$dst"
            fi
        done
    fi
done

echo "🔄 Syncing tracked .local/bin scripts..."
RUST_BINS=("control-center" "layout-tuner" "niri-titlebar" "theme-studio" "start-menu" "niri-bar")
for file in .local/bin/*; do
    name=$(basename "$file")
    if [[ " ${RUST_BINS[*]} " =~ " ${name} " ]]; then
        continue
    fi
    src="$HOME/.local/bin/$name"
    if [ -f "$src" ] && [ ! -L "$src" ]; then
        cp -a "$src" "$file"
    fi
done

echo "🔄 Syncing Kvantum & qt6ct QSS..."
if [ -d "$HOME/.config/Kvantum/Orchis-solidDark#" ]; then
    mkdir -p "kvantum-themes/Orchis-solidDark#"
    cp -rf "$HOME/.config/Kvantum/Orchis-solidDark#"/* "kvantum-themes/Orchis-solidDark#/"
fi
if [ -f "$HOME/.config/qt6ct/qss/graphite-mocha.qss" ]; then
    cp -f "$HOME/.config/qt6ct/qss/graphite-mocha.qss" "qt6ct-qss/graphite-mocha.qss"
fi

git status -s

if [[ -z $(git status -s) ]]; then
    echo "✅ Everything is already up to date!"
    exit 0
fi

read -rp "Commit message (default: 'Update dotfiles'): " msg
msg=${msg:-"Update dotfiles"}

git add .
git commit -m "$msg"
git push
echo "🚀 Done!"
