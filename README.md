# ☕ Niri Mocha Dotfiles

> *"Like a warm cup of mocha on a rainy night—except your windows scroll infinitely and your RAM stays under 75 MB."*

A cozy, lightweight Wayland desktop built around the **Niri** scrollable-tiling compositor, **Matugen** dynamic Material You theming, and a **100% native Rust + GTK4 Layer-Shell** UI suite.

---

## ✨ Why This Setup Feels Like Home

* **Scrollable Peace of Mind:** Niri arranges windows on an infinite horizontal ribbon—no more squinting at 1/16th-screen terminal panes.
* **Chameleon Colors:** Pick a wallpaper in `theme-studio` and Matugen automatically brews a fresh, matching palette across Niri, GTK3/4, Qt5/6, Foot, Btop, Rofi, and every custom Rust widget.
* **Pure Rust, Zero Electron:** Every bar, popup, notification island, and settings drawer is written natively in Rust + GTK4.
* **Init-System Agnostic:** Built on Artix Linux (`dinit`), with automatic detection and support for `systemd`, `dinit`, `runit`, `openrc`, and `s6`.

---

## 🛠️ The 11-Piece Rust Toolkit (`src/`)

No bloated Electron apps here—just eleven snappy native utilities:

* **niri-bar** — Live status panel and auto-hide icon dock with animated workspaces and audio spectrum bars.
* **niri-titlebar** — Top-center hover island with window controls and scroll-wheel column switching.
* **niri-notify** — On-demand D-Bus notification pill with radial countdown timer and Do-Not-Disturb mode.
* **start-menu** — Fast app launcher with quick places, pinned items, and built-in math evaluation.
* **control-center** — Pop-out drawer for Wi-Fi, Bluetooth, audio sliders, brightness, and alert history.
* **layout-tuner** — Real-time slider controls for gaps, corner rounding, animations, and bar placement.
* **theme-studio** — Wallpaper browser that generates matching palettes across GTK, Qt, terminals, and widgets.
* **Plus 4 Lightweight Helpers** — `niri-shot` (captures), `niri-memboost` (RAM cleanup), `niri-super` (tap/hold Super key), and `niri-installer` (GTK4 setup wizard).

---

## 🚀 Brewing Your Setup

1. Clone the repository and enter the directory:
   ```bash
   git clone https://github.com && cd niri-mocha-dotfiles
   ```
2. Run `./install.sh` (or `./gui-install.sh` for the graphical wizard) to deploy configs, themes, and all 11 Rust binaries.
3. Run `./sync.sh` anytime to pull live tweaks back into your repo and push to GitHub.

---

*Brewed with way too much coffee and Rust by [@misterconfusd](https://github.com).*
