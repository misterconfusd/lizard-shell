#!/usr/bin/env bash
set -e

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

echo "=========================================="
echo "  Niri Catppuccin Mocha Dotfiles Installer"
echo "=========================================="
echo "Which init system are you using?"
echo "  1) systemd (Arch Linux / EndeavourOS / CachyOS)"
echo "  2) dinit   (Artix Linux)"
echo "  3) runit   (Artix Linux)"
echo "  4) openrc  (Artix Linux)"
echo "  5) s6      (Artix Linux)"
read -rp "Enter choice [1-5]: " init_choice

case "$init_choice" in
    1) INIT_SYS="systemd" ;;
    2) INIT_SYS="dinit" ;;
    3) INIT_SYS="runit" ;;
    4) INIT_SYS="openrc" ;;
    5) INIT_SYS="s6" ;;
    *) echo "Invalid choice, defaulting to systemd."; INIT_SYS="systemd" ;;
esac

echo "==> Selected init system: $INIT_SYS"

echo "==> 1. Installing Core Compositor, Bar, Launcher & Terminals..."
sudo pacman -S --needed --noconfirm \
    niri xwayland-satellite xorg-xhost \
    waybar rofi rofimoji foot mako swaybg wl-clipboard xclip wtype

echo "==> 2. Installing File Manager, Media, Screenshot & Recording Tools..."
sudo pacman -S --needed --noconfirm \
    thunar gvfs-mtp tumbler ffmpegthumbnailer xarchiver \
    viewnior mpv grim slurp wf-recorder gcolor3-grim

echo "==> 3. Installing Audio, Brightness, Bluetooth & System Utilities..."
sudo pacman -S --needed --noconfirm \
    pipewire pipewire-pulse pipewire-alsa wireplumber pamixer pavucontrol brightnessctl \
    blueman networkmanager polkit-gnome gnome-keyring libnotify \
    fastfetch fzf bat entr python-pipx python-pillow

echo "==> 4. Installing GTK, Qt & Icon Theme Engines..."
sudo pacman -S --needed --noconfirm \
    gtk-engine-murrine gnome-themes-extra nwg-look \
    qt5ct qt6ct qt6gtk2 qt5-styleplugins kvantum

echo "==> 5. Installing Fonts (JetBrainsMono, GoogleSansCode, DejaVu, Noto)..."
sudo pacman -S --needed --noconfirm \
    ttf-jetbrains-mono-nerd ttf-googlesanscode-nerd \
    ttf-dejavu noto-fonts noto-fonts-emoji

# Optional AUR packages (if paru or yay is installed)
if command -v paru >/dev/null 2>&1; then
    echo "==> 6. Installing AUR packages via paru..."
    paru -S --needed --noconfirm swappy-git satty kvantum-theme-catppuccin-git
elif command -v yay >/dev/null 2>&1; then
    echo "==> 6. Installing AUR packages via yay..."
    yay -S --needed --noconfirm swappy-git satty kvantum-theme-catppuccin-git
fi

echo "==> 7. Backing up existing configs to ~/.config-backup..."
BACKUP_DIR="$HOME/.config-backup-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$BACKUP_DIR" ~/.config ~/.local/bin

for cfg in "$REPO_DIR/.config/"*; do
    name="$(basename "$cfg")"
    [ -e "$HOME/.config/$name" ] && mv "$HOME/.config/$name" "$BACKUP_DIR/"
    cp -r "$cfg" "$HOME/.config/$name"
done

echo "==> 8. Installing Custom Scripts, Themes, Icons & QSS..."
cp -r "$REPO_DIR/.local/bin/"* ~/.local/bin/
chmod +x ~/.local/bin/*

if [ -d "$REPO_DIR/themes/Graphite-Mocha" ]; then
    sudo mkdir -p /usr/share/themes
    sudo cp -r "$REPO_DIR/themes/Graphite-Mocha" /usr/share/themes/
fi

if [ -d "$REPO_DIR/icons" ]; then
    sudo mkdir -p /usr/share/icons
    sudo cp -r "$REPO_DIR/icons/"* /usr/share/icons/
    for idir in /usr/share/icons/Fluent*; do
        [ -d "$idir" ] && sudo gtk-update-icon-cache -f -t "$idir" 2>/dev/null || true
    done
fi

if [ -f "$REPO_DIR/qt6ct-qss/graphite-mocha.qss" ]; then
    sudo mkdir -p /usr/share/qt6ct/qss
    sudo cp "$REPO_DIR/qt6ct-qss/graphite-mocha.qss" /usr/share/qt6ct/qss/
fi

# Replace literal '$HOME' placeholders in copied configs with the user's actual $HOME path
find ~/.config ~/.local/bin -type f -exec sed -i "s|\$HOME|$HOME|g" {} + 2>/dev/null

echo "==> 9. Adapting configs for $INIT_SYS..."
if [ "$INIT_SYS" = "systemd" ]; then
    # On systemd, PipeWire is managed by user services rather than manual spawn-at-startup
    sed -i '/spawn-at-startup "pipewire"/d' ~/.config/niri/config.kdl
    sed -i '/spawn-at-startup "wireplumber"/d' ~/.config/niri/config.kdl
    sed -i '/spawn-at-startup "pipewire-pulse"/d' ~/.config/niri/config.kdl
    systemctl --user enable --now pipewire pipewire-pulse wireplumber 2>/dev/null || true

    # Use systemctl for reboot/poweroff actions
    find ~/.config ~/.local/bin -type f -exec sed -i 's/loginctl reboot/systemctl reboot/g; s/loginctl poweroff/systemctl poweroff/g' {} + 2>/dev/null
else
    # Ensure elogind-based loginctl is used for non-systemd init (dinit/runit/openrc/s6)
    find ~/.config ~/.local/bin -type f -exec sed -i 's/systemctl reboot/loginctl reboot/g; s/systemctl poweroff/loginctl poweroff/g' {} + 2>/dev/null
fi

echo "==> 10. Rebuilding Font Cache..."
fc-cache -fv

echo "Done! Configured for $INIT_SYS. Log out and select Niri to apply everything."
