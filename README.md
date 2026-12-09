# Artix + Niri — Catppuccin Mocha Rice

A minimal, matte **Catppuccin Mocha** desktop rice built for **Arch Linux (`systemd`)** and **Artix Linux (`dinit`, `runit`, `openrc`, `s6`)** with **Niri**, featuring unified GTK 2/3/4, libadwaita, and Qt5/Qt6 theming (`Graphite-Mocha`), native Wayland fractional scaling (`0.833333` on `1600x900`), and custom Rofi/Waybar scripts.

I made/tested this rice in artix dinit system. so i can't tell you for sure that this will work well on other systems. also u can do this rice in ubuntu etc too if you have enough experience in tweaking these configs. ram usage may vary depending on which services you use. for me it's under 500mb at idle. if you encountered an error, plz let me know. 

**INSTALL AT YOUR OWN RISK**. thanks

## Screenshots

![Desktop Preview](assets/desktop.png)

## Quick Install

```bash
git clone https://github.com/misterconfusd/niri-mocha-dotfiles.git
cd niri-mocha-dotfiles
./install.sh
```

## Overview & Components

| Category | Software / Theme |
| :--- | :--- |
| **OS & Init** | Artix Linux (`dinit` + `elogind`) |
| **Compositor** | [Niri] (`xwayland-satellite`, `xorg-xhost`) |
| **Status Bar** | Waybar (Matte pill layout + native GTK popup menu) |
| **App & Emoji Launcher** | Rofi (`rofi` + `rofimoji`) |
| **Wallpaper Picker** | Custom Rofi + Python (`Pillow`) 1:1 rounded thumbnail picker + `waypaper` / `swaybg` |
| **Terminal** | Foot |
| **Notifications** | Mako (`libnotify`) |
| **GTK 2/3/4 & libadwaita** | `Graphite-Mocha` (recolored Graphite-Dark + custom Mocha CSS overrides) |
| **Qt5 / Qt6 Theme** | `qt5ct` + `qt6ct` (`qt6gtk2` style + `graphite-mocha.qss` + `kvantum`) |
| **Icon & Cursor Theme** | `Fluent-dark` icons, `Adwaita` (`24px`) cursor |
| **UI & Code Fonts** | `JetBrainsMono Nerd Font`, `GoogleSansCode Nerd Font`, `DejaVu`, `Noto Fonts Emoji` |
| **File Manager & Archives** | Thunar (`gvfs-mtp`, `tumbler`, `ffmpegthumbnailer`) + `xarchiver` ("Extract Here" custom action) |
| **Screenshots & Recording** | `grim` + `slurp` + `swappy` / `satty` (`wl-clipboard`), `wf-recorder` / `gpu-screen-recorder` |
| **Image & Media Viewers** | Viewnior, `mpv` |
| **Audio & Utilities** | PipeWire (`pipewire-pulse`, `pipewire-alsa`), `pamixer`, `pavucontrol`, `brightnessctl`, `gcolor3-grim` |

## Keybindings (Niri)

| Shortcut | Action |
| :--- | :--- |
| `Mod + Return` | Open terminal (`foot`) |
| `Mod + D` | Application launcher (`rofi -show drun`) |
| `Mod + W` | Visual 1:1 rounded wallpaper picker (`wallpaper-picker`) |
| `Mod + .` | Emoji picker (`rofimoji`) |
| `Mod + B` | Launch browser (`brave`) |
| `Mod + Q` | Close focused window |
| `Mod + Tab` | Toggle Niri Overview |
| `Print` | Region screenshot + annotate (`screenshot-edit` via `grim` + `slurp` + `swappy`) |
| `Shift + Print` | Region screenshot directly to clipboard (`wl-copy`) |
| `Ctrl + Print` | Full-screen screenshot + annotate (`satty`) |
| `Mod + U` | Screen recording toggle (`record.sh`) |
| `Mod + R` | Cycle preset column widths (`1/3`, `1/2`, `2/3`, `1.0`) |
| `Mod + F` / `Mod + Shift + F` | Maximize column / Fullscreen window |
| `Mod + Shift + Space` | Toggle window floating |
| `Mod + Space` | Switch focus between tiling and floating |
| `Mod + 1..4` | Switch workspace `1–4` |
