#!/usr/bin/env bash
set -e

DST="$HOME/.config/Kvantum/MatugenDynamic"
rm -rf "$DST"
mkdir -p "$DST"

IS_LIGHT=$(python3 - << 'PY'
import os
css = os.path.expanduser("~/.config/lizard-shell/colors.css")
if os.path.exists(css):
    for line in open(css):
        p = line.strip().rstrip(';').split()
        if len(p) >= 3 and p[0] == "@define-color" and p[1] in ("base", "bg"):
            h = p[2].lstrip('#')
            if len(h) >= 6:
                r, g, b = int(h[0:2],16), int(h[2:4],16), int(h[4:6],16)
                print("1" if (0.299*r + 0.587*g + 0.114*b) > 140 else "0")
                break
PY
)

if [ "$IS_LIGHT" = "1" ] && [ -f "/usr/share/Kvantum/Graphite/Graphite.kvconfig" ]; then
    cp "/usr/share/Kvantum/Graphite/Graphite.kvconfig" "$DST/MatugenDynamic.kvconfig"
    cp "/usr/share/Kvantum/Graphite/Graphite.svg" "$DST/MatugenDynamic.svg"
elif [ -f "/usr/share/Kvantum/Graphite/GraphiteDark.kvconfig" ]; then
    cp "/usr/share/Kvantum/Graphite/GraphiteDark.kvconfig" "$DST/MatugenDynamic.kvconfig"
    cp "/usr/share/Kvantum/Graphite/GraphiteDark.svg" "$DST/MatugenDynamic.svg"
fi

python3 - << 'PY'
import os, re

home = os.path.expanduser("~")
dst_kv = f"{home}/.config/Kvantum/MatugenDynamic/MatugenDynamic.kvconfig"
dst_svg = f"{home}/.config/Kvantum/MatugenDynamic/MatugenDynamic.svg"

bg, surf, surf_hi, fg, acc, brd = "#050608", "#0e0f13", "#1a1c24", "#eceef5", "#cba6f7", "#2e313d"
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

h = bg.lstrip('#')
is_light = len(h) >= 6 and (0.299*int(h[0:2],16) + 0.587*int(h[2:4],16) + 0.114*int(h[4:6],16)) > 140

if os.path.exists(dst_svg):
    svg = open(dst_svg).read()
    pairs = [
        ("#1e1e1e", bg), ("#212121", bg), ("#242424", bg), ("#282828", bg),
        ("#2c2c2c", surf), ("#2e2e2e", surf), ("#303030", surf), ("#323232", surf),
        ("#3c3c3c", surf_hi), ("#454545", surf_hi), ("#4d4d4d", surf_hi), ("#535353", brd),
        ("#fafafa", bg), ("#f5f5f5", surf), ("#eeeeee", surf_hi), ("#e0e0e0", fg if not is_light else surf_hi),
        ("#dedede", fg if not is_light else brd), ("#dfdfdf", fg), ("#efefef", fg),
        ("#2196f3", acc), ("#5294e2", acc), ("#cba6f7", acc),
    ]
    for old_hex, new_hex in pairs:
        svg = re.sub(re.escape(old_hex), new_hex, svg, flags=re.IGNORECASE)
    open(dst_svg, "w").write(svg)

if os.path.exists(dst_kv):
    kv = open(dst_kv).read()
    overrides = {
        "window.color": bg, "base.color": bg, "alt.base.color": surf,
        "button.color": surf_hi, "light.color": brd, "mid.light.color": surf_hi,
        "dark.color": bg, "mid.color": surf,
        "highlight.color": acc, "inactive.highlight.color": surf_hi,
        "text.color": fg, "window.text.color": fg, "button.text.color": fg,
        "disabled.text.color": brd, "tooltip.text.color": fg,
        "highlight.text.color": "#ffffff" if is_light else "#050608",
        "progress.indicator.text.color": fg,
        "translucent_windows": "false", "popup_blurring": "false",
        "opaque": "true", "icons_in_menus": "false", "focus_rect": "false",
    }
    for k, v in overrides.items():
        kv = re.sub(rf"^{re.escape(k)}=.*$", f"{k}={v}", kv, flags=re.MULTILINE)
    kv = re.sub(r'(\[Focus\][\s\S]*?\n)frame=true', r'\1frame=false', kv, count=1)
    open(dst_kv, "w").write(kv)
PY

mkdir -p "$HOME/.config/Kvantum"
printf "[General]
theme=MatugenDynamic
" > "$HOME/.config/Kvantum/kvantum.kvconfig"
