# Artix + Niri — Dynamic Catppuccin Mocha Rice

A minimal, matte **Catppuccin Mocha & Material You Dynamic** desktop rice built for **Arch Linux (`systemd`)** and **Artix Linux (`dinit`, `runit`, `openrc`, `s6`)** with **Niri**, featuring live wallpaper-adaptive and custom-wheel theming (`matugen`) across Niri border gradients, Waybar, Rofi, Mako, Foot, `btop`, GTK 2/3/4 (`Graphite-Dynamic`), libadwaita, and Qt5/Qt6.

I made/tested this rice on an Artix `dinit` system, so I can't guarantee it will work identically on every distro out of the box—though you can easily adapt it to Arch, Ubuntu, or other setups if you're comfortable tweaking configs. Idle RAM usage sits under ~500 MB depending on your active services.

**INSTALL AT YOUR OWN RISK.** Thanks!

## Screenshots

![Desktop Preview](assets/desktop.png)

| Overview & Bar | Applications & Launcher |
| :---: | :---: |
| ![Screenshot 1](assets/screenshot-20261208-020448.png) | ![Screenshot 2](assets/screenshot-20261208-020519.png) |

## Quick Install

```bash
git clone https://github.com/misterconfusd/niri-mocha-dotfiles.git
cd niri-mocha-dotfiles
./install.sh
```

## Overview & Components

| Category | Software / Theme |
| :--- | :--- |
| **OS & Init** | Artix Linux (`dinit` + `elogind`) / Arch Linux (`systemd`) |
| **Compositor** | [Niri](https://github.com) (`xwayland-satellite`, `xorg-xhost`) with dynamic gradient borders |
| **Dynamic Color Engine** | `matugen` (Live wallpaper extraction + custom color wheel/eyedropper + reboot persistence) |
| **Theme Studio (`Mod + C` / `Mod + W`)** | Unified GTK4 + `gtk4-layer-shell` wallpaper gallery (Fit/Fill/Center/Tile), curated presets & 5-channel manual color grader |
| **Quick Settings Control Center** | Pre-warmed GTK4 Android-style panel (`<2ms` socket toggle) with Wi-Fi/BT drawers, DND, Night Light (`gammastep`) & sliders |
| **Status Bar & Control Center** | Waybar matte pill layout + `<2ms` pre-warmed GTK4 Android Quick Settings (`control-center`) |
| **App & Emoji Launcher** | Rofi bottom-left matte launcher (synced with Waybar/CC) + `rofimoji` |
| **Terminal & TUI** | Foot (with live OSC hot-reloading) + `btop` dynamic theme |
| **Notifications** | Mako (`libnotify`) |
| **GTK 2/3/4 & libadwaita** | `Graphite-Dynamic` (auto-recolored `Graphite-Mocha` + matte menu CSS + root sync) |
| **Qt5 / Qt6 Theme** | `qt5ct` + `qt6ct` (`qt6gtk2` style + `graphite-mocha.qss` + `kvantum`) |
| **Icon & Cursor Theme** | `Fluent-dark` icons, `Adwaita` (`24px`) cursor |
| **UI & Code Fonts** | `JetBrainsMono Nerd Font` (`9pt` global default), `GoogleSansCode Nerd Font`, `Noto Fonts Emoji` |
| **File Manager & Archives** | Thunar (`gvfs-mtp`, `tumbler`, `ffmpegthumbnailer`) + `xarchiver` ("Extract Here" custom action) |
| **Desktop Icons** | `xfdesktop` transparent icon overlay with native Thunar folder shortcuts & removable drive support |
| **Screenshots & Recording** | `grim` + `slurp` + `swappy` / `satty` (`wl-clipboard`), `gpu-screen-recorder` (60fps hardware HEVC) |
| **Image & Media Viewers** | Viewnior, `mpv` |
| **Audio & Utilities** | PipeWire (`pipewire-pulse`, `pipewire-alsa`), `pamixer`, `pavucontrol`, `brightnessctl` |

## Keybindings (Niri)

| Shortcut | Action |
| :--- | :--- |
| `Mod + Return` | Open terminal (`foot`) |
| `Mod + D` | Application launcher (`rofi -show drun`) |
| `Mod + W` | Visual 1:1 rounded wallpaper picker (`wallpaper-picker`) |
| `Mod + C` | Interactive color wheel, eyedropper & palette picker (`color-picker`) |
| `Mod + .` | Emoji picker (`rofimoji`) |
| `Mod + B` | Launch browser (`brave`) |
| `Mod + Q` | Close focused window |
| `Mod + Tab` | Toggle Niri Overview |
| `Print` | Region screenshot + annotate (`screenshot-edit` via `grim` + `slurp` + `swappy`) |
| `Shift + Print` | Region screenshot directly to clipboard (`wl-copy`) |
| `Ctrl + Print` | Full-screen screenshot + annotate (`satty`) |
| `Mod + U` | 60fps hardware screen recording toggle (`record.sh` via `gpu-screen-recorder`) |
| `Mod + R` | Cycle preset column widths (`1/3`, `1/2`, `2/3`, `1.0`) |
| `Mod + F` / `Mod + Shift + F` | Maximize column / Fullscreen window |
| `Mod + Shift + Space` | Toggle window floating |
| `Mod + Space` | Switch focus between tiling and floating |
| `Mod + 1..4` | Switch workspace `1–4` |

---

## ⌨️ Keybindings (`~/.config/niri/config.kdl`)

| Keybinding / Trigger | Action |
| :--- | :--- |
| `Mod + Return` | Open terminal (`foot`) |
| `Mod + D` / Leftmost Bar Icon (``) | Open Rofi Application Launcher |
| Rightmost Bar Icon (``) | Slide-in Rust Quick Settings Control Center (`control-center`) |
| `Mod + W` | Open Theme Studio — Wallpapers & scaling modes (`theme-studio`) |
| `Mod + C` | Open Theme Studio — Color presets & 5-channel grader (`theme-studio`) |
| `Mod + E` | Open File Manager (`thunar`) |
| `Mod + .` | Open Emoji Picker (`rofimoji`) |
| `Mod + Q` | Close focused window |
| `Mod + F` | Maximize column |
| `Mod + Shift + F` | Fullscreen window |
| `Mod + H / J / K / L` | Focus left / down / up / right |
| `Mod + 1..9` | Switch workspace `1..9` |
| `Print` / Control Center `Shot` | Interactive area screenshot (`grim` + `slurp` + `swappy`) |

---

## 🚀 Installation & Sync

```bash
git clone https://github.com ~/niri-mocha-dotfiles
cd ~/niri-mocha-dotfiles
chmod +x install.sh sync.sh
./install.sh
```

> **Tip for Brave Browser:** Open `brave://settings/appearance` and set **Theme → Use GTK** once so Brave tabs and toolbars hot-reload live whenever you switch wallpapers or color grades.
