#!/usr/bin/env bash
set -e

SRC="$HOME/.themes/Graphite-Dark"
CUR=$(gsettings get org.gnome.desktop.interface gtk-theme 2>/dev/null | tr -d "'")
if [ "$CUR" = "GTK-Lizardwaita-A" ]; then NEXT="GTK-Lizardwaita-B"; OLD="GTK-Lizardwaita-A"; else NEXT="GTK-Lizardwaita-A"; OLD="GTK-Lizardwaita-B"; fi
DST="$HOME/.themes/$NEXT"

rm -rf "$DST" "$HOME/.themes/GTK-Lizardwaita"
cp -r "$SRC" "$DST"
sed -i "s/Graphite-Dark/$NEXT/g" "$DST/index.theme"

find "$DST" -type f \( -name "*.css" -o -name "*.rc" -o -name "gtkrc" -o -name "*.svg" \) -exec sed -i \
    -e 's/#212121/{{colors.surface_container_lowest.default.hex}}/Ig' \
    -e 's/#242424/{{colors.surface_container_low.default.hex}}/Ig' \
    -e 's/#2c2c2c/{{colors.surface_container.default.hex}}/Ig' \
    -e 's/#3c3c3c/{{colors.surface_container_high.default.hex}}/Ig' \
    -e 's/#4b4b4b/{{colors.surface_container_highest.default.hex}}/Ig' \
    -e 's/#e0e0e0/{{colors.on_surface.default.hex}}/Ig' \
    -e 's/#c7c7c7/{{colors.on_surface_variant.default.hex}}/Ig' \
    -e 's/#ce93d8/{{colors.primary.default.hex}}/Ig' \
    -e 's/#2196f3/{{colors.primary.default.hex}}/Ig' \
    -e 's/#fdd633/{{colors.secondary.default.hex}}/Ig' \
    -e 's/#81c995/{{colors.tertiary.default.hex}}/Ig' \
    -e 's/#f28b82/{{colors.error.default.hex}}/Ig' \
    {} +

OVERRIDES='
button { border: none; box-shadow: none; background-image: none; }
button:checked, button.suggested-action { background-color: alpha({{colors.primary.default.hex}}, 0.16); color: {{colors.primary.default.hex}}; font-weight: 700; }
.view:selected, treeview:selected, iconview:selected, row:selected, placessidebar row:selected { background-color: alpha({{colors.primary.default.hex}}, 0.14); color: {{colors.primary.default.hex}}; font-weight: 700; }
menu decoration, .menu decoration, popover decoration, tooltip decoration { background-color: transparent; box-shadow: none; border: none; }
XfdesktopWindow, XfdesktopWindow > *, .xfdesktop-icon-view, NemoDesktopWindow, .nemo-desktop .view { background-color: transparent; background-image: none; }
'
printf '%s\n' "$OVERRIDES" >> "$DST/gtk-3.0/gtk.css"
printf '%s\n' "$OVERRIDES" >> "$DST/gtk-4.0/gtk.css"
printf '%s\n' "$OVERRIDES" >> "$DST/gtk-4.0/gtk-dark.css"
ln -sfn "$DST" "$HOME/.themes/GTK-Lizardwaita"

rm -rf ~/.config/gtk-3.0/assets ~/.config/gtk-4.0/assets
ln -sfn "$DST/gtk-3.0/assets" ~/.config/gtk-3.0/assets
ln -sfn "$DST/gtk-4.0/assets" ~/.config/gtk-4.0/assets
cp -f "$DST/gtk-3.0/gtk.css" ~/.config/gtk-3.0/gtk.css
cp -f "$DST/gtk-4.0/gtk.css" ~/.config/gtk-4.0/gtk.css
cp -f "$DST/gtk-4.0/gtk-dark.css" ~/.config/gtk-4.0/gtk-dark.css
chmod u+w ~/.config/gtk-3.0/gtk.css ~/.config/gtk-4.0/gtk.css ~/.config/gtk-4.0/gtk-dark.css

for f in ~/.config/gtk-3.0/settings.ini ~/.config/gtk-4.0/settings.ini; do [ -f "$f" ] && sed -i "s/^gtk-theme-name=.*/gtk-theme-name=$NEXT/" "$f"; done
[ -f ~/.gtkrc-2.0 ] && sed -i "s/^gtk-theme-name=.*/gtk-theme-name=\"$NEXT\"/" ~/.gtkrc-2.0
gsettings set org.gnome.desktop.interface gtk-theme "$NEXT" 2>/dev/null || true
gsettings set org.gnome.desktop.interface color-scheme "prefer-dark" 2>/dev/null || true
if [ -f ~/.config/xsettingsd/xsettingsd.conf ]; then
    sed -i "s|^Net/ThemeName .*|Net/ThemeName \"$NEXT\"|" ~/.config/xsettingsd/xsettingsd.conf
    pkill -HUP xsettingsd 2>/dev/null || (xsettingsd >/dev/null 2>&1 &)
fi
rm -rf "$HOME/.themes/$OLD"
