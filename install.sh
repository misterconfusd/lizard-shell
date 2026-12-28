#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

echo "=========================================="
echo "  Lizard Shell Installer"
echo "=========================================="

# 1. Init System Detection
if [ "${INIT_SYS:-}" = "auto" ] || [ -z "${INIT_SYS:-}" ]; then
    if [ -d /run/systemd/system ] || [ "$(cat /proc/1/comm 2>/dev/null || true)" = "systemd" ]; then
        INIT_SYS="systemd"
    elif command -v dinitctl >/dev/null 2>&1 || [ "$(cat /proc/1/comm 2>/dev/null || true)" = "dinit" ]; then
        INIT_SYS="dinit"
    elif command -v s6-svscan >/dev/null 2>&1 || [ -d /run/service ] || [ -d /service ]; then
        INIT_SYS="s6"
    elif command -v runsv >/dev/null 2>&1 || [ -d /run/runit ]; then
        INIT_SYS="runit"
    elif command -v rc-service >/dev/null 2>&1 || [ -d /run/openrc ]; then
        INIT_SYS="openrc"
    fi
fi

case "${INIT_SYS:-}" in
    systemd|dinit|runit|openrc|s6) ;;
    *)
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
            *) echo "Invalid choice, defaulting to dinit."; INIT_SYS="dinit" ;;
        esac
        ;;
esac

echo "==> Selected init system: $INIT_SYS"

# 2. Core Packages
echo "==> 1. Installing Core Compositor, Bar, Launcher & Terminals..."
sudo pacman -S --needed --noconfirm \
    pkgconf base-devel gtk4 gtk4-layer-shell gammastep xsettingsd \
    niri xwayland-satellite xorg-xhost \
    rofi foot udisks2 pacman-contrib xdg-utils swaybg wl-clipboard curl

echo "==> 2. Installing File Manager, Screenshot & Audio/System Essentials..."
sudo pacman -S --needed --noconfirm \
    gvfs-mtp tumbler ffmpegthumbnailer grim slurp \
    pipewire pipewire-pulse pipewire-alsa wireplumber pavucontrol brightnessctl \
    blueman polkit-gnome gnome-keyring libnotify playerctl \
    python-pillow python-gobject

echo "==> 3. Installing GTK, Qt & Core Fonts..."
sudo pacman -S --needed --noconfirm \
    gnome-themes-extra qt6ct kvantum \
    ttf-jetbrains-mono-nerd noto-fonts noto-fonts-emoji

# 3. Optional / AUR Packages
AUR_HELPER=""
if command -v paru >/dev/null 2>&1; then
    AUR_HELPER="paru"
elif command -v yay >/dev/null 2>&1; then
    AUR_HELPER="yay"
fi

read -rp "Install optional desktop tools & AUR extras (xfdesktop, rofimoji, btop, mpv, waypaper, gpu-screen-recorder)? [y/N]: " opt_choice
if [[ "${opt_choice:-N}" =~ ^[Yy]$ ]]; then
    sudo pacman -S --needed --noconfirm \
        xarchiver rofimoji \
        mpv mpv-mpris btop python-pipx qt5ct \
        ttf-googlesanscode-nerd ttf-dejavu

    if ! command -v waypaper >/dev/null 2>&1 && command -v pipx >/dev/null 2>&1; then
        pipx install waypaper || true
    fi

    if [ -n "$AUR_HELPER" ]; then
        "$AUR_HELPER" -S --needed --noconfirm gpu-screen-recorder
    fi
fi

# 4. Safe Config & Script Deployment
echo "==> 4. Backing up existing configs safely to ~/.config-backup..."
BACKUP_DIR="$HOME/.config-backup-$(date +%Y%m%d-%H%M%S)"
BIN_BACKUP_DIR="$HOME/.local-bin-backup-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$BACKUP_DIR" "$BIN_BACKUP_DIR" ~/.config ~/.local/bin ~/.themes ~/Pictures/Wallpapers

install_tree_safe() {
    local src_root="$1"
    local dst_root="$2"
    local backup_root="$3"
    [ -d "$src_root" ] || return 0
    while IFS= read -r -d '' src; do
        local rel="${src#$src_root/}"
        # Skip leftover backup files
        case "$rel" in
            *.bak|*.backup|*~) continue ;;
        esac
        local dst="$dst_root/$rel"
        if [ -d "$src" ]; then
            [ -L "$dst" ] && rm -f "$dst"
            mkdir -p "$dst"
        elif [ -f "$src" ]; then
            [ "$src" -ef "$dst" ] && continue
            [ -L "$dst" ] && rm -f "$dst"
            mkdir -p "$(dirname "$dst")"
            if [ -e "$dst" ] && ! cmp -s "$src" "$dst" 2>/dev/null; then
                mkdir -p "$(dirname "$backup_root/$rel")"
                cp -a "$dst" "$backup_root/$rel"
            fi
            cp -f "$src" "$dst"
        fi
    done < <(find "$src_root" -mindepth 1 -print0)
}

