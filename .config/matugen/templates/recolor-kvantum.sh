#!/usr/bin/env bash
set -e

DST="$HOME/.config/Kvantum/MatugenDynamic"
rm -rf "$DST"
mkdir -p "$DST"

if [ -f "/usr/share/Kvantum/Graphite/GraphiteDark.kvconfig" ]; then
    cp "/usr/share/Kvantum/Graphite/GraphiteDark.kvconfig" "$DST/MatugenDynamic.kvconfig"
    cp "/usr/share/Kvantum/Graphite/GraphiteDark.svg" "$DST/MatugenDynamic.svg"
elif [ -f "$HOME/.config/Kvantum/GraphiteDark/GraphiteDark.kvconfig" ]; then
    cp "$HOME/.config/Kvantum/GraphiteDark/GraphiteDark.kvconfig" "$DST/MatugenDynamic.kvconfig"
    cp "$HOME/.config/Kvantum/GraphiteDark/GraphiteDark.svg" "$DST/MatugenDynamic.svg"
fi

python3 - << 'PY'
import os, re

home = os.path.expanduser("~")
dst_kv = f"{home}/.config/Kvantum/MatugenDynamic/MatugenDynamic.kvconfig"
dst_svg = f"{home}/.config/Kvantum/MatugenDynamic/MatugenDynamic.svg"

bg, surf, surf_hi, fg, acc, brd = "#1e1e2e", "#282838", "#313244", "#cdd6f4", "#cba6f7", "#585b70"
wb = f"{home}/.config/lizard-shell/colors.css"
if os.path.exists(wb):
    for line in open(wb):
        p = line.strip().rstrip(';').split()
        if len(p) >= 3 and p[0] == "@define-color":
            k, v = p[1], p[2]
            if k in ("base", "bg"): bg = v
            elif k == "surface": surf = v
            elif k == "surface-hi": surf_hi = v
            elif k == "text": fg = v
            elif k in ("mauve", "blue"): acc = v
            elif k == "border": brd = v

# 1. Recolor SVG dark grays and accent fills cleanly
if os.path.exists(dst_svg):
    svg = open(dst_svg).read()
    for old_hex, new_hex in [
        ("#1e1e1e", bg), ("#212121", bg), ("#242424", bg), ("#282828", bg),
        ("#2c2c2c", surf), ("#2e2e2e", surf), ("#303030", surf), ("#323232", surf),
        ("#3c3c3c", surf_hi), ("#454545", surf_hi), ("#4d4d4d", surf_hi), ("#535353", brd),
        ("#e0e0e0", fg), ("#dedede", fg), ("#dfdfdf", fg), ("#efefef", fg),
        ("#2196f3", acc), ("#5294e2", acc), ("#cba6f7", acc),
    ]:
        svg = re.sub(re.escape(old_hex), new_hex, svg, flags=re.IGNORECASE)
    open(dst_svg, "w").write(svg)

# 2. Set explicit Kvantum palette keys so tables, lists, buttons & highlights are crisp dark + accent
if os.path.exists(dst_kv):
    kv = open(dst_kv).read()
    overrides = {
        "window.color": bg,
        "base.color": bg,
        "alt.base.color": surf,
        "button.color": surf_hi,
        "light.color": brd,
        "mid.light.color": surf_hi,
        "dark.color": bg,
        "mid.color": surf,
        "highlight.color": acc,
        "inactive.highlight.color": surf_hi,
        "text.color": fg,
        "window.text.color": fg,
        "button.text.color": fg,
        "disabled.text.color": brd,
        "tooltip.text.color": fg,
        "highlight.text.color": bg,
        "progress.indicator.text.color": fg,
        "translucent_windows": "false",
        "popup_blurring": "false",
        "opaque": "true",
        "icons_in_menus": "false",
        "focus_rect": "false",
    }
    for k, v in overrides.items():
        kv = re.sub(rf"^{re.escape(k)}=.*$", f"{k}={v}", kv, flags=re.MULTILINE)
    kv = re.sub(r'(\[Focus\][\s\S]*?\n)frame=true', r'\1frame=false', kv, count=1)
    if "focus_rect=" not in kv:
        kv = kv.replace("[General]\n", "[General]\nfocus_rect=false\n", 1)
    open(dst_kv, "w").write(kv)
PY

mkdir -p "$HOME/.config/Kvantum"
cat << 'KVC' > "$HOME/.config/Kvantum/kvantum.kvconfig"
[General]
theme=MatugenDynamic
KVC
