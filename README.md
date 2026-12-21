# ☕ Niri Mocha Dotfiles

> *"Like a warm cup of mocha on a rainy night—except your windows scroll infinitely and your RAM stays under 75 MB."*

A cozy, lightweight Wayland desktop built around the **Niri** scrollable-tiling compositor, **Matugen** dynamic Material You theming, and a **100% native Rust + GTK4 Layer-Shell** UI suite.

---

## ✨ Why This Setup Feels Like Home

* **Scrollable Peace of Mind:** Niri arranges windows on an infinite horizontal ribbon—no more squinting at 1/16th-screen terminal panes.
* **Chameleon Colors & 10-Role Color Studio:** Pick a wallpaper from the **3-per-row 1:1 rounded square gallery** or dial in all **10 semantic color roles** (`Accent`, `Secondary`, `Bg`, `Card`, `Card Hi`, `Text`, `Subtext`, `Border`, `Dim Edge`, `Urgent`) with HSV sliders and **Auto-Harmonize** in **Settings (`mocha-settings`)**.
* **Pure Rust, Zero Electron:** Every bar, popup, notification island, desktop widget, and settings drawer is written natively in Rust + GTK4.
* **Init-System Agnostic:** Built on Artix Linux (`dinit`), with automatic detection and support for `systemd`, `dinit`, `runit`, `openrc`, and `s6`.

---

## 🛠️ The Native Rust Toolkit (`src/`)

* **niri-bar** — Modular status bar with live drag-and-drop pill reordering, per-module right-click menus, USB/Bluetooth mount & eject controls, and animated workspaces.
* **niri-titlebar** — Top-center hover island with window controls and scroll-wheel column switching.
* **niri-notify** — On-demand D-Bus notification pill with radial countdown timer and Do-Not-Disturb mode.
* **start-menu** — Paginated 4×4 1:1 app launcher with page dots, top-4 most-used app dock, right-hand profile & power sidebar, built-in math/file search, and click-outside auto-close.
* **control-center** — Matugen-synced popup with a 5×2 scrollable 1:1 quick-toggle & shortcut grid, inline confirmation prompts for Sleep/Lock/Reboot/Power Off, pill-rounded audio visualizer, vertical volume/mic/brightness sliders, notification history with recording/VPN indicator dots, and click-outside auto-close.
* **mocha-settings** — Full-featured System & Rice Settings app with an **A → Z** sidebar covering **About**, **App Styling**, **Bar & Modules**, **Default Apps**, **Desktop & Widgets**, **Display & Power**, **Fonts & Icons**, **Input & IME**, **Personalization** (10-role color studio & 1:1 square wallpaper gallery), **Popups & Menus**, **Storage**, **Updates & Packages**, and **Windows & Niri**.
* **Optional Desktop & Widgets Suite (`niri-widgets`)** — **20 draggable, 20px grid-snapping GTK4 + Cairo widgets** with live Matugen color sync, zero-background-polling manual-sync **Weather Station** (with sculpted cloud/sun animations, city finder & 3-slot hourly forecast), **270° Glow-Arc System Telemetry Rings**, **Concentric Orbit Rings**, smooth Bezier **Network Traffic Graph**, **Mond / Analog / Minimal Digital / Binary BCD Clocks**, **Thermals & Power Gauge**, **Thermal Pulse HUD**, **60 FPS Vsync Liquid Wave Audio Visualizer**, **Calendar**, **Zen Pomodoro Canvas** (scroll-to-adjust duration), **Scratchpad**, **App Folder**, **Contacts**, and **Calculator**.
* **Optional Native Rust IME (`niri-ime`)** — Zero-dependency (`~1.2 MB` RAM, `0%` idle CPU) Wayland `zwp_input_method_v2` engine with built-in Helakuru-compatible Sinhala Phonetic rules and custom `.conf` layout support.
* **Lightweight Helpers** — `niri-shot` (edge-to-edge region & fullscreen capture with Matugen glass annotation HUD), `niri-memboost` (RAM cleanup), `niri-super` (tap/hold Super key), and `niri-installer` (GTK4 setup wizard).

