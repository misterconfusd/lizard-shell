#!/usr/bin/env bash
set -e

SRC="$HOME/.themes/Graphite-Mocha"
CURRENT=$(gsettings get org.gnome.desktop.interface gtk-theme 2>/dev/null | tr -d "'")
if [ "$CURRENT" = "Graphite-Dynamic-A" ]; then
    NEXT="Graphite-Dynamic-B"; OLD="Graphite-Dynamic-A"
else
    NEXT="Graphite-Dynamic-A"; OLD="Graphite-Dynamic-B"
fi

DST="$HOME/.themes/$NEXT"
rm -rf "$DST" "$HOME/.themes/Graphite-Dynamic"
cp -r "$SRC" "$DST"
sed -i "s/Graphite-Mocha/$NEXT/g" "$DST/index.theme"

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

LIBADWAITA_DEFS='
@define-color accent_color {{colors.primary.default.hex}};
@define-color accent_bg_color {{colors.primary.default.hex}};
@define-color accent_fg_color {{colors.on_primary.default.hex}};
@define-color destructive_color {{colors.error.default.hex}};
@define-color destructive_bg_color {{colors.error.default.hex}};
@define-color destructive_fg_color {{colors.on_error.default.hex}};
@define-color window_bg_color {{colors.surface_container_lowest.default.hex}};
@define-color window_fg_color {{colors.on_surface.default.hex}};
@define-color view_bg_color {{colors.surface_container_low.default.hex}};
@define-color view_fg_color {{colors.on_surface.default.hex}};
@define-color headerbar_bg_color {{colors.surface_container_low.default.hex}};
@define-color headerbar_fg_color {{colors.on_surface.default.hex}};
@define-color headerbar_border_color {{colors.outline_variant.default.hex}};
@define-color card_bg_color {{colors.surface_container.default.hex}};
@define-color card_fg_color {{colors.on_surface.default.hex}};
@define-color popover_bg_color {{colors.surface_container_low.default.hex}};
@define-color popover_fg_color {{colors.on_surface.default.hex}};
@define-color dialog_bg_color {{colors.surface_container_low.default.hex}};
@define-color dialog_fg_color {{colors.on_surface.default.hex}};
@define-color sidebar_bg_color {{colors.surface_container_lowest.default.hex}};
@define-color sidebar_fg_color {{colors.on_surface.default.hex}};
menu, .menu, .context-menu, popover, popover.background, tooltip, tooltip.background {
    background-color: {{colors.surface_container_low.default.hex}}; background-image: none;
    color: {{colors.on_surface.default.hex}}; border: 1px solid {{colors.outline_variant.default.hex}};
}
menu menuitem:hover, .menu menuitem:hover, .context-menu menuitem:hover, popover modelbutton:hover {
    background-color: {{colors.surface_container_high.default.hex}}; color: {{colors.primary.default.hex}};
}
XfdesktopWindow, XfdesktopWindow > *, .xfdesktop-icon-view, NemoDesktopWindow, .nemo-desktop .view {
    background-color: transparent; background-image: none;
}
'

echo "$LIBADWAITA_DEFS" >> "$DST/gtk-3.0/gtk.css"
echo "$LIBADWAITA_DEFS" >> "$DST/gtk-4.0/gtk.css"
echo "$LIBADWAITA_DEFS" >> "$DST/gtk-4.0/gtk-dark.css"
ln -sfn "$DST" "$HOME/.themes/Graphite-Dynamic"

rm -rf ~/.config/gtk-3.0/assets ~/.config/gtk-4.0/assets
ln -sfn "$DST/gtk-3.0/assets" ~/.config/gtk-3.0/assets
ln -sfn "$DST/gtk-4.0/assets" ~/.config/gtk-4.0/assets
cp -f "$DST/gtk-3.0/gtk.css" ~/.config/gtk-3.0/gtk.css
cp -f "$DST/gtk-4.0/gtk.css" ~/.config/gtk-4.0/gtk.css
cp -f "$DST/gtk-4.0/gtk-dark.css" ~/.config/gtk-4.0/gtk-dark.css
chmod u+w ~/.config/gtk-3.0/gtk.css ~/.config/gtk-4.0/gtk.css ~/.config/gtk-4.0/gtk-dark.css

sed -i "s/^gtk-theme-name=.*/gtk-theme-name=$NEXT/" ~/.config/gtk-3.0/settings.ini ~/.config/gtk-4.0/settings.ini
[ -f ~/.gtkrc-2.0 ] && sed -i "s/^gtk-theme-name=.*/gtk-theme-name=\"$NEXT\"/" ~/.gtkrc-2.0

gsettings set org.gnome.desktop.interface gtk-theme "$NEXT" 2>/dev/null || true
gsettings set org.gnome.desktop.interface color-scheme "prefer-dark" 2>/dev/null || true
if [ -f ~/.config/xsettingsd/xsettingsd.conf ]; then
    sed -i "s|^Net/ThemeName .*|Net/ThemeName \"$NEXT\"|" ~/.config/xsettingsd/xsettingsd.conf
    pkill -HUP xsettingsd 2>/dev/null || (xsettingsd >/dev/null 2>&1 &)
fi
rm -rf "$HOME/.themes/$OLD"
