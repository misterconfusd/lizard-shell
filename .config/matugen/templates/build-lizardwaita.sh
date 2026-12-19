#!/usr/bin/env bash
set -e

CUR=$(gsettings get org.gnome.desktop.interface gtk-theme 2>/dev/null | tr -d "'")
if [ "$CUR" = "GTK-Lizardwaita-A" ]; then
    NEXT="GTK-Lizardwaita-B"; OLD="GTK-Lizardwaita-A"
else
    NEXT="GTK-Lizardwaita-A"; OLD="GTK-Lizardwaita-B"
fi

DST="$HOME/.themes/$NEXT"
rm -rf "$DST" "$HOME/.themes/GTK-Lizardwaita"
mkdir -p "$DST/gtk-2.0" "$DST/gtk-3.0" "$DST/gtk-4.0"

cat << IDX > "$DST/index.theme"
[Desktop Entry]
Type=X-GNOME-Metatheme
Name=$NEXT
Comment=GTK-Lizardwaita — Native Matugen-Reactive GTK2/3/4 & Libadwaita Theme
Encoding=UTF-8

[X-GNOME-Metatheme]
GtkTheme=$NEXT
MetacityTheme=$NEXT
IconTheme=Fluent-dark
CursorTheme=Adwaita
ButtonLayout=close,minimize,maximize:menu
IDX

cat << 'RC2' > "$DST/gtk-2.0/gtkrc"
gtk-color-scheme = "bg_color:{{colors.surface_container_lowest.default.hex}}\nfg_color:{{colors.on_surface.default.hex}}\nbase_color:{{colors.surface_container_low.default.hex}}\ntext_color:{{colors.on_surface.default.hex}}\nselected_bg_color:{{colors.primary.default.hex}}\nselected_fg_color:{{colors.on_primary.default.hex}}\ntooltip_bg_color:{{colors.surface_container_high.default.hex}}\ntooltip_fg_color:{{colors.on_surface.default.hex}}"
style "lizard-default" {
  bg[NORMAL] = @bg_color
  bg[PRELIGHT] = "{{colors.surface_container_high.default.hex}}"
  bg[ACTIVE] = "{{colors.surface_container_highest.default.hex}}"
  bg[SELECTED] = @selected_bg_color
  bg[INSENSITIVE] = @bg_color
  fg[NORMAL] = @fg_color
  fg[PRELIGHT] = @fg_color
  fg[ACTIVE] = @fg_color
  fg[SELECTED] = @selected_fg_color
  fg[INSENSITIVE] = "{{colors.outline.default.hex}}"
  base[NORMAL] = @base_color
  base[PRELIGHT] = "{{colors.surface_container_high.default.hex}}"
  base[ACTIVE] = @selected_bg_color
  base[SELECTED] = @selected_bg_color
  text[NORMAL] = @text_color
  text[PRELIGHT] = @text_color
  text[ACTIVE] = @selected_fg_color
  text[SELECTED] = @selected_fg_color
}
class "GtkWidget" style "lizard-default"
RC2
echo "Chunk 1 applied: Created GTK-Lizardwaita index.theme & GTK2 engine!"

cat << 'CSS' > "$DST/gtk-3.0/gtk.css"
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
@define-color sidebar_bg_color {{colors.surface_container_lowest.default.hex}};
@define-color sidebar_fg_color {{colors.on_surface.default.hex}};
@define-color theme_bg_color @window_bg_color;
@define-color theme_fg_color @window_fg_color;
@define-color theme_base_color @view_bg_color;
@define-color theme_text_color @view_fg_color;
@define-color theme_selected_bg_color @accent_bg_color;
@define-color theme_selected_fg_color @accent_fg_color;
@define-color borders {{colors.outline_variant.default.hex}};