---

## ⌨️ Cozy Keybinds Cheat Sheet

| Category | Keybind | Action |
| :--- | :--- | :--- |
| **Launchers & Apps** | `Super` (Tap) | Open `start-menu` |
| | `Mod + Enter` | Open `foot` terminal |
| | `Mod + B` | Launch Brave browser |
| | `Mod + .` | Open `rofimoji` emoji picker |
| | `Ctrl + Space` | Toggle active `niri-ime` input layout (optional) |
| | `Mod + D` | Toggle `niri-widgets` desktop overlay to front / background (optional) |
| **Settings & Tools** | `Mod + Shift + L` | Open Official **Settings** (`mocha-settings`) |
| | `Mod + W` | Open **Settings -> Personalization** (Wallpapers & 10-Role Colors) |
| | `Mod + C` | Pick screen color (`color-picker`) |
| | `Print` | Take screenshot (`niri-shot`) |
| | `Mod + U` | Toggle screen recording (`record.sh`) |
| **Window & Ribbon Flow** | `Mod + Q` | Close focused window |
| | `Mod + Tab` | Toggle Niri Overview mode |
| | `Mod + Left / Right` | Focus previous / next column |
| | `Mod + Shift + Left / Right` | Move column left / right |
| | `Mod + 1..4` | Switch workspace `1`–`4` |
| | `Mod + Shift + 1..4` | Move column to workspace `1`–`4` |
| | `Mod + R` | Cycle preset column widths |
| | `Mod + F` / `Mod + Shift + F` | Maximize column / True fullscreen |
| | `Mod + Shift + Space` | Toggle floating window |
| | `Mod + Space` | Switch focus between tiling & floating |
| | `Mod + - / =` (or `Mod + Ctrl + Arrows`) | Resize window width & height |
| **System & Media** | `XF86Audio*` | Volume up / down / mute with OSD |
| | `Mod + Shift + /` | Show Niri hotkey overlay |
| | `Mod + Shift + E` | Exit Niri session |

---

## 🚀 Brewing Your Setup

1. Clone the repository and enter the directory:
   ```bash
   git clone https://github.com && cd niri-mocha-dotfiles
   ```
2. Run `./install.sh` (or `./gui-install.sh` for the graphical wizard) to deploy configs, themes, and all native Rust binaries.
3. Run `./sync.sh` anytime to pull live tweaks back into your repo and push to GitHub.

---

## 🙏 Special Thanks

A warm cup of mocha and huge gratitude to the creators and communities who made this setup possible:

* **[vinceliuice](https://github.com/vinceliuice)** — Creator of the **Graphite GTK theme**, **Orchis KDE/Kvantum theme**, and **Fluent icon theme** that give this desktop its cozy foundation.
* **[YaLTeR](https://github.com/yalter)** — Creator of the **Niri** scrollable-tiling Wayland compositor.
* **[InioX](https://github.com/InioX)** — Creator of **Matugen**, powering the dynamic Material You color generation across the entire rice.
* **The Core App & Toolkit Maintainers** — The developers behind **GTK4 & gtk4-layer-shell**, **Rust**, **Foot**, **Rofi / rofimoji**, **Btop**, **Thunar**, **Xfdesktop**, **Qt5ct / Qt6ct**, **Kvantum**, and **gpu-screen-recorder**.
* **Artix & Arch Linux Communities** — For giving me way more freedom than Microslop ever did.

---

## 🤖 A Quick Honest Note

Most of the Rust and shell code in this repository—as well as this `README.md`—was written with the help of AI, while the **UI design, layout ideas, aesthetic direction, and endless late-night tweaking** were crafted by me.

Just because AI helped write the words above doesn’t make my **Special Thanks** any less real—every bit of gratitude to the theme makers, app developers, and Linux ricing community comes straight from the heart. ☕❤️

Feel free to contact me via **[My Telegram account](https://t.me/mrconfusd)**

---

*Brewed with way too much coffee and Rust by [@misterconfusd](https://github.com/misterconfusd).*
