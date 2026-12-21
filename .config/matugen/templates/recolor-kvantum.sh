#!/usr/bin/env bash
set -e

DST="$HOME/.config/Kvantum/MatugenDynamic"
rm -rf "$DST"
mkdir -p "$DST"

# Copy .kvconfig and .svg from GraphiteDark
if [ -f "/usr/share/Kvantum/Graphite/GraphiteDark.kvconfig" ]; then
    cp "/usr/share/Kvantum/Graphite/GraphiteDark.kvconfig" "$DST/MatugenDynamic.kvconfig"
    cp "/usr/share/Kvantum/Graphite/GraphiteDark.svg" "$DST/MatugenDynamic.svg"
elif [ -f "$HOME/.config/Kvantum/GraphiteDark/GraphiteDark.kvconfig" ]; then
    cp "$HOME/.config/Kvantum/GraphiteDark/GraphiteDark.kvconfig" "$DST/MatugenDynamic.kvconfig"
    cp "$HOME/.config/Kvantum/GraphiteDark/GraphiteDark.svg" "$DST/MatugenDynamic.svg"
fi

# Recolor GraphiteDark hex palette with live Matugen colors
sed -i \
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
    -e 's/#282828/{{colors.surface_container_lowest.default.hex}}/Ig' \
    -e 's/#2c2c2c/{{colors.surface_container_low.default.hex}}/Ig' \
    -e 's/#303030/{{colors.surface.default.hex}}/Ig' \
    -e 's/#3c3c3c/{{colors.surface_container_high.default.hex}}/Ig' \
    -e 's/#585b70/{{colors.outline_variant.default.hex}}/Ig' \
    -e 's/#cdd6f4/{{colors.on_surface.default.hex}}/Ig' \
    -e 's/#e0e0e0/{{colors.on_surface.default.hex}}/Ig' \
    -e 's/#dedede/{{colors.on_surface.default.hex}}/Ig' \
    -e 's/#bac2de/{{colors.on_surface_variant.default.hex}}/Ig' \
    -e 's/#a6adc8/{{colors.outline.default.hex}}/Ig' \
    -e 's/#2196f3/{{colors.primary.default.hex}}/Ig' \
    -e 's/#5294e2/{{colors.primary.default.hex}}/Ig' \
    "$DST/MatugenDynamic.svg" "$DST/MatugenDynamic.kvconfig" 2>/dev/null || true

sed -i \
    -e 's/^translucent_windows=.*/translucent_windows=false/' \
    -e 's/^popup_blurring=.*/popup_blurring=false/' \
    -e 's/^opaque=.*/opaque=true/' \
    -e "s/^icons_in_menus=.*/icons_in_menus=false/" \
    -e "s/^layout_margin=.*/layout_margin=12/" \
    -e "s/^layout_spacing=.*/layout_spacing=8/" \
    "$DST/MatugenDynamic.kvconfig"

mkdir -p "$HOME/.config/Kvantum"
cat << 'KVC' > "$HOME/.config/Kvantum/kvantum.kvconfig"
[General]
theme=MatugenDynamic
KVC