install_tree_safe "$REPO_DIR/.config" "$HOME/.config" "$BACKUP_DIR"

echo "==> 5. Installing Custom Scripts, Themes, Icons, QSS & Wallpapers..."
install_tree_safe "$REPO_DIR/.local/bin" "$HOME/.local/bin" "$BIN_BACKUP_DIR"
find ~/.local/bin -maxdepth 1 -type f -exec chmod +x {} +

if [ -d "$REPO_DIR/wallpapers" ]; then
    cp -rn "$REPO_DIR/wallpapers/"* ~/Pictures/Wallpapers/ 2>/dev/null || true
fi

if [ -d "$REPO_DIR/themes/Graphite-Mocha" ]; then
    cp -rf "$REPO_DIR/themes/Graphite-Mocha" ~/.themes/
    sudo mkdir -p /usr/share/themes
    sudo cp -rf "$REPO_DIR/themes/Graphite-Mocha" /usr/share/themes/
fi

if [ "${SKIP_ICONS:-0}" = "1" ]; then
    echo "   -> Skipping icon installation (SKIP_ICONS=1)"
elif [ -d "$REPO_DIR/icons" ]; then
    sudo mkdir -p /usr/share/icons
    sudo cp -rf "$REPO_DIR/icons/"* /usr/share/icons/
    for idir in /usr/share/icons/Fluent*; do
        [ -d "$idir" ] && sudo gtk-update-icon-cache -f -t "$idir" 2>/dev/null || true
    done
fi

if [ "${SKIP_QT_THEMES:-0}" = "1" ]; then
    echo "   -> Skipping Qt/Kvantum theme installation (SKIP_QT_THEMES=1)"
else
    if [ -d "$REPO_DIR/kvantum-themes" ]; then
        mkdir -p ~/.config/Kvantum
        cp -rf "$REPO_DIR/kvantum-themes/"* ~/.config/Kvantum/
    fi

    if [ -f "$REPO_DIR/qt6ct-qss/graphite-mocha.qss" ]; then
        sudo mkdir -p /usr/share/qt6ct/qss
        sudo cp -f "$REPO_DIR/qt6ct-qss/graphite-mocha.qss" /usr/share/qt6ct/qss/
    fi
fi

# 5. Native Rust Suite Deployment
echo "==> 6. Installing / Building Native Rust Utilities..."
if [ "${SKIP_RUST_APPS:-0}" = "1" ]; then
    echo "   -> Skipping Rust utilities (SKIP_RUST_APPS=1)"
