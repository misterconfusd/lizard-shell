#!/usr/bin/env bash

SEQ=""
SEQ+="\033]10;{{colors.on_surface.default.hex}}\007"
SEQ+="\033]11;{{colors.surface_container_lowest.default.hex}}\007"
SEQ+="\033]12;{{colors.primary.default.hex}}\007"
SEQ+="\033]4;0;{{colors.surface_container_low.default.hex}}\007"
SEQ+="\033]4;1;{{colors.error_container.default.hex}}\007"
SEQ+="\033]4;2;{{colors.tertiary_container.default.hex}}\007"
SEQ+="\033]4;3;{{colors.secondary_container.default.hex}}\007"
SEQ+="\033]4;4;{{colors.primary_container.default.hex}}\007"
SEQ+="\033]4;5;{{colors.tertiary_container.default.hex}}\007"
SEQ+="\033]4;6;{{colors.secondary_container.default.hex}}\007"
SEQ+="\033]4;7;{{colors.surface_container_highest.default.hex}}\007"
SEQ+="\033]4;8;{{colors.outline.default.hex}}\007"
SEQ+="\033]4;9;{{colors.error.default.hex}}\007"
SEQ+="\033]4;10;{{colors.tertiary.default.hex}}\007"
SEQ+="\033]4;11;{{colors.secondary.default.hex}}\007"
SEQ+="\033]4;12;{{colors.primary.default.hex}}\007"
SEQ+="\033]4;13;{{colors.tertiary_fixed_dim.default.hex}}\007"
SEQ+="\033]4;14;{{colors.secondary_fixed_dim.default.hex}}\007"
SEQ+="\033]4;15;{{colors.on_surface.default.hex}}\007"

for pts in /dev/pts/[0-9]*; do
    [ -w "$pts" ] && printf "%b" "$SEQ" > "$pts" 2>/dev/null || true
done
