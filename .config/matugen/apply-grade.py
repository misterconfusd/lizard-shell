import shutil
#!/usr/bin/env python3
import os, re, json, subprocess

grade_path = os.path.expanduser("~/.config/matugen/custom-grade.json")
with open(grade_path) as f:
    c = json.load(f)

p = c.get("primary", "#cba6f7")
sec = c.get("secondary", p)
bg = c.get("background", "#11111b")
surf = c.get("surface", "#1e1e2e")
surf_hi = c.get("surface_hi", surf)
txt = c.get("text", "#cdd6f4")
sub = c.get("subtext", "#a6adc8")
brd = c.get("border", p)
brd_dim = c.get("border_dim", surf_hi)
urg = c.get("urgent", "#f38ba8")

subprocess.run(["lizard-theme", "color", "hex", p, "-m", "dark", "--type", "scheme-vibrant"], check=False)

# 1. Shared palette (lizard-bar, lizard-widgets, lizard-settings)
wb = os.path.expanduser("~/.config/lizard-shell/colors.css")
os.makedirs(os.path.dirname(wb), exist_ok=True)
wb2 = os.path.expanduser("~/.config/waybar/colors.css")
os.makedirs(os.path.dirname(wb2), exist_ok=True)
with open(wb, "w") as f:
    f.write(f"""@define-color base       {bg};
@define-color bg         {bg};
@define-color surface    {surf};
@define-color surface-hi {surf_hi};
@define-color border     {brd};
@define-color text       {txt};
@define-color subtext    {sub};
@define-color dim        {brd_dim};
@define-color blue       {p};
@define-color green      {sec};
@define-color yellow     {sec};
@define-color mauve      {p};
@define-color pink       {p};
@define-color teal       {sec};
@define-color red        {urg};
@define-color crust      {bg};
""")

shutil.copy2(wb, wb2)

# 2. Niri (distinct active vs inactive border colors)
niri_c = os.path.expanduser("~/.config/niri/colors.kdl")
with open(niri_c, "w") as f:
    f.write(f"""layout {{
    border {{
        active-color "{brd}FF"
        inactive-color "{brd}FF"
        urgent-color "{brd}FF"
    }}
}}

overview {{
    backdrop-color "{bg}"
}}
""")

# 3. Rofi
rp = os.path.expanduser("~/.config/rofi/colors.rasi")
with open(rp, "w") as f:
    f.write(f"""* {{
    bg:          {bg}FF;
    bg-alt:      {surf}FF;
    fg:          {txt}FF;
    fg-muted:    {sub}FF;
    accent:      {p}FF;
    accent-alt:  {sec}FF;
    border:      {brd}FF;
    border-col:  {brd_dim}FF;
    urgent:      {urg}FF;
    crust:       {bg}FF;
}}
""")

# 4. Mako
mk = os.path.expanduser("~/.config/mako/config")
if os.path.exists(mk):
    mtxt = open(mk).read()
    mtxt = re.sub(r'(background-color=)#[0-9a-fA-F]{6,8}', rf'\g<1>{surf}FF', mtxt)
    mtxt = re.sub(r'(text-color=)#[0-9a-fA-F]{6,8}', rf'\g<1>{txt}FF', mtxt)
    mtxt = re.sub(r'(border-color=)#[0-9a-fA-F]{6,8}', rf'\g<1>{brd}FF', mtxt)
    open(mk, "w").write(mtxt)

# 5. Foot Terminal
bg_h, fg_h, acc_h, sec_h, surf_h, sub_h, urg_h = [x.lstrip("#") for x in (bg, txt, p, sec, surf, sub, urg)]
with open(os.path.expanduser("~/.config/foot/colors.ini"), "w") as f:
    f.write(f"""[colors]
background={bg_h}
foreground={fg_h}
regular0={surf_h}
regular1={urg_h}
regular2={sec_h}
regular3=f9e2af
regular4={acc_h}
regular5={acc_h}
regular6={sec_h}
regular7={fg_h}
bright0={sub_h}
bright1={urg_h}
bright2={sec_h}
bright3=f9e2af
bright4={acc_h}
bright5={acc_h}
bright6={sec_h}
bright7={fg_h}
selection-background={surf_h}
selection-foreground={fg_h}
""")

# 6. GTK3 & GTK4 overrides
gtk_override = f"""
@define-color theme_bg_color {bg};
@define-color theme_base_color {bg};
@define-color theme_fg_color {txt};
@define-color theme_text_color {txt};
@define-color theme_selected_bg_color {p};
@define-color theme_selected_fg_color {bg};
@define-color insensitive_bg_color {surf};
@define-color borders {brd};
"""
for gpath in [os.path.expanduser("~/.config/gtk-3.0/gtk.css"), os.path.expanduser("~/.config/gtk-4.0/gtk.css")]:
    if os.path.exists(gpath):
        gtxt = open(gpath).read()
        marker = "/* CUSTOM_GRADE_OVERRIDE */"
        if marker in gtxt: gtxt = gtxt[:gtxt.index(marker)]
        open(gpath, "w").write(gtxt + f"\n{marker}\n{gtk_override}")

subprocess.Popen(["makoctl", "reload"])
subprocess.Popen(["niri", "msg", "action", "load-config-file"])

kv = os.path.expanduser("~/.config/matugen/templates/recolor-kvantum.sh")
if os.path.exists(kv): subprocess.run(["bash", kv], check=False)
