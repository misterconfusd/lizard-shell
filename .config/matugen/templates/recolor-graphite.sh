#!/usr/bin/env bash
set -e

SRC="$HOME/.themes/Graphite-Mocha"
CURRENT=$(gsettings get org.gnome.desktop.interface gtk-theme 2>/dev/null | tr -d "'")

if [ "$CURRENT" = "Graphite-Dynamic-A" ]; then
    NEXT="Graphite-Dynamic-B"
    OLD="Graphite-Dynamic-A"
else
    NEXT="Graphite-Dynamic-A"
    OLD="Graphite-Dynamic-B"
fi

DST="$HOME/.themes/$NEXT"

# Build fresh theme folder under the new name
rm -rf "$DST" "$HOME/.themes/Graphite-Dynamic"
cp -r "$SRC" "$DST"
sed -i "s/Graphite-Mocha/$NEXT/g" "$DST/index.theme"

# Recolor all CSS, RC, and SVG assets with live Matugen palette
find "$DST" -type f \( -name "*.css" -o -name "*.rc" -o -name "gtkrc" -o -name "*.svg" \) -exec sed -i \
    -e 's/#cba6f7/{{colors.primary.default.hex}}/Ig' \
    -e 's/#b4befe/{{colors.primary.default.hex}}/Ig' \
    -e 's/#89b4fa/{{colors.tertiary.default.hex}}/Ig' \
    -e 's/#f5c2e7/{{colors.secondary.default.hex}}/Ig' \
    -e 's/#f38ba8/{{colors.error.default.hex}}/Ig' \
    -e 's/#1e1e2e/{{colors.surface_container_lowest.default.hex}}/Ig' \
    -e 's/#181825/{{colors.surface_container_low.default.hex}}/Ig' \
    -e 's/#11111b/{{colors.surface_container_lowest.default.hex}}/Ig' \
    -e 's/#313244/{{colors.surface_container_high.default.hex}}/Ig' \
    -e 's/#45475a/{{colors.surface_container_highest.default.hex}}/Ig' \
    -e 's/#3c3c3c/{{colors.surface_container_low.default.hex}}/Ig' \
    -e 's/#242424/{{colors.surface.default.hex}}/Ig' \
    -e 's/#585b70/{{colors.outline_variant.default.hex}}/Ig' \
    -e 's/#cdd6f4/{{colors.on_surface.default.hex}}/Ig' \
    -e 's/#bac2de/{{colors.on_surface_variant.default.hex}}/Ig' \
    -e 's/#a6adc8/{{colors.outline.default.hex}}/Ig' \
    {} +

MATTE_OVERRIDES='
menu, .menu, .context-menu, popover, popover.background, tooltip, tooltip.background {
    background-color: {{colors.surface_container_low.default.hex}};
    background-image: none;
    color: {{colors.on_surface.default.hex}};
    border: 1px solid {{colors.outline_variant.default.hex}};
}
menu menuitem:hover, .menu menuitem:hover, .context-menu menuitem:hover, popover modelbutton:hover {
    background-color: {{colors.surface_container_high.default.hex}};
    color: {{colors.primary.default.hex}};
}
XfdesktopWindow, XfdesktopWindow > *, .xfdesktop-icon-view {
    background-color: transparent;
    background-image: none;
}
menu separator, .menu separator, popover separator {
    background-color: {{colors.surface_container_high.default.hex}};
}
NemoDesktopWindow,
NemoDesktopWindow > *,
.nemo-desktop.nemo-window,
.nemo-desktop.nemo-window > widget,
.nemo-desktop .view,
.nemo-desktop GtkLayout {
    background-color: transparent;
    background-image: none;
}
'

echo "$MATTE_OVERRIDES" >> "$DST/gtk-3.0/gtk.css"
echo "$MATTE_OVERRIDES" >> "$DST/gtk-4.0/gtk.css"

# Keep a symlink ~/.themes/Graphite-Dynamic -> active theme for root & settings.ini fallback
ln -sfn "$DST" "$HOME/.themes/Graphite-Dynamic"

# Update GTK3 & GTK4 user CSS and settings.ini
rm -rf ~/.config/gtk-4.0/assets ~/.config/gtk-4.0/gtk.css ~/.config/gtk-4.0/gtk-dark.css
ln -s "$DST/gtk-4.0/assets" ~/.config/gtk-4.0/assets
cp -f "$DST/gtk-3.0/gtk.css" ~/.config/gtk-3.0/gtk.css
cp -f "$DST/gtk-4.0/gtk.css" ~/.config/gtk-4.0/gtk.css
cp -f "$DST/gtk-4.0/gtk-dark.css" ~/.config/gtk-4.0/gtk-dark.css
chmod u+w ~/.config/gtk-3.0/gtk.css ~/.config/gtk-4.0/gtk.css ~/.config/gtk-4.0/gtk-dark.css

sed -i "s/^gtk-theme-name=.*/gtk-theme-name=$NEXT/" ~/.config/gtk-3.0/settings.ini ~/.config/gtk-4.0/settings.ini

# Trigger live GTK3/GTK4 repaint across all open windows!
gsettings set org.gnome.desktop.interface gtk-theme "$NEXT"
rm -rf "$HOME/.themes/$OLD"


# Refresh pre-warmed Control Center daemon with new GTK4 colors
if pgrep -f "control-center" >/dev/null 2>&1; then
    pkill -f "control-center" 2>/dev/null || true
    nohup env CC_DAEMON=1 LD_PRELOAD=/usr/lib/libgtk4-layer-shell.so control-center >/dev/null 2>&1 &
fi

# Live hot-reload GTK3/GTK4/Brave windows without restarting them
if command -v gsettings >/dev/null 2>&1; then
    gsettings set org.gnome.desktop.interface gtk-theme "Adwaita" 2>/dev/null || true
    sleep 0.1
    gsettings set org.gnome.desktop.interface gtk-theme "Graphite-Dynamic" 2>/dev/null || true
    gsettings set org.gnome.desktop.interface color-scheme "prefer-dark" 2>/dev/null || true
fi

if [ -f ~/.config/xsettingsd/xsettingsd.conf ]; then
    sed -i 's|^Net/ThemeName .*|Net/ThemeName "Adwaita"|' ~/.config/xsettingsd/xsettingsd.conf
    pkill -HUP xsettingsd 2>/dev/null || true
    sleep 0.1
    sed -i 's|^Net/ThemeName .*|Net/ThemeName "Graphite-Dynamic"|' ~/.config/xsettingsd/xsettingsd.conf
    pkill -HUP xsettingsd 2>/dev/null || (xsettingsd >/dev/null 2>&1 &)
fi

