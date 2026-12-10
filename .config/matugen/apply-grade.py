#!/usr/bin/env python3
import os, re, json, subprocess

grade_path = os.path.expanduser("~/.config/matugen/custom-grade.json")
with open(grade_path) as f:
    c = json.load(f)

# Use scheme-fidelity so matugen doesn't shift your chosen hue toward purple/green
subprocess.run(["matugen", "color", "hex", c["primary"], "-m", "dark", "--type", "scheme-fidelity"], check=False)

# 1. Waybar
wb = os.path.expanduser("~/.config/waybar/colors.css")
if os.path.exists(wb):
    with open(wb) as f: txt = f.read()
    txt = re.sub(r'(@define-color bg\s+)#[0-9a-fA-F]{6};', rf'\g<1>{c["background"]};', txt)
    txt = re.sub(r'(@define-color surface\s+)#[0-9a-fA-F]{6};', rf'\g<1>{c["surface"]};', txt)
    txt = re.sub(r'(@define-color text\s+)#[0-9a-fA-F]{6};', rf'\g<1>{c["text"]};', txt)
    txt = re.sub(r'(@define-color border\s+)#[0-9a-fA-F]{6};', rf'\g<1>{c["border"]};', txt)
    txt = re.sub(r'(@define-color (?:blue|mauve|accent|green|peach|yellow|red|teal|pink)\s+)#[0-9a-fA-F]{6};', rf'\g<1>{c["primary"]};', txt)
    with open(wb, "w") as f: f.write(txt)

# 2. Niri
niri_c = os.path.expanduser("~/.config/niri/colors.kdl")
if os.path.exists(niri_c):
    with open(niri_c) as f: txt = f.read()
    txt = re.sub(r'(active-color\s+")#[0-9a-fA-F]{6}(")', rf'\g<1>{c["border"]}\g<2>', txt)
    txt = re.sub(r'(inactive-color\s+")#[0-9a-fA-F]{6}(")', rf'\g<1>{c["surface"]}\g<2>', txt)
    with open(niri_c, "w") as f: f.write(txt)

# 3. Rofi
for rp in [os.path.expanduser("~/.config/rofi/colors.rasi"), os.path.expanduser("~/.config/rofi/colors.rasi")]:
    if os.path.exists(rp):
        with open(rp) as f: txt = f.read()
        txt = re.sub(r'(bg\s*:\s*)#[0-9a-fA-F]{6}([0-9a-fA-F]{0,2};)', rf'\g<1>{c["background"]}\g<2>', txt)
        txt = re.sub(r'(bg-alt\s*:\s*)[^;]+;', r'\g<1>rgba(255, 255, 255, 0.08);', txt)
        txt = re.sub(r'(fg\s*:\s*)#[0-9a-fA-F]{6}([0-9a-fA-F]{0,2};)', rf'\g<1>{c["text"]}\g<2>', txt)
        txt = re.sub(r'(accent\s*:\s*)#[0-9a-fA-F]{6}([0-9a-fA-F]{0,2};)', rf'\g<1>{c["primary"]}\g<2>', txt)
        with open(rp, "w") as f: f.write(txt)

# 4. Foot Terminal (Keep high-contrast readable ANSI palette for htop/TUIs!)
foot_c = os.path.expanduser("~/.config/foot/colors.ini")
bg_hex = c["background"].lstrip("#")
fg_hex = c["text"].lstrip("#")
acc_hex = c["primary"].lstrip("#")
surf_hex = c["surface"].lstrip("#")
with open(foot_c, "w") as f:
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

# 5. GTK3 & GTK4 exact color overrides (Thunar, Control Center, Theme Studio, etc.)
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
        with open(gpath) as f: txt = f.read()
        marker = "/* CUSTOM_GRADE_OVERRIDE */"
        if marker in txt:
            txt = txt[:txt.index(marker)]
        with open(gpath, "w") as f:
            f.write(txt + f"\n{marker}\n{gtk_override}")

# 6. Qt5 / Qt6 QSS exact overrides
for qpath in [os.path.expanduser("~/.config/qt5ct/qss/matugen.qss"), os.path.expanduser("~/.config/qt6ct/qss/matugen.qss")]:
    if os.path.exists(qpath):
        with open(qpath) as f: txt = f.read()
        txt = re.sub(r'(border:\s*2px solid\s+)#[0-9a-fA-F]{6};', rf'\g<1>{c["border"]};', txt)
        with open(qpath, "w") as f: f.write(txt)

subprocess.Popen(["pkill", "-SIGUSR2", "waybar"])
subprocess.Popen(["niri", "msg", "action", "load-config-file"])
subprocess.Popen(["makoctl", "reload"])
if subprocess.run(["pgrep", "-f", "control-center"], stdout=subprocess.DEVNULL).returncode == 0:
    subprocess.run(["pkill", "-f", "control-center"], check=False)
    subprocess.Popen(["env", "CC_DAEMON=1", "LD_PRELOAD=/usr/lib/libgtk4-layer-shell.so", "control-center"])

# Live hot-reload GTK3/GTK4/Brave windows
import time
subprocess.run(["gsettings", "set", "org.gnome.desktop.interface", "gtk-theme", "Adwaita"], check=False)
time.sleep(0.1)
subprocess.run(["gsettings", "set", "org.gnome.desktop.interface", "gtk-theme", "Graphite-Dynamic"], check=False)
