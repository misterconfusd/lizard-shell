#!/usr/bin/env bash
set -e

REPO="$HOME/niri-mocha-dotfiles"
cd "$REPO"

echo "🔄 Syncing tracked .config folders..."
for dir in .config/*/; do
    name=$(basename "$dir")
    if [ -d "$HOME/.config/$name" ]; then
        for item in "$HOME/.config/$name"/*; do
            [ -e "$item" ] || continue
            # Skip symlinks (they already point directly to your repo!)
            if [ ! -L "$item" ]; then
                cp -a "$item" "$dir"
            fi
        done
    fi
done

echo "🔄 Syncing tracked .local/bin scripts..."
for file in .local/bin/*; do
    name=$(basename "$file")
    src="$HOME/.local/bin/$name"
    if [ -e "$src" ] && [ ! -L "$src" ]; then
        cp -a "$src" "$file"
    fi
done

git status -s

if [[ -z $(git status -s) ]]; then
    echo "✅ Everything is already up to date!"
    exit 0
fi

read -p "Commit message (default: 'Update dotfiles'): " msg
msg=${msg:-"Update dotfiles"}

git add .
git commit -m "$msg"
git push
echo "🚀 Done!"