else
    BUILD_DIR="/tmp/niri-cargo-target"
    mkdir -p "$HOME/.local/bin"
    RUST_APPS=(
        "lizard-cc"
        "lizard-settings"
        "lizard-theme"
        "lizard-titlebar"
        "lizard-menu"
        "lizard-bar"
        "lizard-notify"
        "lizard-super"
        "lizard-memboost"
        "lizard-shot"
        "lizard-installer"
        "lizard-files"
    )

    INSTALL_IME=0
    read -rp "Install optional zero-dependency Wayland Input Method (lizard-ime: native Rust Sinhala Phonetic & custom .conf layouts)? [y/N]: " ime_choice
    if [[ "${ime_choice:-N}" =~ ^[Yy]$ ]]; then
        INSTALL_IME=1
        RUST_APPS+=("lizard-ime")
    fi

    INSTALL_WIDGETS=0
    read -rp "Install optional desktop widgets suite (lizard-widgets: Mond clock, audio visualizer, telemetry rings, scratchpad)? [y/N]: " wdg_choice
    if [[ "${wdg_choice:-N}" =~ ^[Yy]$ ]]; then
        INSTALL_WIDGETS=1
        RUST_APPS+=("lizard-widgets")
    fi

    need_build=0
    for app in "${RUST_APPS[@]}"; do
        if [ "${FORCE_BUILD:-0}" = "1" ] || [ ! -x "$REPO_DIR/bin/$app" ]; then
            need_build=1
            break
        fi
    done

    if [ "$need_build" -eq 1 ] && ! command -v cargo >/dev/null 2>&1; then
        echo "   -> Installing Rust toolchain for source build..."
        sudo pacman -S --needed --noconfirm rustup || sudo pacman -S --needed --noconfirm rust
        command -v rustup >/dev/null 2>&1 && rustup default stable 2>/dev/null || true
    fi

    for app in "${RUST_APPS[@]}"; do
        if [ "${FORCE_BUILD:-0}" != "1" ] && [ -x "$REPO_DIR/bin/$app" ]; then
            echo "   -> Installing prebuilt $app..."
            cp -f "$REPO_DIR/bin/$app" "$HOME/.local/bin/$app"
            chmod +x "$HOME/.local/bin/$app"
        elif [ -d "$REPO_DIR/src/$app" ]; then
            echo "   -> Building $app from source..."
            mkdir -p "$BUILD_DIR"
            CARGO_TARGET_DIR="$BUILD_DIR" cargo build --release --manifest-path "$REPO_DIR/src/$app/Cargo.toml"
            cp -f "$BUILD_DIR/release/$app" "$HOME/.local/bin/$app"
            chmod +x "$HOME/.local/bin/$app"
        else
            echo "   -> Warning: $app not found in bin/ or src/"
        fi
    done
    ln -sf "$HOME/.local/bin/lizard-settings" "$HOME/.local/bin/layout-tuner"
    ln -sf "$HOME/.local/bin/lizard-settings" "$HOME/.local/bin/theme-studio"
    mkdir -p "$HOME/.local/share/applications"
    cat << EOF > "$HOME/.local/share/applications/lizard-settings.desktop"
