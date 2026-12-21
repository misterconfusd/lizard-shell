🦎 Lizard Shell

<div align="center">

<a href="https://github.com/misterconfusd/lizard-shell">
<img src="https://readme-typing-svg.demolab.com?font=JetBrains+Mono&weight=700&size=30&duration=3000&pause=1000&color=65E6AD&center=true&vCenter=true&width=650&lines=Lizard+Shell;A+desktop+that+adapts+to+you.;Rust+%2B+GTK4+%2B+Niri+%2B+Matugen" alt="Lizard Shell animated title"/>
</a>

A fast, cohesive, Matugen-reactive Wayland desktop environment.

Native Rust + GTK4 · Niri · Matugen · Wayland

![Rust](https://img.shields.io/badge/Rust-Native-orange?style=for-the-badge&logo=rust) ![GTK4](https://img.shields.io/badge/GTK-4-4A86CF?style=for-the-badge&logo=gtk) ![Wayland](https://img.shields.io/badge/Wayland-Native-FF69B4?style=for-the-badge) ![Niri](https://img.shields.io/badge/Compositor-Niri-8A2BE2?style=for-the-badge) ![Matugen](https://img.shields.io/badge/Theming-Matugen-65CDAA?style=for-the-badge) ![GitHub Stars](https://img.shields.io/github/stars/misterconfusd/lizard-shell?style=for-the-badge&color=yellow)

Overview · Features · Installation · Keybinds · Credits

Lightweight by design. Beautiful by nature. Yours by customization.

</div>

🌌 Overview

Lizard Shell is a cohesive, modular Wayland desktop environment built using native Rust + GTK4 (gtk4-layer-shell), designed around the scrollable-tiling workflow of the Niri compositor.

Instead of relying on heavyweight desktop environments, Lizard Shell brings together purpose-built native applications, background utilities, desktop widgets, and configuration tools into one unified experience.

Every component is designed to share a consistent visual identity through Matugen-powered dynamic theming, rounded interfaces, smooth animations, and native Wayland integration.

✨ Design principles
🦀 Native performance — Rust-powered applications and GTK4 interfaces.
🪶 Lightweight — Modular applications and optional background components.
🎨 Dynamic appearance — Wallpaper-derived Matugen color synchronization.
🧩 Modularity — Independent desktop components and utilities.
⚡ Responsiveness — Event-driven interfaces and efficient rendering.
🖥️ Wayland-first — Designed specifically around Niri.
✨ Features

<table>
<tr>
<td width="50%">

🎨 Dynamic theming
Matugen wallpaper colors
GTK4 styling
10-role color studio
Dynamic wallpaper gallery
Consistent application styling

</td>
<td width="50%">

⚡ Native desktop
Rust + GTK4
Wayland Layer Shell
Niri integration
D-Bus communication
Cairo graphics

</td>
</tr>
<tr>
<td>

🧩 Modular experience
Reorderable status bar
Application launcher
Control Center
Desktop widgets
Native utilities

</td>
<td>

🪄 Visual effects
Animated workspaces
Rounded floating panels
Audio visualizations
Glowing telemetry rings
Smooth interaction effects

</td>
</tr>
</table>

🧱 Core Components
01 · lizard-bar

A modular, animated status bar.

Live drag-and-drop pill reordering.
Individual right-click module menus.
Animated workspace indicators.
USB and Bluetooth mount/eject controls.
Dynamic system information.
Matugen-reactive styling.
02 · lizard-menu

A paginated application launcher.

4 × 4 application grid.
Square 1:1 application tiles.
Animated page indicators.
Top-four most-used application dock.
Right-hand profile and power sidebar.
Built-in mathematical search.
File search.
Click-outside auto-close.
03 · lizard-cc

A unified quick-settings Control Center.

5 × 2 scrollable quick-toggle grid.
Square 1:1 toggle tiles.
Inline Sleep, Lock, Reboot and Power Off confirmations.
Rounded audio visualizer.
Vertical volume and microphone sliders.
Brightness controls.
Notification history.
Recording and VPN indicators.
Click-outside auto-close.
04 · lizard-settings

System & Rice Settings.

An extensive configuration application with an alphabetical A → Z sidebar.

Section	Features
About	System information
App Styling	Application appearance
Bar & Modules	Status bar customization
Default Apps	Application defaults
Desktop & Widgets	Desktop customization
Display & Power	Display and power settings
Fonts & Icons	Typography and icon themes
Input & IME	Keyboard and input methods
Personalization	Colors and wallpaper gallery
Popups & Menus	Popup customization
Storage	Storage information
Updates & Packages	Package management
Windows & Niri	Window and compositor settings

Personalization highlights

10-role color studio.
Square 1:1 wallpaper gallery.
Matugen color synchronization.
Appearance customization.
05 · lizard-widgets — Optional

A collection of 20 draggable desktop widgets.

Built using GTK4 and Cairo with 20px grid snapping and Matugen color synchronization.

Widget	Description
Weather Station	Manual-sync weather
System Telemetry	270° glow-arc rings
Orbit Rings	Concentric orbit visualization
Network Graph	Network traffic visualization
Mond Clock	Minimal lunar clock
Analog Clock	Analog time display
Digital Clock	Minimal digital clock
Binary Clock	Binary BCD clock
Thermals	Temperature and power gauge
Audio Wave	60 FPS VSync liquid-wave visualizer
Calendar	Desktop calendar
Pomodoro	Zen productivity canvas
Scratchpad	Quick notes
App Folder	Application collections
Contacts	Contact shortcuts
Calculator	Desktop calculator
06 · lizard-titlebar

Interactive top-center hover island.

Window controls.
Hover-based interaction.
Scroll-wheel column switching.
07 · lizard-notify

On-demand notification interface.

D-Bus notification integration.
Floating notification pill.
Radial countdown timer.
Do-Not-Disturb mode.
08 · lizard-ime — Optional

Native Wayland Sinhala input method.

Uses the zwp_input_method_v2 protocol.

Built-in Helakuru-compatible Sinhala phonetic rules.
Custom .conf keyboard layouts.
Approximately 1.2 MB RAM target.
0% idle CPU target.
09 · Lightweight Utilities
Utility	Description
lizard-shot	Region and fullscreen screenshots with annotation HUD
lizard-memboost	On-demand memory cleanup
lizard-super	Super-key tap/hold daemon
lizard-installer	GTK4 installation wizard
🎨 Visual Identity

Lizard Shell focuses on a unified desktop aesthetic.

Floating, rounded GTK4 surfaces.
Compact spacing and square application tiles.
Wallpaper-reactive colors.
Smooth hover and interaction transitions.
Animated workspaces.
Cairo-powered visualizations.
Consistent typography and icons.
Animation philosophy

Animations should make the desktop feel alive without wasting resources.

Effect	Approach
Hover transitions	GTK CSS
Workspace indicators	GTK animations
Audio visualization	Cairo rendering
Telemetry rings	Cairo drawing
Popup transitions	Lightweight animations
Theme updates	Matugen palette synchronization
Widget positioning	GTK event-driven interaction

Hidden visualizers should avoid unnecessary redraws wherever possible.

📸 Screenshots

Screenshots can be added as the project develops.

Recommended showcase:

Full desktop overview.
Lizard Bar.
Application Launcher.
Control Center.
System Settings.
Desktop Widgets.
Wallpaper and color studio.
🚀 Installation

Platform: Arch Linux and compatible Arch-based distributions.

Lizard Shell includes an installation script and a GTK4 graphical installer.

1. Clone the repository
bash
git clone https://github.com/misterconfusd/lizard-shell.git
cd lizard-shell

2. Run the installer
bash
chmod +x install.sh
./install.sh


The installer handles core desktop package installation and offers optional desktop tools.

3. Graphical installer

Alternatively, launch the graphical installer:

bash
./gui-install.sh


The GUI launcher uses the repository's bin/lizard-installer when available, or attempts its configured fallback.

Installation scripts
Script	Purpose
install.sh	Main system installer
gui-install.sh	Graphical installer launcher
bootstrap.sh	Bootstrap/setup entry point
sync.sh	Reserved synchronization script
Important: Review installation scripts before running them. The main installer uses pacman and sudo to install system packages and may configure system-level components.
⌨️ Keybinds

The following are the documented default desktop bindings.

Category	Keybind	Action
Launcher	Super (Tap)	Toggle Lizard Menu
Terminal	Mod + Enter	Open Foot
Browser	Mod + B	Launch browser
Emoji	Mod + .	Open Rofimoji
Input	Ctrl + Space	Toggle IME layout
Screenshot	Print	Region screenshot + annotation
Screenshot	Shift + Print	Fullscreen screenshot
Windows	Mod + Q	Close focused window
Windows	Mod + F	Maximize column
Windows	Mod + V	Toggle floating
Navigation	Mod + H	Focus left column
Navigation	Mod + L	Focus right column
Workspace	Mod + 1..9	Switch workspace

Mod refers to the configured Niri modifier key.

🎨 Dynamic Theming

Lizard Shell integrates with Matugen for wallpaper-derived Material You colors.

The goal is to maintain a consistent palette throughout the desktop.

text
              WALLPAPER
                  │
                  ▼
               MATUGEN
                  │
                  ▼
             COLOR PALETTE
                  │
       ┌──────────┼──────────┐
       │          │          │
       ▼          ▼          ▼
    Lizard     Lizard     Lizard
      Bar       Menu        CC
       │          │          │
       └──────────┼──────────┘
                  │
       ┌──────────┼──────────┐
       ▼          ▼          ▼
    Settings   Widgets    Notify

Recommended themes
Graphite GTK Theme
Fluent Icon Theme
Matugen
🗂️ Repository Structure

The current repository is organized around configuration files, application binaries, source code, themes and installation utilities.

text
lizard-shell/
│
├── .config/
├── .local/
├── assets/
├── bin/
├── icons/
├── kvantum-themes/
│   └── GraphiteDark/
├── qt6ct-qss/
├── src/
├── themes/
│   └── Graphite-Mocha/
├── wallpapers/
│
├── bootstrap.sh
├── gui-install.sh
├── install.sh
├── sync.sh
└── README.md

🪶 Performance Philosophy

Lizard Shell is designed around lightweight native applications.

Its performance goals include:

Native Rust application logic.
Minimal unnecessary background activity.
Event-driven UI updates.
Efficient GTK4 and Cairo rendering.
Optional desktop components.
Avoiding unnecessary visual redraws.
Independent desktop utilities.

Resource figures and performance targets should be treated as design goals unless accompanied by reproducible benchmarks.

🤝 Contributing

Contributions, bug reports, feature requests and ideas are welcome!

Fork the repository.
Create a feature branch.
Implement your changes.
Test the affected component.
Submit a pull request.
bash
git checkout -b feature/my-feature
git commit -m "feat: improve desktop component"
git push origin feature/my-feature


Keep contributions modular, lightweight and consistent with the existing project architecture.

🙏 Credits

Special thanks to the projects and developers that make Lizard Shell possible.

Niri — Scrollable-tiling Wayland compositor.
Matugen — Dynamic wallpaper color generation.
Vince Liuice — Graphite themes and Fluent icons.
GTK — Native graphical toolkit.
Rust — Systems programming language.
📄 License

See the repository for licensing information.

<div align="center">

🦎 LIZARD SHELL

A desktop that adapts to you.

Built with Rust. Designed for Wayland. Powered by customization.

⭐ Star this repository

🐛 Report an issue

⬆ Back to top

</div>
