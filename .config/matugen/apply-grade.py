#!/usr/bin/env python3
import os, re, json, subprocess

grade_path = os.path.expanduser("~/.config/matugen/custom-grade.json")
with open(grade_path) as f:
    c = json.load(f)

subprocess.run(["matugen", "color", "hex", c["primary"], "-m", "dark", "--type", "scheme-fidelity"], check=False)

# 1. Waybar (solid opaque)
wb = os.path.expanduser("~/.config/waybar/colors.css")
with open(wb, "w") as f:
    f.write(f"""@define-color base       {c["background"]};
@define-color bg         {c["background"]};
@define-color surface    {c["surface"]};
@define-color surface-hi {c["surface"]};
@define-color border     {c["border"]};
@define-color text       {c["text"]};
@define-color subtext    {c["text"]};
@define-color dim        {c["border"]};
@define-color blue       {c["primary"]};
@define-color green      {c["primary"]};
@define-color yellow     {c["primary"]};
@define-color mauve      {c["primary"]};
@define-color pink       {c["primary"]};
@define-color teal       {c["primary"]};
@define-color red        #f38ba8;
@define-color crust      {c["background"]};
""")

# 2. Niri (solid opaque)
niri_c = os.path.expanduser("~/.config/niri/colors.kdl")
with open(niri_c, "w") as f:
    f.write(f"""layout {{
    border {{
        active-color "{c["primary"]}FF"
        inactive-color "{c["border"]}FF"
        urgent-color "#f38ba8FF"
    }}
}}

overview {{
    backdrop-color "{c["background"]}"
}}
""")

# 3. Rofi (solid opaque)
rp = os.path.expanduser("~/.config/rofi/colors.rasi")
with open(rp, "w") as f:
    f.write(f"""* {{
    bg:          {c["background"]}FF;
    bg-alt:      {c["surface"]}FF;
    fg:          {c["text"]}FF;
    fg-muted:    {c["text"]}FF;
    accent:      {c["primary"]}FF;
    accent-alt:  {c["primary"]}FF;
    border:      {c["border"]}FF;
    border-col:  {c["border"]}FF;
    urgent:      #f38ba8FF;
    crust:       {c["background"]}FF;
}}
""")

# 4. Mako (solid opaque)
mk = os.path.expanduser("~/.config/mako/config")
if os.path.exists(mk):
    txt = open(mk).read()
    txt = re.sub(r'(background-color=)#[0-9a-fA-F]{6,8}', rf'\g<1>{c["background"]}FF', txt)
    txt = re.sub(r'(text-color=)#[0-9a-fA-F]{6,8}', rf'\g<1>{c["text"]}FF', txt)
    txt = re.sub(r'(border-color=)#[0-9a-fA-F]{6,8}', rf'\g<1>{c["border"]}FF', txt)
    open(mk, "w").write(txt)

# 5. Foot Terminal (solid opaque)
bg_hex, fg_hex, acc_hex, surf_hex = [c[k].lstrip("#") for k in ("background", "text", "primary", "surface")]
with open(os.path.expanduser("~/.config/foot/colors.ini"), "w") as f:
    f.write(f"""[colors]
background={bg_hex}
foreground={fg_hex}
regular0=45475a
regular1=f38ba8
regular2=a6e3a1
regular3=f9e2af
regular4={acc_hex}
regular5=cba6f7
regular6=94e2d5
regular7={fg_hex}
bright0=7f849c
bright1=f38ba8
bright2=a6e3a1
bright3=f9e2af
bright4={acc_hex}
bright5=f5c2e7
bright6=89dceb
bright7=ffffff
selection-background={surf_hex}
selection-foreground={fg_hex}
""")

# 6. GTK3 & GTK4 solid opaque overrides
gtk_override = f"""
@define-color theme_bg_color {c["background"]};
@define-color theme_base_color {c["background"]};
@define-color theme_fg_color {c["text"]};
@define-color theme_text_color {c["text"]};
@define-color theme_selected_bg_color {c["primary"]};
@define-color theme_selected_fg_color {c["background"]};
@define-color insensitive_bg_color {c["surface"]};
@define-color borders {c["border"]};
"""
for gpath in [os.path.expanduser("~/.config/gtk-3.0/gtk.css"), os.path.expanduser("~/.config/gtk-4.0/gtk.css")]:
    if os.path.exists(gpath):
        txt = open(gpath).read()
        marker = "/* CUSTOM_GRADE_OVERRIDE */"
        if marker in txt: txt = txt[:txt.index(marker)]
        open(gpath, "w").write(txt + f"\n{marker}\n{gtk_override}")

subprocess.Popen(["pkill", "-SIGUSR2", "waybar"])
subprocess.Popen(["makoctl", "reload"])
subprocess.Popen(["niri", "msg", "action", "load-config-file"])