[Desktop Entry]
Type=Application
Name=Settings
GenericName=System Settings
Comment=Official Lizard Shell System & Rice Settings
Exec=$HOME/.local/bin/lizard-settings
Icon=preferences-system
Terminal=false
NoDisplay=false
Categories=Settings;System;
Keywords=Settings;Theme;Layout;Wallpaper;Display;Bar;Storage;Updates;About;
EOF
    cp -f "$HOME/.local/share/applications/lizard-files.desktop" "$HOME/.local/share/applications/lizard-files.desktop" 2>/dev/null || true
    update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
    rm -rf "$BUILD_DIR" "$REPO_DIR"/src/*/target
fi

# 6. Path & Init System Adaptation
if [ "${INSTALL_IME:-0}" = "1" ]; then
    grep -q 'spawn-at-startup "lizard-ime"' ~/.config/niri/config.kdl 2>/dev/null ||         sed -i '/spawn-at-startup "lizard-bar"/a spawn-at-startup "lizard-ime"' ~/.config/niri/config.kdl 2>/dev/null || true
    grep -q 'Ctrl+Space { spawn "lizard-ime" "toggle"; }' ~/.config/niri/config.kdl 2>/dev/null ||         sed -i '/^binds {/a \    Ctrl+Space { spawn "lizard-ime" "toggle"; }' ~/.config/niri/config.kdl 2>/dev/null || true
else
    sed -i '/spawn-at-startup "lizard-ime"/d; /lizard-ime/d' ~/.config/niri/config.kdl 2>/dev/null || true
fi

if [ "${INSTALL_WIDGETS:-0}" = "1" ]; then
    grep -q 'spawn-at-startup "lizard-widgets"' ~/.config/niri/config.kdl 2>/dev/null ||         sed -i '/spawn-at-startup "lizard-bar"/a spawn-at-startup "lizard-widgets"' ~/.config/niri/config.kdl 2>/dev/null || true
    grep -q 'Mod+D { spawn "pkill" "-USR1" "-x" "lizard-widgets"; }' ~/.config/niri/config.kdl 2>/dev/null ||         sed -i '/^binds {/a \    Mod+D { spawn "pkill" "-USR1" "-x" "lizard-widgets"; }' ~/.config/niri/config.kdl 2>/dev/null || true
else
    sed -i '/lizard-widgets/d' ~/.config/niri/config.kdl 2>/dev/null || true
fi

echo "==> 7. Adapting configs for $INIT_SYS..."
find ~/.config ~/.local/bin -type f -exec grep -Iq . {} \; \
    -exec sed -i "s|\$HOME|$HOME|g; s|/home/confusd|$HOME|g" {} + 2>/dev/null || true

if [ "$INIT_SYS" = "systemd" ]; then
    mkdir -p ~/.config/environment.d
    printf 'PATH=%s/.local/bin:/usr/local/sbin:/usr/local/bin:/usr/bin\nXDG_CURRENT_DESKTOP=niri\n' "$HOME" > ~/.config/environment.d/10-lizard-shell.conf
    if [ -f ~/.config/niri/config.kdl ]; then
        grep -q 'dbus-update-activation-environment' ~/.config/niri/config.kdl || \
            sed -i '1i spawn-at-startup "dbus-update-activation-environment" "--systemd" "WAYLAND_DISPLAY" "XDG_CURRENT_DESKTOP" "PATH"
spawn-at-startup "systemctl" "--user" "import-environment" "WAYLAND_DISPLAY" "XDG_CURRENT_DESKTOP" "PATH"' ~/.config/niri/config.kdl
    fi
    sed -i '/spawn-at-startup "pipewire"/d; /spawn-at-startup "wireplumber"/d; /spawn-at-startup "pipewire-pulse"/d' ~/.config/niri/config.kdl 2>/dev/null || true
    systemctl --user enable --now pipewire pipewire-pulse wireplumber 2>/dev/null || true
    find ~/.config ~/.local/bin -type f -exec grep -Iq . {} \; \
        -exec sed -i 's/loginctl reboot/systemctl reboot/g; s/loginctl poweroff/systemctl poweroff/g' {} + 2>/dev/null || true
else
    find ~/.config ~/.local/bin -type f -exec grep -Iq . {} \; \
        -exec sed -i 's/systemctl reboot/loginctl reboot/g; s/systemctl poweroff/loginctl poweroff/g' {} + 2>/dev/null || true
fi

# 7. Matugen Theme & Root Symlinks
echo "==> 8. Initializing Dynamic Matugen Theme & Root Symlinks..."
mkdir -p ~/.config/matugen ~/.config/lizard-shell ~/.themes/Graphite-Dynamic
if ! command -v matugen >/dev/null 2>&1 && [ -n "$AUR_HELPER" ]; then
    "$AUR_HELPER" -S --needed --noconfirm matugen-bin 2>/dev/null || "$AUR_HELPER" -S --needed --noconfirm matugen 2>/dev/null || true
fi
if command -v matugen >/dev/null 2>&1; then
    matugen color hex -m dark "#cba6f7" || true
    echo 'matugen color hex -m dark "#cba6f7"' > ~/.config/matugen/last-theme.sh
fi
if [ ! -f ~/.config/lizard-shell/colors.css ]; then
    cat << 'CSS_EOF' > ~/.config/lizard-shell/colors.css
@define-color base #11111b;
@define-color bg #11111b;
@define-color surface #1e1e2e;
@define-color surface-hi #313244;
@define-color border #45475a;
@define-color text #cdd6f4;
@define-color dim #6c7086;
@define-color blue #cba6f7;
@define-color mauve #cba6f7;
@define-color red #f38ba8;
CSS_EOF
fi

sudo bash -c "
mkdir -p /root/.config /root/.themes
rm -rf /root/.themes/Graphite-Dynamic /root/.config/gtk-3.0 /root/.config/gtk-4.0 /root/.config/qt6ct /root/.config/fontconfig /root/.config/xfce4
ln -s '$HOME/.themes/Graphite-Dynamic' /root/.themes/Graphite-Dynamic
ln -s '$HOME/.config/gtk-3.0' /root/.config/gtk-3.0
ln -s '$HOME/.config/gtk-4.0' /root/.config/gtk-4.0
ln -s '$HOME/.config/qt6ct' /root/.config/qt6ct
ln -s '$HOME/.config/fontconfig' /root/.config/fontconfig
ln -s '$HOME/.config/xfce4' /root/.config/xfce4
"

# 8. D-Bus Notification Service
echo "==> 9. Registering D-Bus Notification Service & Compatibility Shim..."
mkdir -p "$HOME/.local/share/dbus-1/services" "$HOME/.local/bin"
cat << DBUS_EOF > "$HOME/.local/share/dbus-1/services/org.freedesktop.Notifications.service"
[D-BUS Service]
Name=org.freedesktop.Notifications
Exec=$HOME/.local/bin/lizard-notify
DBUS_EOF

cat << 'SHIM_EOF' > "$HOME/.local/bin/makoctl"
#!/usr/bin/env bash
[ "${1:-}" = "reload" ] && exit 0
exec "$HOME/.local/bin/lizard-notify" "$@"
SHIM_EOF
chmod +x "$HOME/.local/bin/makoctl"

# 9. Font Cache

echo "==> 10. Rebuilding Font Cache..."
fc-cache -fv
echo "✅ Done! Configured for $INIT_SYS. Log out and select Niri to apply everything."
