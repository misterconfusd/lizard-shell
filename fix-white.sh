#!/usr/bin/env bash
set -e

mkdir -p ~/.config/niri
if [ -f ~/.config/niri/config.kdl ]; then
    sed -i '/window-rule/,/}/ { /blur/d; /background-effect/d; }' ~/.config/niri/config.kdl
fi

mkdir -p ~/.config/gtk-3.0 ~/.config/gtk-4.0
cat << 'GTK' > ~/.config/gtk-3.0/settings.ini
[Settings]
gtk-application-prefer-dark-theme=1
GTK
cp -f ~/.config/gtk-3.0/settings.ini ~/.config/gtk-4.0/settings.ini

gsettings set org.gnome.desktop.interface color-scheme 'prefer-dark' 2>/dev/null || true
echo "Fixed! Rebooting or restarting Niri..."
pkill -9 niri 2>/dev/null || true
