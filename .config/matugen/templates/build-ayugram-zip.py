#!/usr/bin/env python3
import os, zipfile
from PIL import Image

ayu_dir = os.path.expanduser("~/.config/matugen/ayugram")
colors_file = os.path.join(ayu_dir, "colors.tdesktop-theme")
bg_file = os.path.join(ayu_dir, "background.png")
zip_file = os.path.join(ayu_dir, "matugen-dynamic.tdesktop-theme")

bg_hex = "#101418"
if os.path.exists(colors_file):
    with open(colors_file) as f:
        for line in f:
            if line.startswith("windowShadowFgFallback:"):
                bg_hex = line.split(":")[1].strip().rstrip(";")
                break

img = Image.new("RGB", (64, 64), bg_hex)
img.save(bg_file, "PNG")

with zipfile.ZipFile(zip_file, "w") as zf:
    zf.write(colors_file, "colors.tdesktop-theme")
    zf.write(bg_file, "background.png")