* { outline-color: alpha(@accent_color, 0.55); outline-offset: -2px; }
window, .background { background-color: @window_bg_color; color: @window_fg_color; }
headerbar, .titlebar { background-color: @headerbar_bg_color; background-image: none; color: @headerbar_fg_color; border-bottom: 1px solid @headerbar_border_color; box-shadow: none; padding: 4px 8px; }
headerbar button.titlebutton { min-width: 24px; min-height: 24px; border-radius: 9999px; background: alpha(@window_fg_color, 0.08); }
headerbar button.titlebutton:hover { background: @accent_bg_color; color: @accent_fg_color; }
.view, textview, iconview, treeview { background-color: @view_bg_color; color: @view_fg_color; }
.view:selected, treeview:selected, row:selected, flowboxchild:selected { background-color: @accent_bg_color; color: @accent_fg_color; border-radius: 10px; }
.sidebar, placessidebar, stacksidebar { background-color: @sidebar_bg_color; color: @sidebar_fg_color; border-right: 1px solid @borders; }
.sidebar row:selected, placessidebar row:selected { background-color: alpha(@accent_bg_color, 0.22); color: @accent_color; border-radius: 10px; }
button { background-color: {{colors.surface_container_high.default.hex}}; background-image: none; color: @window_fg_color; border: 1px solid @borders; border-radius: 9999px; padding: 5px 14px; box-shadow: none; transition: all 140ms ease; }
button:hover { background-color: {{colors.surface_container_highest.default.hex}}; border-color: @accent_color; }
button:checked, button.suggested-action { background-color: @accent_bg_color; color: @accent_fg_color; border-color: @accent_bg_color; font-weight: 700; }
button.destructive-action { background-color: @destructive_bg_color; color: @destructive_fg_color; border-color: @destructive_bg_color; }
entry, spinbutton, searchbar > revealer > box { background-color: {{colors.surface_container.default.hex}}; color: @window_fg_color; border: 1px solid @borders; border-radius: 12px; padding: 5px 10px; box-shadow: none; }
entry:focus { border-color: @accent_color; box-shadow: 0 0 0 2px alpha(@accent_color, 0.25); }
switch { background-color: {{colors.surface_container_highest.default.hex}}; border: 1px solid @borders; border-radius: 9999px; min-width: 42px; min-height: 22px; }
switch:checked { background-color: @accent_bg_color; border-color: @accent_bg_color; }
switch slider { background-color: @window_fg_color; border-radius: 9999px; min-width: 18px; min-height: 18px; margin: 1px; }
switch:checked slider { background-color: @accent_fg_color; }
check, radio { background-color: {{colors.surface_container.default.hex}}; border: 1.5px solid @borders; min-width: 16px; min-height: 16px; }
check { border-radius: 5px; } radio { border-radius: 9999px; }
check:checked, radio:checked { background-color: @accent_bg_color; border-color: @accent_bg_color; color: @accent_fg_color; }
scale trough, progressbar trough { background-color: {{colors.surface_container_highest.default.hex}}; border-radius: 9999px; min-height: 6px; }
scale highlight, progressbar progress { background-color: @accent_bg_color; border-radius: 9999px; }
scale slider { background-color: @accent_bg_color; border: 2px solid @window_bg_color; border-radius: 9999px; min-width: 16px; min-height: 16px; }
notebook > header { background-color: @headerbar_bg_color; border-bottom: 1px solid @borders; }
notebook > header tab { padding: 6px 14px; border-radius: 9999px; margin: 3px; color: {{colors.on_surface_variant.default.hex}}; }
notebook > header tab:checked { background-color: @accent_bg_color; color: @accent_fg_color; font-weight: 700; }
menu, .menu, .context-menu, popover, popover.background, tooltip, tooltip.background { background-color: @popover_bg_color; background-image: none; color: @popover_fg_color; border: 1px solid @borders; border-radius: 14px; padding: 4px; box-shadow: 0 8px 24px rgba(0,0,0,0.42); }
menuitem, modelbutton { border-radius: 10px; padding: 5px 10px; }
menuitem:hover, modelbutton:hover { background-color: alpha(@accent_bg_color, 0.22); color: @accent_color; }
scrollbar slider { background-color: alpha(@window_fg_color, 0.25); border-radius: 9999px; min-width: 6px; min-height: 6px; }
scrollbar slider:hover { background-color: @accent_bg_color; }
XfdesktopWindow, XfdesktopWindow > *, .xfdesktop-icon-view, NemoDesktopWindow, .nemo-desktop .view { background-color: transparent; background-image: none; }
CSS
echo "Chunk 2 applied: Complete GTK3/4/Libadwaita stylesheet added to build-lizardwaita.sh!"

cp -f "$DST/gtk-3.0/gtk.css" "$DST/gtk-4.0/gtk.css"
cp -f "$DST/gtk-3.0/gtk.css" "$DST/gtk-4.0/gtk-dark.css"
ln -sfn "$DST" "$HOME/.themes/GTK-Lizardwaita"

rm -rf ~/.config/gtk-3.0/assets ~/.config/gtk-4.0/assets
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
rm -rf "$HOME/.themes/$OLD" "$HOME/.themes/Graphite-Dynamic"*
