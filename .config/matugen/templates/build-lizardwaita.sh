#!/usr/bin/env bash
set -e

CFG="$HOME/.config/lizard-settings.conf"
get_v() { grep -E "^$1=" "$CFG" 2>/dev/null | head -n1 | cut -d= -f2 | tr -d ' ' || echo "$2"; }
WIN_R=$(get_v app_win_r 10); WIN_R=${WIN_R:-10}
CARD_R=$(get_v app_card_r 10); CARD_R=${CARD_R:-10}
BTN_R=$(get_v app_btn_r 8); BTN_R=${BTN_R:-8}
BW=$(get_v app_bw 1); BW=${BW:-1}
PAD=$(get_v app_pad 8); PAD=${PAD:-8}
SB_W=$(get_v app_sb 6); SB_W=${SB_W:-6}
SB_R=$(get_v app_sb_r 3); SB_R=${SB_R:-3}
POP_R=$(get_v pop_r 12); POP_R=${POP_R:-12}
POP_BW=$(get_v pop_bw 1); POP_BW=${POP_BW:-1}
PAD_V=$(( PAD / 2 )); [ "$PAD_V" -lt 2 ] && PAD_V=2

CUR=$(gsettings get org.gnome.desktop.interface gtk-theme 2>/dev/null | tr -d "'")
if [ "$CUR" = "GTK-Lizardwaita-A" ]; then NEXT="GTK-Lizardwaita-B"; OLD="GTK-Lizardwaita-A"; else NEXT="GTK-Lizardwaita-A"; OLD="GTK-Lizardwaita-B"; fi
DST="$HOME/.themes/$NEXT"
rm -rf "$DST" "$HOME/.themes/GTK-Lizardwaita"
mkdir -p "$DST/gtk-2.0" "$DST/gtk-3.0" "$DST/gtk-4.0"

printf '[Desktop Entry]\nType=X-GNOME-Metatheme\nName=%s\nComment=GTK-Lizardwaita Matugen Theme\nEncoding=UTF-8\n[X-GNOME-Metatheme]\nGtkTheme=%s\nMetacityTheme=%s\nIconTheme=Papirus-Dark\nCursorTheme=Vimix-cursors\n' "$NEXT" "$NEXT" "$NEXT" > "$DST/index.theme"
printf 'gtk-color-scheme = "bg_color:{{colors.surface_container_lowest.default.hex}}\\nfg_color:{{colors.on_surface.default.hex}}\\nbase_color:{{colors.surface_container_low.default.hex}}\\ntext_color:{{colors.on_surface.default.hex}}\\nselected_bg_color:{{colors.primary.default.hex}}\\nselected_fg_color:{{colors.on_primary.default.hex}}"\n' > "$DST/gtk-2.0/gtkrc"

cat << CSS > "$DST/gtk-3.0/gtk.css"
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
@define-color card_bg_color {{colors.surface_container.default.hex}};
@define-color card_fg_color {{colors.on_surface.default.hex}};
@define-color popover_bg_color {{colors.surface_container.default.hex}};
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

