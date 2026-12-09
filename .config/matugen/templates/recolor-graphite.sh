#!/usr/bin/env bash
set -e

SRC="$HOME/.themes/Graphite-Mocha"
DST="$HOME/.themes/Graphite-Dynamic"

# Refresh from clean Graphite-Mocha base
rm -rf "$DST"
cp -r "$SRC" "$DST"
sed -i 's/Graphite-Mocha/Graphite-Dynamic/g' "$DST/index.theme"

# Replace Catppuccin Mocha & gray Graphite surfaces inside Graphite-Dynamic with live Matugen colors
find "$DST" -type f \( -name "*.css" -o -name "*.rc" -o -name "gtkrc" -o -name "*.svg" \) -exec sed -i \
    -e 's/#cba6f7/{{colors.primary.default.hex}}/Ig' \
    -e 's/#b4befe/{{colors.primary.default.hex}}/Ig' \
    -e 's/#89b4fa/{{colors.tertiary.default.hex}}/Ig' \
    -e 's/#f5c2e7/{{colors.secondary.default.hex}}/Ig' \
    -e 's/#f38ba8/{{colors.error.default.hex}}/Ig' \
    -e 's/#1e1e2e/{{colors.surface.default.hex}}/Ig' \
    -e 's/#181825/{{colors.surface_container_low.default.hex}}/Ig' \
    -e 's/#11111b/{{colors.surface_container_lowest.default.hex}}/Ig' \
    -e 's/#1e1e2e/{{colors.surface_container_lowest.default.hex}}/Ig' \
    -e 's/#313244/{{colors.surface_container_high.default.hex}}/Ig' \
    -e 's/#45475a/{{colors.surface_container_highest.default.hex}}/Ig' \
    -e 's/#3c3c3c/{{colors.surface_container_low.default.hex}}/Ig' \
    -e 's/#242424/{{colors.surface.default.hex}}/Ig' \
    -e 's/#585b70/{{colors.outline_variant.default.hex}}/Ig' \
    -e 's/#cdd6f4/{{colors.on_surface.default.hex}}/Ig' \
    -e 's/#bac2de/{{colors.on_surface_variant.default.hex}}/Ig' \
    -e 's/#a6adc8/{{colors.outline.default.hex}}/Ig' \
    {} +

# Append your custom flat matte menu, popover & dialog overrides to GTK3 & GTK4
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
menu separator, .menu separator, popover separator {
    background-color: {{colors.surface_container_high.default.hex}};
}
'
echo "$MATTE_OVERRIDES" >> "$DST/gtk-3.0/gtk.css"
echo "$MATTE_OVERRIDES" >> "$DST/gtk-4.0/gtk.css"

# Copy final CSS & assets to ~/.config/gtk-3.0 and ~/.config/gtk-4.0
rm -rf ~/.config/gtk-4.0/assets ~/.config/gtk-4.0/gtk.css ~/.config/gtk-4.0/gtk-dark.css
ln -s "$DST/gtk-4.0/assets" ~/.config/gtk-4.0/assets
cp "$DST/gtk-3.0/gtk.css" ~/.config/gtk-3.0/gtk.css
cp "$DST/gtk-4.0/gtk.css" ~/.config/gtk-4.0/gtk.css
cp "$DST/gtk-4.0/gtk-dark.css" ~/.config/gtk-4.0/gtk-dark.css
chmod u+w ~/.config/gtk-3.0/gtk.css ~/.config/gtk-4.0/gtk.css ~/.config/gtk-4.0/gtk-dark.css

# Reload GTK live
dbus-update-activation-environment GTK_THEME=Graphite-Dynamic 2>/dev/null || true
touch ~/.config/gtk-3.0/gtk.css ~/.config/gtk-4.0/gtk.css
gsettings set org.gnome.desktop.interface gtk-theme 'Adwaita-dark'
sleep 0.1
gsettings set org.gnome.desktop.interface gtk-theme 'Graphite-Dynamic'
gsettings set org.gnome.desktop.interface gtk-theme 'Graphite-Dynamic'
