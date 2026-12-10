#!/usr/bin/env python3
import os, re, json, subprocess

grade_path = os.path.expanduser("~/.config/matugen/custom-grade.json")
with open(grade_path) as f:
    c = json.load(f)

subprocess.run(["matugen", "color", "hex", c["primary"], "-m", "dark"], check=False)

wb = os.path.expanduser("~/.config/waybar/colors.css")
if os.path.exists(wb):
    with open(wb) as f: txt = f.read()
    txt = re.sub(r'(@define-color bg\s+)#[0-9a-fA-F]{6};', rf'\g<1>{c["background"]};', txt)
    txt = re.sub(r'(@define-color surface\s+)#[0-9a-fA-F]{6};', rf'\g<1>{c["surface"]};', txt)
    txt = re.sub(r'(@define-color text\s+)#[0-9a-fA-F]{6};', rf'\g<1>{c["text"]};', txt)
    txt = re.sub(r'(@define-color border\s+)#[0-9a-fA-F]{6};', rf'\g<1>{c["border"]};', txt)
    txt = re.sub(r'(@define-color (?:blue|mauve|accent)\s+)#[0-9a-fA-F]{6};', rf'\g<1>{c["primary"]};', txt)
    with open(wb, "w") as f: f.write(txt)

niri_c = os.path.expanduser("~/.config/niri/colors.kdl")
if os.path.exists(niri_c):
    with open(niri_c) as f: txt = f.read()
    txt = re.sub(r'(active-color\s+")#[0-9a-fA-F]{6}(")', rf'\g<1>{c["border"]}\g<2>', txt)
    txt = re.sub(r'(inactive-color\s+")#[0-9a-fA-F]{6}(")', rf'\g<1>{c["surface"]}\g<2>', txt)
    with open(niri_c, "w") as f: f.write(txt)

for rp in [os.path.expanduser("~/.config/matugen/rofi-colors.rasi"), os.path.expanduser("~/.config/rofi/colors.rasi")]:
    if os.path.exists(rp):
        with open(rp) as f: txt = f.read()
        txt = re.sub(r'(bg\s*:\s*)#[0-9a-fA-F]{6}([0-9a-fA-F]{0,2};)', rf'\g<1>{c["background"]}\g<2>', txt)
        txt = re.sub(r'(bg-alt\s*:\s*)#[0-9a-fA-F]{6}([0-9a-fA-F]{0,2};)', rf'\g<1>{c["surface"]}\g<2>', txt)
        txt = re.sub(r'(fg\s*:\s*)#[0-9a-fA-F]{6}([0-9a-fA-F]{0,2};)', rf'\g<1>{c["text"]}\g<2>', txt)
        txt = re.sub(r'(accent\s*:\s*)#[0-9a-fA-F]{6}([0-9a-fA-F]{0,2};)', rf'\g<1>{c["primary"]}\g<2>', txt)
        with open(rp, "w") as f: f.write(txt)

foot_c = os.path.expanduser("~/.config/foot/colors.ini")
if os.path.exists(foot_c):
    with open(foot_c) as f: txt = f.read()
    txt = re.sub(r'(background=)[0-9a-fA-F]{6}', rf'\g<1>{c["background"].lstrip("#")}', txt)
    txt = re.sub(r'(foreground=)[0-9a-fA-F]{6}', rf'\g<1>{c["text"].lstrip("#")}', txt)
    with open(foot_c, "w") as f: f.write(txt)

subprocess.Popen(["pkill", "-SIGUSR2", "waybar"])
subprocess.Popen(["niri", "msg", "action", "load-config-file"])
subprocess.Popen(["makoctl", "reload"])
