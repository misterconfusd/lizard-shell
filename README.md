# Niri Mocha Dotfiles

A lightweight, cohesive Wayland desktop environment built around **Niri**, **Matugen** dynamic Material You theming, and a **100% native Rust + GTK4 Layer-Shell** UI suite (~73 MB total real PSS footprint).

## Native Rust Desktop Suite (`src/`)

| Binary | Role | Idle RAM (PSS) | Highlights |
| :--- | :--- | :---: | :--- |
| **`niri-bar`** | Status Bar & Auto-Hide Dock | `13.8 MB` | Dual-mode (`Full Bar` / `Pure Icon Dock`) toggled live via `layout-tuner`, animated workspace pills, custom SVG CPU/RAM icons, 8-band Goertzel audio spectrum visualizer |
| **`niri-titlebar`** | Top Dynamic Window Island | `9.9 MB` | Magnetic top-center hover reveal showing focused app icon/title, direct window controls (Float, Center, Maximize, Fullscreen, Close), and scroll-wheel column switching |
| **`niri-notify`** | Dynamic Island Notifications | `0.0 MB` *(on-demand)* | D-Bus (`org.freedesktop.Notifications`) auto-activated pill with Cairo radial countdown ring, hover/click detail expansion, DND mode, and history integration |
| **`start-menu`** | Command & App Launcher | `0.0 MB` *(on-demand)* | Instant launcher with Quick Places, pinned apps, live math evaluator (`1+1`), file search, borderless search morphing, and native right-click/power popovers |
| **`control-center`** | Quick Settings & Alerts | `0.0 MB` *(on-demand)* | Network, Bluetooth, audio sliders, brightness, Do-Not-Disturb toggle, and notification history drawer |
| **`layout-tuner`** | Live Geometry & Mode Tweaker | `0.0 MB` *(on-demand)* | Real-time Niri gaps, corner radii, animations, window island toggle, and `Bottom Bar` / `Top Bar` / `Pure Icon Dock` switcher |
| **`theme-studio`** | Matugen Wallpaper & Color Studio | `0.0 MB` *(on-demand)* | Live wallpaper picker and Material You palette generator across Niri, GTK4, Foot, and all Rust widgets |

| **niri-shot** | Screenshot & Region Capture | 0.0 MB *(on-demand)* | Fast Wayland region and screen capture utility |

| **niri-memboost** | Memory Optimizer | 0.0 MB *(on-demand)* | Lightweight RAM cleanup helper |
| **niri-super** | Super-Key Action Handler | 0.0 MB *(on-demand)* | Smart tap-vs-hold Super key dispatcher |
| **niri-installer** | GTK4 GUI Installer | 0.0 MB *(on-demand)* | Interactive graphical setup wizard for Arch & Artix init systems |

## Quick Install & Sync

```bash
./install.sh   # Builds all 11 Rust binaries, configures D-Bus activation, and links configs
./sync.sh      # Syncs live configs back to repo and pushes to GitHub
```
