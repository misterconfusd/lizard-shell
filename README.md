# 🦎 Lizard Shell

A fast, cohesive, Matugen-reactive Wayland desktop environment built in native **Rust + GTK4 (`gtk4-layer-shell`)** for the **Niri** scrollable-tiling compositor.

---

## ✨ Core Components

* **`lizard-bar`** — Modular status bar with live drag-and-drop pill reordering, per-module right-click menus, USB/Bluetooth mount & eject controls, and animated workspaces.
* **`lizard-menu`** — Paginated `4×4` `1:1` app launcher with page dots, top-4 most-used app dock, right-hand profile & power sidebar, built-in math/file search, and click-outside auto-close.
* **`lizard-cc`** — Matugen-synced Control Center popup with a `5×2` scrollable `1:1` quick-toggle & shortcut grid, inline confirmation prompts for Sleep/Lock/Reboot/Power Off, pill-rounded audio visualizer, vertical volume/mic/brightness sliders, notification history with recording/VPN indicator dots, and click-outside auto-close.
* **`lizard-settings`** — Full-featured System & Rice Settings app with an **A → Z** sidebar covering **About**, **App Styling**, **Bar & Modules**, **Default Apps**, **Desktop & Widgets**, **Display & Power**, **Fonts & Icons**, **Input & IME**, **Personalization** (10-role color studio & `1:1` square wallpaper gallery), **Popups & Menus**, **Storage**, **Updates & Packages**, and **Windows & Niri**.
* **`lizard-widgets`** *(Optional)* — **20 draggable, `20px` grid-snapping GTK4 + Cairo widgets** with live Matugen color sync, manual-sync Weather Station, `270°` Glow-Arc System Telemetry Rings, Concentric Orbit Rings, Network Traffic Graph, Mond / Analog / Minimal Digital / Binary BCD Clocks, Thermals & Power Gauge, 60 FPS Vsync Liquid Wave Audio Visualizer, Calendar, Zen Pomodoro Canvas, Scratchpad, App Folder, Contacts, and Calculator.
* **`lizard-titlebar`** — Top-center hover island with window controls and scroll-wheel column switching.
* **`lizard-notify`** — On-demand D-Bus notification pill with radial countdown timer and Do-Not-Disturb mode.
* **`lizard-ime`** *(Optional)* — Zero-dependency (`~1.2 MB` RAM, `0%` idle CPU) Wayland `zwp_input_method_v2` engine with built-in Helakuru-compatible Sinhala Phonetic rules and custom `.conf` layout support.
* **Lightweight Utilities** — `lizard-shot` (edge-to-edge region & fullscreen screenshot tool with Matugen glass annotation HUD), `lizard-memboost` (instant RAM cleanup), `lizard-super` (tap/hold `Super` key daemon), and `lizard-installer` (GTK4 setup wizard).

---

## 🚀 Quick Install (Arch Linux)

```bash
curl -fsSL https://githubusercontent.com | bash
```

Or clone and run manually:

```bash
git clone https://github.com ~/lizard-shell
cd ~/lizard-shell
./install.sh
```

---

## ⌨️ Default Keybinds

| Category | Keybind | Action |
| :--- | :--- | :--- |
| **Launchers & Menus** | `Super` (Tap) | Toggle `lizard-menu` |
| | `Mod + Enter` | Open `foot` terminal |
| | `Mod + B` | Launch browser |
| | `Mod + .` | Open `rofimoji` emoji picker |
| | `Ctrl + Space` | Toggle active `lizard-ime` layout |
| **Screenshots** | `Print` | Region screenshot + annotation HUD (`lizard-shot`) |
| | `Shift + Print` | Fullscreen screenshot |
| **Windows & Columns** | `Mod + Q` | Close focused window |
| | `Mod + F` | Maximize column |
| | `Mod + V` | Toggle floating window |
| | `Mod + H / L` | Focus left / right column |
| | `Mod + 1..9` | Switch workspace |

---

## 🎨 Credits

* **[vinceliuice](https://github.com)** — Creator of the **Graphite GTK / KDE / Kvantum themes** and **Fluent icon theme**.
* **[Matugen](https://github.com)** — Material You dynamic color generation from wallpapers.
* **[Niri](https://github.com)** — Scrollable-tiling Wayland compositor.