window, .background { background-color: @window_bg_color; color: @window_fg_color; }
decoration, window.csd { border-radius: ${WIN_R}px; border: ${BW}px solid @borders; }
paned > separator { min-width: 1px; min-height: 1px; background-color: @borders; margin: 0; padding: 0; }
placessidebar scrolledwindow, placessidebar viewport, placessidebar .frame { border: none; box-shadow: none; background: transparent; padding: 0; margin: 0; }
headerbar, .titlebar, toolbar, .primary-toolbar { background-color: @headerbar_bg_color; background-image: none; color: @headerbar_fg_color; border-bottom: ${BW}px solid @borders; box-shadow: none; min-height: 36px; padding: 4px 8px; }
headerbar button.titlebutton { min-width: 24px; min-height: 24px; padding: 0; margin: 0 2px; border-radius: 999px; background: alpha(@window_fg_color, 0.08); border: none; }
headerbar button.titlebutton:hover { background: @accent_bg_color; color: @accent_fg_color; }
.view, textview, iconview, treeview { background-color: @view_bg_color; color: @view_fg_color; }
iconview { padding: 8px; }
.view:selected, treeview:selected, iconview:selected, flowboxchild:selected { background-color: @accent_bg_color; color: @accent_fg_color; border-radius: ${BTN_R}px; }
.sidebar, placessidebar, stacksidebar { background-color: @sidebar_bg_color; color: @sidebar_fg_color; }
placessidebar list, stacksidebar list, list.sidebar { background: transparent; padding: 4px; margin: 0; }
placessidebar row, placessidebar row.sidebar-row, stacksidebar row, .sidebar row { min-height: 28px; padding: 2px 6px; margin: 2px 2px; border-radius: ${BTN_R}px; }
placessidebar row box, .sidebar row box { padding: 2px 2px; }
placessidebar row image, .sidebar row image { margin-right: 8px; }
placessidebar row label.sidebar-label { margin-top: 8px; margin-bottom: 2px; padding-left: 4px; font-weight: 700; opacity: 0.72; }
dialog > box, messagedialog > box { padding: 12px; }
flowboxchild { padding: 6px; margin: 3px; border-radius: ${BTN_R}px; }
placessidebar row:hover, stacksidebar row:hover, .sidebar row:hover { background-color: alpha(@window_fg_color, 0.07); }
placessidebar row:selected, stacksidebar row:selected, .sidebar row:selected { background-color: alpha(@accent_bg_color, 0.22); color: @accent_color; font-weight: 600; }
frame > border, .frame, scrolledwindow.frame { border-radius: ${CARD_R}px; border: ${BW}px solid @borders; }
button { background-color: {{colors.surface_container_high.default.hex}}; background-image: none; color: @window_fg_color; border: ${BW}px solid @borders; border-radius: ${BTN_R}px; padding: ${PAD_V}px ${PAD}px; margin: 1px; min-height: 26px; box-shadow: none; }
button.image-button, button.flat, headerbar button:not(.suggested-action):not(.destructive-action), toolbar button, spinbutton button, treeview header button { padding: 4px 7px; min-height: 26px; min-width: 26px; margin: 0 2px; }
button.flat { background-color: transparent; border-color: transparent; }
button:hover, button.flat:hover { background-color: {{colors.surface_container_highest.default.hex}}; border-color: @accent_color; }
button:checked, button.suggested-action { background-color: @accent_bg_color; color: @accent_fg_color; border-color: @accent_bg_color; font-weight: 600; }
.path-bar button { padding: 4px 10px; margin: 0 2px; border-radius: ${BTN_R}px; background-color: alpha(@window_fg_color, 0.06); border: ${BW}px solid transparent; }
.path-bar button:checked, .path-bar button.current-dir { background-color: alpha(@accent_bg_color, 0.22); color: @accent_color; border-color: alpha(@accent_color, 0.45); font-weight: 600; }
entry, spinbutton, searchbar > revealer > box { background-color: {{colors.surface_container.default.hex}}; color: @window_fg_color; border: ${BW}px solid @borders; border-radius: ${BTN_R}px; padding: ${PAD_V}px ${PAD}px; min-height: 28px; box-shadow: none; }
entry:focus { border-color: @accent_color; }
combobox button.combo, dropdown > button { background-color: {{colors.surface_container_high.default.hex}}; color: @window_fg_color; border: ${BW}px solid @borders; border-radius: ${BTN_R}px; padding: ${PAD_V}px ${PAD}px; min-height: 28px; }
combobox button.combo:hover, dropdown > button:hover { border-color: @accent_color; background-color: {{colors.surface_container_highest.default.hex}}; }
combobox arrow, dropdown arrow { -gtk-icon-source: -gtk-icontheme("pan-down-symbolic"); min-width: 14px; min-height: 14px; margin-left: 6px; }
switch { background-color: {{colors.surface_container_highest.default.hex}}; border: ${BW}px solid @borders; border-radius: 999px; min-width: 40px; min-height: 22px; }
switch:checked { background-color: @accent_bg_color; border-color: @accent_bg_color; }
switch slider { background-color: @window_fg_color; border-radius: 999px; min-width: 16px; min-height: 16px; margin: 2px; }
switch:checked slider { background-color: @accent_fg_color; }
check, radio { background-color: {{colors.surface_container.default.hex}}; border: 1.5px solid @borders; min-width: 16px; min-height: 16px; }
check { border-radius: 4px; } radio { border-radius: 999px; }
check:checked, radio:checked { background-color: @accent_bg_color; border-color: @accent_bg_color; color: @accent_fg_color; }
scale trough, progressbar trough { background-color: {{colors.surface_container_highest.default.hex}}; border-radius: 999px; min-height: 6px; }
scale highlight, progressbar progress { background-color: @accent_bg_color; border-radius: 999px; }
scale slider { background-color: @accent_bg_color; border: 2px solid @window_bg_color; border-radius: 999px; min-width: 15px; min-height: 15px; }
notebook > header { background-color: @headerbar_bg_color; border-bottom: ${BW}px solid @borders; padding: 6px 10px; }
notebook > header tab { padding: 6px 14px; border-radius: ${BTN_R}px; margin: 0 4px; color: {{colors.on_surface_variant.default.hex}}; }
notebook > header tab:checked { background-color: @accent_bg_color; color: @accent_fg_color; font-weight: 600; }
notebook > stack { padding: 10px; }
check:checked { -gtk-icon-source: -gtk-icontheme("object-select-symbolic"); }
radio:checked { -gtk-icon-source: -gtk-icontheme("bullet-symbolic"); }
menu, .menu, .context-menu, popover, popover.background, tooltip, tooltip.background { background-color: @popover_bg_color; background-image: none; color: @popover_fg_color; border: ${POP_BW}px solid @borders; border-radius: ${POP_R}px; padding: 4px; box-shadow: 0 8px 24px rgba(0,0,0,0.45); }
popover listview, popover list { background: transparent; }
menuitem, modelbutton, popover listview > row, popover list > row { border-radius: ${BTN_R}px; padding: 4px 12px; margin: 1px 0; min-height: 22px; }
menuitem:hover, modelbutton:hover, popover listview > row:hover, popover list > row:hover, popover listview > row:selected { background-color: alpha(@accent_bg_color, 0.22); color: @accent_color; }
.path-bar { margin-left: 8px; }
statusbar { background-color: @headerbar_bg_color; border-top: ${BW}px solid @borders; padding: 6px 14px; min-height: 28px; color: {{colors.on_surface_variant.default.hex}}; }
statusbar frame, statusbar frame > border { border: none; box-shadow: none; padding: 0; margin: 0; }
statusbar label { padding: 0 4px; }
statusbar separator { margin: 2px 10px; background-color: @borders; min-width: 1px; }
scrollbar slider { background-color: alpha(@window_fg_color, 0.25); border-radius: ${SB_R}px; min-width: ${SB_W}px; min-height: ${SB_W}px; }
scrollbar slider:hover { background-color: @accent_bg_color; }
XfdesktopWindow, XfdesktopWindow > *, .xfdesktop-icon-view, NemoDesktopWindow, .nemo-desktop .view { background-color: transparent; background-image: none; }
CSS

cp -f "$DST/gtk-3.0/gtk.css" "$DST/gtk-4.0/gtk.css"
cp -f "$DST/gtk-3.0/gtk.css" "$DST/gtk-4.0/gtk-dark.css"
ln -sfn "$DST" "$HOME/.themes/GTK-Lizardwaita"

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
