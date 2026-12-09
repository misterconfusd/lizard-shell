#!/usr/bin/env python3
import json, os

settings_path = os.path.expanduser("~/.config/zapfast/settings.json")
if os.path.exists(settings_path):
    with open(settings_path, "r") as f:
        settings = json.load(f)
    settings["custom_theme"] = "Matugen Dynamic.json"
    settings.pop("custom_theme_cache", None)
    with open(settings_path, "w") as f:
        json.dump(settings, f, indent=2)
