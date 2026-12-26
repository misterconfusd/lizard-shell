mod theme_mod;
mod system_mod;
use gtk4::gdk::Display;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CssProvider, DropDown,
    EventControllerKey, Image as GtkImage, Revealer, RevealerTransitionType, Label, Orientation, PolicyType, Scale, ScrolledWindow, ListBox, ListBoxRow, SearchEntry, Stack, Switch,
    StackTransitionType, Window,
};
use std::{
    cell::{Cell, RefCell},
    fs,
    process::{Command, Stdio},
    rc::Rc,
    sync::{mpsc, OnceLock},
    thread,
    time::Duration,
};

const STATIC_CSS: &str = "
/* Smooth GTK4 transitions across widgets */
button, .sm-place-chip, .sm-pin-btn, .sm-dock-btn, .sm-ctx-btn, .sm-clear-btn {
    transition: background-color 160ms cubic-bezier(0.22, 1, 0.36, 1),
                color 160ms cubic-bezier(0.22, 1, 0.36, 1),
                border-color 160ms cubic-bezier(0.22, 1, 0.36, 1),
                opacity 160ms cubic-bezier(0.22, 1, 0.36, 1);
}
row, list row, .sm-row {
    transition: background-color 150ms cubic-bezier(0.22, 1, 0.36, 1),
                color 150ms cubic-bezier(0.22, 1, 0.36, 1),
                border-color 150ms cubic-bezier(0.22, 1, 0.36, 1),
                opacity 150ms cubic-bezier(0.22, 1, 0.36, 1);
}
entry, .sm-search-pill {
    transition: background-color 160ms cubic-bezier(0.22, 1, 0.36, 1),
                border-color 160ms cubic-bezier(0.22, 1, 0.36, 1),
                opacity 160ms cubic-bezier(0.22, 1, 0.36, 1);
}
revealer > * {
    transition: opacity 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

* { font-family: 'JetBrainsMono Nerd Font', 'DejaVu Sans Mono'; }
window.lt-backdrop, window.lt-backdrop.background { background: transparent; border: none; box-shadow: none; }
.lt-win { border-radius: 0px; padding: 8px; }
.lt-title { font-weight: 600; font-size: 13.5pt; }
.ms-sub, .lt-sub { font-size: 8.8pt; opacity: 0.70; }
.ms-card, .lt-card {
    background-color: rgba(255, 255, 255, 0.045);
    border: 1px solid rgba(255, 255, 255, 0.09);
    border-radius: 10px;
    padding: 12px 14px;
    box-shadow: none;
}
.ms-panel-box {
    background-color: rgba(255, 255, 255, 0.035);
    border: 1px solid rgba(255, 255, 255, 0.09);
    border-radius: 10px;
    padding: 10px;
}
.ms-sec, .lt-sec { font-weight: 600; font-size: 10pt; opacity: 0.92; margin-top: 4px; margin-bottom: 2px; }
.ms-lbl, .lt-lbl, dropdown label { font-size: 9.4pt; font-weight: 500; }
.lt-val { font-size: 9pt; font-weight: 600; min-width: 44px; opacity: 0.9; }
.ms-btn, .lt-btn {
    background: rgba(255, 255, 255, 0.075);
    border-radius: 8px;
    padding: 7px 12px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    font-weight: 500;
    font-size: 9.2pt;
}
.ms-btn:hover, .lt-btn:hover { background: rgba(255, 255, 255, 0.14); }
switch {
    min-width: 40px; min-height: 20px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.15);
    border: none;
    padding: 2px;
    transition: background-color 150ms ease;
}
switch slider {
    min-width: 16px; min-height: 16px;
    border-radius: 999px;
    background: #f4f6fb;
    box-shadow: 0 1px 3px rgba(0,0,0,0.35);
}
.ms-row, .lt-toggle-row { padding: 5px 4px; min-height: 30px; }
dropdown button {
    background: rgba(255, 255, 255, 0.075);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 8px;
    padding: 5px 10px;
    min-height: 30px;
    font-size: 9.2pt;
}

.ms-slider-row {
    background-color: rgba(255, 255, 255, 0.035);
    border: 1px solid rgba(255, 255, 255, 0.085);
    border-radius: 10px;
    padding: 9px 14px;
    margin: 2px 0;
}

.ms-action-row {
    padding: 8px 4px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
}
.ms-action-row:last-child { border-bottom: none; }
.ms-row-title { font-size: 9.5pt; font-weight: 500; }
.ms-row-sub { font-size: 8.2pt; opacity: 0.65; }
entry.ms-search {
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.09);
    border-radius: 8px;
    padding: 5px 10px;
    min-height: 32px;
    font-size: 9pt;
}
.ms-page-title { font-size: 14pt; font-weight: 600; margin-bottom: 2px; }
list.ms-nav { background: transparent; border: none; }
list.ms-nav row {
    border-radius: 8px;
    padding: 7px 10px;
    margin: 2px 0;
    border: none;
    outline: none;
    font-size: 9.4pt;
    font-weight: 500;
    transition: background-color 140ms ease, color 140ms ease;
}
list.ms-nav row:hover { background: rgba(255, 255, 255, 0.07); }
progressbar trough { min-height: 8px; border-radius: 999px; background: rgba(255, 255, 255, 0.12); }
progressbar progress { min-height: 8px; border-radius: 999px; }
scrollbar, scrollbar trough, scrollbar slider { min-width: 0; min-height: 0; opacity: 0; background: transparent; border: none; }
scrolledwindow undershoot.top, scrolledwindow undershoot.bottom,
scrolledwindow undershoot.left, scrolledwindow undershoot.right,
scrolledwindow overshoot.top, scrolledwindow overshoot.bottom,
scrolledwindow overshoot.left, scrolledwindow overshoot.right { background: none; background-image: none; box-shadow: none; }
.ts-drawer { border-radius: 14px; padding: 14px; }
.ts-title { font-weight: 800; font-size: 9; }
.ts-sub { font-size: 9; opacity: 0.78; }
dropdown button { background: rgba(128,128,128,0.14); border: 1px solid rgba(128,128,128,0.22); border-radius: 8px; padding: 4px 8px; min-height: 28px; font-size: 9; }
.ts-card { background: rgba(128,128,128,0.10); border: 1px solid rgba(128,128,128,0.18); border-radius: 11px; padding: 10px 12px; }
.ts-input { border-radius: 9px; padding: 4px 10px; min-height: 30px; border: 1px solid rgba(128,128,128,0.22); outline: none; }
.ts-btn { background: rgba(128,128,128,0.15); border-radius: 8px; padding: 7px 10px; border: 1px solid rgba(128,128,128,0.14); font-weight: 600; font-size: 9; }
.ts-btn:hover { background: rgba(128,128,128,0.25); }
.ts-btn.accent { font-weight: 800; border: none; }
.ts-wall-item { border-radius: 9px; padding: 4px; background: rgba(128,128,128,0.08); border: 2px solid transparent; }
.ts-wall-item picture { border-radius: 6px; }
.ts-swatch-dot { min-width: 13px; min-height: 13px; border-radius: 999px; border: 1px solid rgba(128,128,128,0.35); }
.ts-role-btn { border-radius: 8px; padding: 5px 7px; background: rgba(128,128,128,0.12); border: 1.5px solid transparent; font-size: 9; font-weight: 700; }
.ts-role-btn:checked { background: rgba(128,128,128,0.26); border-color: currentColor; }
stackswitcher { background: rgba(128,128,128,0.12); border-radius: 9px; padding: 3px; }
stackswitcher button { border-radius: 7px; padding: 4px 10px; background: transparent; border: none; }
stackswitcher button:checked { font-weight: 800; }
popover.background > contents { border-radius: 10px; padding: 6px; }
scrollbar, scrollbar trough, scrollbar slider { min-width: 0; min-height: 0; opacity: 0; }

stackswitcher button:checked { font-weight: 600; }
scale trough { min-height: 8px; border-radius: 999px; background-color: rgba(128, 128, 128, 0.22); }
scale highlight { min-height: 8px; border-radius: 999px; }
scale slider { min-width: 14px; min-height: 14px; border-radius: 999px; margin: -3px 0; }
popover.background, popover.background > contents { border-radius: 12px; padding: 6px; }
popover modelbutton, popover row { border-radius: 7px; padding: 4px 8px; }
scrollbar, scrollbar trough, scrollbar slider { min-width: 0; min-height: 0; opacity: 0; }
";

#[derive(Clone, Copy)]
struct LayoutCfg {
    // Tab 1: Windows & Motion (Niri)
    win_r: i32,
    win_bw: i32,
    win_gaps: i32,
    win_struts: i32,
    anim_on: bool,
    anim_slowdown: i32,
    titlebars: bool,
    hot_corners: bool,
    focus_follows_mouse: bool,
    always_center: bool,
    // Tab 2: Unified Bar & Dock (lizard-bar)
    bar_pos: u32, // 0=Bottom Bar, 1=Top Bar, 2=Pure Icon Dock (Auto-Hide)
    bar_h: i32,
    bar_r: i32,
    bar_r_tl: i32,
    bar_r_tr: i32,
    bar_r_br: i32,
    bar_r_bl: i32,
    bar_pill_r: i32,
    bar_bw: i32,
    bar_bw_t: i32,
    bar_bw_r: i32,
    bar_bw_b: i32,
    bar_bw_l: i32,
    bar_pad: i32,
    bar_margin_v: i32,
    bar_margin_h: i32,
    show_center_app: bool,
    show_visualizer: bool,
    show_net: bool,
    show_vol: bool,
    show_sys: bool,
    show_tray: bool,
    // Tab 3: Dynamic Island & Popups (lizard-notify, lizard-menu, lizard-cc, foot)
    mako_pos: u32, // Dynamic Island position: 0=Top-Center, 1=Top-Right, 2=Bottom-Right, 3=Bottom-Center
    cc_side: u32,
    dot_pos: u32,
    menu_pos: u32,  // Control Center side: 0=Right, 1=Left
    mako_timeout: i32,
    pop_r: i32,
    pop_bw: i32,
    term_pad: i32,
    // Tab 4: GTK & Qt Apps
    app_win_r: i32,
    app_card_r: i32,
    app_btn_r: i32,
    app_bw: i32,
    app_pad: i32,
    app_sb: i32,
    app_sb_r: i32,
    // Tab 5: Typography, Icons & Per-Module Sizes
    bar_font_pt: i32,
    clock_pt: i32,
    tray_icon_sz: i32,
    task_icon_sz: i32,
    sys_icon_sz: i32,
    viz_w: i32,
    app_font_pt: i32,
    font_weight: i32,
    cursor_sz: i32,
    font_idx: u32,
    icon_idx: u32,
}

impl Default for LayoutCfg {
    fn default() -> Self {
        Self {
            win_r: 10,
            win_bw: 2,
            win_gaps: 5,
            win_struts: 0,
            anim_on: true,
            anim_slowdown: 100,
            titlebars: true,
            hot_corners: false,
            focus_follows_mouse: false,
            always_center: false,
            bar_pos: 0,
            bar_h: 41,
            bar_r: 24,
            bar_r_tl: 24,
            bar_r_tr: 24,
            bar_r_br: 24,
            bar_r_bl: 24,
            bar_pill_r: 16,
            bar_bw: 2,
            bar_bw_t: 2,
            bar_bw_r: 2,
            bar_bw_b: 2,
            bar_bw_l: 2,
            bar_pad: 6,
            bar_margin_v: 5,
            bar_margin_h: 30,
            show_center_app: true,
            show_visualizer: true,
            show_net: true,
            show_vol: true,
            show_sys: true,
            show_tray: true,
            mako_pos: 0,
            cc_side: 7,
            dot_pos: 0,
            menu_pos: 8,
            mako_timeout: 3200,
            pop_r: 14,
            pop_bw: 2,
            term_pad: 14,
            app_win_r: 10,
            app_card_r: 10,
            app_btn_r: 8,
            app_bw: 1,
            app_pad: 8,
            app_sb: 6,
            app_sb_r: 3,
            bar_font_pt: 9,
            clock_pt: 9,
            tray_icon_sz: 16,
            task_icon_sz: 16,
            sys_icon_sz: 15,
            viz_w: 46,
            app_font_pt: 9,
            font_weight: 600,
            cursor_sz: 24,
            font_idx: 0,
            icon_idx: 0,
        }
    }
}

fn detect_system_env() -> String {
    let os_rel = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let distro = os_rel.lines()
        .find(|l| l.starts_with("PRETTY_NAME="))
        .map(|l| l.trim_start_matches("PRETTY_NAME=").trim_matches('"').to_string())
        .unwrap_or_else(|| "Arch Linux".to_string());
    let init = if std::path::Path::new("/run/systemd/system").exists() { "systemd" }
        else if std::path::Path::new("/sbin/openrc").exists() || std::path::Path::new("/run/openrc").exists() { "OpenRC" }
        else if std::path::Path::new("/run/runit").exists() { "runit" }
        else if std::path::Path::new("/run/s6").exists() { "s6" }
        else { "Init" };
    format!("{} · {}", distro, init)
}

fn scan_system_fonts() -> Vec<String> {
    static CACHE: OnceLock<Vec<String>> = OnceLock::new();
    CACHE.get_or_init(scan_system_fonts_uncached).clone()
}

fn scan_system_fonts_uncached() -> Vec<String> {
    let mut out = vec!["JetBrains Mono".to_string()];
    if let Ok(res) = Command::new("fc-list").args([":", "family"]).stderr(Stdio::null()).output() {
        let mut extra: Vec<String> = Vec::new();
        for line in String::from_utf8_lossy(&res.stdout).lines() {
            for part in line.split(',') {
                let f = part.trim().to_string();
                if !f.is_empty() && f != "JetBrains Mono" && !extra.contains(&f) { extra.push(f); }
            }
        }
        extra.sort_by_key(|a| a.to_lowercase());
        for t in extra {
            if t == "Papirus-Dark" {
                out.insert(0, t);
            } else if !out.contains(&t) {
                out.push(t);
            }
        }
    }
    out
}


fn list_cursor_themes() -> Vec<String> {
    static CACHE: OnceLock<Vec<String>> = OnceLock::new();
    let v = CACHE.get_or_init(|| {
        let mut out: Vec<String> = Vec::new();
        let home = std::env::var("HOME").unwrap_or_default();
    for dir in ["/usr/share/icons", &format!("{}/.local/share/icons", home), &format!("{}/.icons", home)] {
            if let Ok(rd) = fs::read_dir(dir) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.join("cursors").exists() || p.join("index.theme").exists() {
                        let name = e.file_name().to_string_lossy().to_string();
                        if !matches!(name.as_str(), "default" | "hicolor" | "locolor")
                            && (p.join("cursors").exists() || name.to_lowercase().contains("cursor"))
                            && !out.contains(&name)
                        {
                            out.push(name);
                        }
                    }
                }
            }
        }
        out.sort_by_key(|a| a.to_lowercase());
        if let Some(pos) = out.iter().position(|x| x == "Vimix-cursors") {
            let item = out.remove(pos);
            out.insert(0, item);
        } else if let Some(pos) = out.iter().position(|x| x.to_lowercase().contains("vimix")) {
            let item = out.remove(pos);
            out.insert(0, item);
        }
        if !out.iter().any(|x| x == "Vimix-cursors") {
            out.insert(0, "Vimix-cursors".to_string());
        }
        out
    }).clone();
    v
}

fn list_icon_themes() -> Vec<String> {
    static CACHE: OnceLock<Vec<String>> = OnceLock::new();
    let mut v = CACHE.get_or_init(list_icon_themes_uncached).clone();
    if let Some(pos) = v.iter().position(|x| x == "Papirus-Dark") {
        let item = v.remove(pos);
        v.insert(0, item);
    }
    v
}

fn list_icon_themes_uncached() -> Vec<String> {
    let mut out = vec!["Papirus-Dark".to_string()];
    let home = std::env::var("HOME").unwrap_or_default();
    for dir in ["/usr/share/icons", &format!("{}/.local/share/icons", home), &format!("{}/.icons", home)] {
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.join("index.theme").exists() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if !matches!(name.as_str(), "default" | "hicolor" | "locolor") && !name.to_lowercase().contains("cursor") && !out.contains(&name) {
                        out.push(name);
                    }
                }
            }
        }
    }
    out.sort();
    out
}

fn spawn_sh(cmd: &str) {
    let _ = Command::new("bash")
        .args(["-c", cmd])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn extract_hex(s: &str) -> Option<String> {
    let idx = s.find('#')?;
    let hex: String = s[idx..].chars().take(7).collect();
    if hex.len() == 7 && hex[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hex)
    } else {
        None
    }
}

fn read_colors() -> (String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let (mut bg, mut fg, mut acc, mut brd) = (
        "#1e1e2e".into(),
        "#cdd6f4".into(),
        "#cba6f7".into(),
        "#45475a".into(),
    );
    if let Ok(txt) = fs::read_to_string(format!("{}/.config/lizard-shell/colors.css", home)) {
        for line in txt.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                if let Some(hex) = extract_hex(line) {
                    match p[1] {
                        "base" | "bg" => bg = hex,
                        "text" => fg = hex,
                        "blue" | "mauve" => acc = hex,
                        "border" => brd = hex,
                        _ => {}
                    }
                }
            }
        }
    }
    (bg, fg, acc, brd)
}

fn load_saved_cfg() -> LayoutCfg {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut c = LayoutCfg::default();
    if let Ok(txt) = fs::read_to_string(format!("{}/.cache/layout-tuner.conf", home)) {
        for line in txt.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let val = v.trim();
                if let Ok(b) = val.parse::<bool>() {
                    match k.trim() {
                        "anim_on" => c.anim_on = b,
                        "titlebars" => c.titlebars = b,
                        "hot_corners" => c.hot_corners = b,
                        "focus_follows_mouse" => c.focus_follows_mouse = b,
                        "always_center" => c.always_center = b,
                        "show_center_app" => c.show_center_app = b,
                        "show_visualizer" => c.show_visualizer = b,
                        "show_net" => c.show_net = b,
                        "show_vol" => c.show_vol = b,
                        "show_sys" => c.show_sys = b,
                        "show_tray" => c.show_tray = b,
                        _ => {}
                    }
                } else if let Ok(n) = val.parse::<i32>() {
                    match k.trim() {
                        "win_r" => c.win_r = n,
                        "win_bw" => c.win_bw = n,
                        "win_gaps" => c.win_gaps = n,
                        "win_struts" => c.win_struts = n,
                        "anim_slowdown" => c.anim_slowdown = n,
                        "bar_pos" => c.bar_pos = n as u32,
                        "bar_h" => c.bar_h = n,
                        "bar_r" => { c.bar_r = n; c.bar_r_tl = n; c.bar_r_tr = n; c.bar_r_br = n; c.bar_r_bl = n; }
                        "bar_r_tl" => c.bar_r_tl = n,
                        "bar_r_tr" => c.bar_r_tr = n,
                        "bar_r_br" => c.bar_r_br = n,
                        "bar_r_bl" => c.bar_r_bl = n,
                        "bar_pill_r" => c.bar_pill_r = n,
                        "bar_bw" => { c.bar_bw = n; c.bar_bw_t = n; c.bar_bw_r = n; c.bar_bw_b = n; c.bar_bw_l = n; }
                        "bar_bw_t" => c.bar_bw_t = n,
                        "bar_bw_r" => c.bar_bw_r = n,
                        "bar_bw_b" => c.bar_bw_b = n,
                        "bar_bw_l" => c.bar_bw_l = n,
                        "bar_pad" => c.bar_pad = n,
                        "bar_margin_v" => c.bar_margin_v = n,
                        "bar_margin_h" => c.bar_margin_h = n,
                        "mako_pos" => c.mako_pos = n as u32,
                        "cc_side" => c.cc_side = n as u32,
                        "dot_pos" => c.dot_pos = n as u32,
                        "menu_pos" => c.menu_pos = n as u32,
                        "mako_timeout" => c.mako_timeout = n,
                        "pop_r" => c.pop_r = n,
                        "pop_bw" => c.pop_bw = n,
                        "term_pad" => c.term_pad = n,
                        "app_win_r" => c.app_win_r = n,
                        "app_card_r" => c.app_card_r = n,
                        "app_btn_r" => c.app_btn_r = n,
                        "app_bw" => c.app_bw = n,
                        "app_pad" => c.app_pad = n,
                        "app_sb" => c.app_sb = n,
                        "app_sb_r" => c.app_sb_r = n,
                        "bar_font_pt" => c.bar_font_pt = n,
                        "clock_pt" => c.clock_pt = n,
                        "tray_icon_sz" => c.tray_icon_sz = n,
                        "task_icon_sz" => c.task_icon_sz = n,
                        "sys_icon_sz" => c.sys_icon_sz = n,
                        "viz_w" => c.viz_w = n,
                        "app_font_pt" => c.app_font_pt = n,
                        "font_weight" => c.font_weight = n,
                        "cursor_sz" => c.cursor_sz = n,
                        "font_idx" => c.font_idx = n as u32,
                        "icon_idx" => c.icon_idx = n as u32,
                        _ => {}
                    }
                }
            }
        }
    }
    c
}

fn write_if_changed(path: impl AsRef<std::path::Path>, contents: &str) {
    let path = path.as_ref();

    if let Ok(existing) = fs::read_to_string(path) {
        if existing == contents {
            return;
        }
    }

    let _ = fs::write(path, contents);
}

fn apply_all_geometry(c: LayoutCfg) {
    let home = std::env::var("HOME").unwrap_or_default();
    write_if_changed(
        format!("{}/.cache/layout-tuner.conf", home),
        &format!(
            "win_r={}\nwin_bw={}\nwin_gaps={}\nwin_struts={}\nanim_on={}\nanim_slowdown={}\ntitlebars={}\nhot_corners={}\nfocus_follows_mouse={}\nalways_center={}\nbar_pos={}\nbar_h={}\nbar_r={}\nbar_r_tl={}\nbar_r_tr={}\nbar_r_br={}\nbar_r_bl={}\nbar_pill_r={}\nbar_bw={}\nbar_bw_t={}\nbar_bw_r={}\nbar_bw_b={}\nbar_bw_l={}\nbar_pad={}\nbar_margin_v={}\nbar_margin_h={}\nshow_center_app={}\nshow_visualizer={}\nshow_net={}\nshow_vol={}\nshow_sys={}\nshow_tray={}\nmako_pos={}\ncc_side={}\ndot_pos={}\nmenu_pos={}\nmako_timeout={}\npop_r={}\npop_bw={}\nterm_pad={}\napp_win_r={}\napp_card_r={}\napp_btn_r={}\napp_bw={}\napp_pad={}\napp_sb={}\napp_sb_r={}\nbar_font_pt={}\nclock_pt={}\ntray_icon_sz={}\ntask_icon_sz={}\nsys_icon_sz={}\nviz_w={}\napp_font_pt={}\nfont_weight={}\ncursor_sz={}\nfont_idx={}\nicon_idx={}\nfont_family={}\nicon_theme={}\n",
            c.win_r, c.win_bw, c.win_gaps, c.win_struts, c.anim_on, c.anim_slowdown, c.titlebars, c.hot_corners, c.focus_follows_mouse, c.always_center,
            c.bar_pos, c.bar_h, c.bar_r_tl, c.bar_r_tl, c.bar_r_tr, c.bar_r_br, c.bar_r_bl, c.bar_pill_r, c.bar_bw_t, c.bar_bw_t, c.bar_bw_r, c.bar_bw_b, c.bar_bw_l, c.bar_pad, c.bar_margin_v, c.bar_margin_h,
            c.show_center_app, c.show_visualizer, c.show_net, c.show_vol, c.show_sys, c.show_tray,
            c.mako_pos, c.cc_side, c.dot_pos, c.menu_pos, c.mako_timeout, c.pop_r, c.pop_bw, c.term_pad,
            c.app_win_r, c.app_card_r, c.app_btn_r, c.app_bw, c.app_pad, c.app_sb, c.app_sb_r,
            c.bar_font_pt, c.clock_pt, c.tray_icon_sz, c.task_icon_sz, c.sys_icon_sz, c.viz_w, c.app_font_pt, c.font_weight, c.cursor_sz, c.font_idx, c.icon_idx,
            scan_system_fonts().get(c.font_idx as usize).cloned().unwrap_or_else(|| "JetBrains Mono".into()),
            list_icon_themes().get(c.icon_idx as usize).cloned().unwrap_or_else(|| "Papirus-Dark".into())
        ),
    );

    // 1. Niri (Windows, Animations, Hot Corners, Focus, Struts)
    let niri_p = format!("{}/.config/niri/config.kdl", home);
    if let Ok(txt) = fs::read_to_string(&niri_p) {
        let has_gestures = txt.lines().any(|l| l.trim() == "gestures {");
        let mut out = Vec::new();
        out.push("prefer-no-csd".into());
        let (mut in_border, mut saw_width, mut in_struts, mut skip_hc, mut in_anim, mut in_cursor) =
            (false, false, false, false, false, false);
        for line in txt.lines() {
            let t = line.trim();
            if t == "prefer-no-csd" {
                continue;
            }
            if in_cursor {
                if t == "}" { in_cursor = false; }
                continue;
            }
            if t == "cursor {" {
                in_cursor = true;
                continue;
            }
            if skip_hc {
                if t == "}" {
                    skip_hc = false;
                }
                continue;
            }
            if t == "hot-corners {" {
                skip_hc = true;
                continue;
            }
if t.starts_with("focus-follows-mouse") || t.starts_with("always-center-single-column") {
continue;
}
if t == "gestures {" {
out.push(line.to_string());
out.push(if c.hot_corners {
"    hot-corners {\n        top-left\n    }".into()
} else {
"    hot-corners {\n        off\n    }".into()
});
} else if t == "input {" {
out.push(line.to_string());
if c.focus_follows_mouse {
out.push("    focus-follows-mouse max-scroll-amount=\"10%\"".into());
}
} else if t == "layout {" {
out.push(line.to_string());
out.push(format!(
"    struts {{\n        left {}\n        right {}\n        top {}\n        bottom {}\n    }}",
c.win_struts,
c.win_struts,
if c.win_gaps == 0 && c.bar_margin_v == 0 && c.bar_pos == 1 && c.bar_bw_b > 0 { -c.win_bw.min(c.bar_bw_b) } else { c.win_struts },
if c.win_gaps == 0 && c.bar_margin_v == 0 && c.bar_pos == 0 && c.bar_bw_t > 0 { -c.win_bw.min(c.bar_bw_t) } else { c.win_struts }
));
if c.always_center {
out.push("    always-center-single-column".into());
}
} else if t == "animations {" {
in_anim = true;
out.push(line.to_string());
if !c.anim_on {
out.push("    off".into());
}
out.push(format!("    slowdown {:.2}", c.anim_slowdown as f64 / 100.0));
} else if in_anim && (t == "off" || t.starts_with("slowdown ")) {
continue;
} else if in_anim && t == "}" {
in_anim = false;
out.push(line.to_string());
} else if t.starts_with("gaps ") {
out.push(format!("    gaps {}", c.win_gaps));
} else if t.starts_with("geometry-corner-radius ") {
out.push(format!("    geometry-corner-radius {}", c.win_r));
} else if t == "border {" {
in_border = true;
saw_width = false;
out.push(line.to_string());
} else if in_border && t.starts_with("width ") {
saw_width = true;
out.push(format!("        width {}", c.win_bw));
} else if in_border && t == "}" {
if !saw_width {
out.push(format!("        width {}", c.win_bw));
}
in_border = false;
out.push(line.to_string());
} else if t == "struts {" {
in_struts = true;
} else if in_struts && t == "}" {
in_struts = false;
} else if !in_struts {
out.push(line.to_string());
}
}
if !has_gestures {
out.push(if c.hot_corners {
"gestures {\n    hot-corners {\n        top-left\n    }\n}".into()
} else {
"gestures {\n    hot-corners {\n        off\n    }\n}".into()
});
}
out.push(format!("cursor {{\n    xcursor-theme \"Vimix-cursors\"\n    xcursor-size {}\n}}", c.cursor_sz));
        let niri_contents = out.join("\n").trim_end().to_string() + "\n";
        let niri_changed = fs::read_to_string(&niri_p)
            .map(|old| old != niri_contents)
            .unwrap_or(true);
        if niri_changed {
            write_if_changed(&niri_p, &niri_contents);
            spawn_sh("niri msg action load-config-file >/dev/null 2>&1");
        }
}
// 2. Control Center Side & Foot Terminal Padding
write_if_changed(
format!("{}/.cache/cc.side", home),
&c.cc_side.to_string(),
);
for fp in [
format!("{}/.config/foot/foot.ini", home),
format!("{}/.config/matugen/templates/foot.ini", home),
] {
if let Ok(txt) = fs::read_to_string(&fp) {
let new_txt: Vec<String> = txt
.lines()
.map(|l| {
if l.trim().starts_with("pad=") {
format!("pad={}x{}", c.term_pad, c.term_pad)
} else {
l.to_string()
}
})
.collect();
write_if_changed(&fp, &(new_txt.join("\n") + "\n"));
}
}
// 3. GTK3, GTK4 & Qt App Geometry
let pad_v = (c.app_pad / 2).max(2);
let font_name_tmp = scan_system_fonts().get(c.font_idx as usize).cloned().unwrap_or_else(|| "JetBrains Mono".into());
let gtk_geo = format!(
"/* LAYOUT_TUNER_OVERRIDE */
decoration, window.csd, window.background:not(.nb-win), headerbar, popover > contents, .sm-card, .ts-win, .lt-win {{ border-radius: {}px; border-width: {}px; }}
window.popup decoration, popover.background > contents, menu, .menu, .context-menu {{ border-radius: {}px; border-width: {}px; margin: 2px; }}
frame > border, .card, .ts-card, .lt-card {{ border-radius: {}px; padding: {}px; border-width: {}px; }}
button, entry, combobox, spinbutton, row, .ts-btn, .lt-btn {{ border-radius: {}px; padding: {}px {}px; }}
scrollbar slider {{ min-width: {}px; min-height: {}px; border-radius: {}px; }}
* {{ font-family: '{}', sans-serif; font-weight: {}; }}
",c.app_win_r, c.app_bw, c.pop_r, c.pop_bw, c.app_card_r, c.app_pad + 4, c.app_bw,c.app_btn_r, pad_v, c.app_pad + 2, c.app_sb, c.app_sb, c.app_sb_r, font_name_tmp, c.font_weight
);
for gp in [
format!("{}/.config/gtk-3.0/gtk.css", home),
format!("{}/.config/gtk-4.0/gtk.css", home),
] {
let mut base = fs::read_to_string(&gp).unwrap_or_default();
if let Some(idx) = base.find("/* LAYOUT_TUNER_OVERRIDE /").or_else(|| base.find("/* LAYOUT_TUNER_OVERRIDE */")) {
base.truncate(idx);
}
write_if_changed(&gp, &format!("{}\n{}", base.trim_end(), gtk_geo));
}
let qt_qss = format!(
"/* LAYOUT_TUNER_QT */
QMainWindow, QDialog, QMenu {{ border-radius: {}px; border-width: {}px; }}
QFrame, QGroupBox {{ border-radius: {}px; border-width: {}px; padding: {}px; }}
QPushButton, QLineEdit, QComboBox, QSpinBox, QTabBar::tab {{ border-radius: {}px; padding: {}px {}px; border-width: {}px; }}
QScrollBar:vertical {{ width: {}px; }} QScrollBar:horizontal {{ height: {}px; }}
QScrollBar::handle {{ border-radius: {}px; min-height: 20px; }}
",c.app_win_r, c.app_bw, c.app_card_r, c.app_bw, c.app_pad + 4,c.app_btn_r, pad_v, c.app_pad + 2, c.app_bw, c.app_sb, c.app_sb, c.app_sb_r
);
for qp in [
format!("{}/.config/qt5ct/qss/graphite-dynamic.qss", home),
format!("{}/.config/qt6ct/qss/graphite-dynamic.qss", home),
] {
if let Ok(mut base) = fs::read_to_string(&qp) {
if let Some(idx) = base.find("/* LAYOUT_TUNER_QT /").or_else(|| base.find("/* LAYOUT_TUNER_QT */")) {
base.truncate(idx);
}
write_if_changed(&qp, &format!("{}\n{}", base.trim_end(), qt_qss));
}
}
let fname = scan_system_fonts().get(c.font_idx as usize).cloned().unwrap_or_else(|| "JetBrains Mono".into());
    let iname = list_icon_themes().get(c.icon_idx as usize).cloned().unwrap_or_else(|| "Papirus-Dark".into());
    for sp in [format!("{}/.config/gtk-3.0/settings.ini", home), format!("{}/.config/gtk-4.0/settings.ini", home)] {
        if let Ok(stxt) = fs::read_to_string(&sp) {
            let mut lines: Vec<String> = stxt.lines().map(|l| {
                if l.starts_with("gtk-font-name=") { format!("gtk-font-name={} {}", fname, c.app_font_pt) }
                else if l.starts_with("gtk-icon-theme-name=") { format!("gtk-icon-theme-name={}", iname) }
                else { l.to_string() }
            }).collect();
            if !lines.iter().any(|l| l.starts_with("gtk-font-name=")) { lines.push(format!("gtk-font-name={} {}", fname, c.app_font_pt)); }
            if !lines.iter().any(|l| l.starts_with("gtk-icon-theme-name=")) { lines.push(format!("gtk-icon-theme-name={}", iname)); }
            write_if_changed(&sp, &(lines.join("\n") + "\n"));
        }
    }
    spawn_sh("[ -x ~/.cache/matugen/gtk-lizardwaita ] && bash ~/.cache/matugen/gtk-lizardwaita >/dev/null 2>&1");
    static LAST_DESKTOP_SETTINGS: std::sync::OnceLock<
        std::sync::Mutex<Option<(String, i32, String, i32)>>
    > = std::sync::OnceLock::new();

    let desktop_settings = (fname.clone(), c.app_font_pt, iname.clone(), c.cursor_sz);
    let settings_cache = LAST_DESKTOP_SETTINGS.get_or_init(|| std::sync::Mutex::new(None));

    if let Ok(mut last) = settings_cache.lock() {
        if last.as_ref() != Some(&desktop_settings) {
            *last = Some(desktop_settings);
            spawn_sh(&format!(
                r#"gsettings set org.gnome.desktop.interface font-name '{} {}' >/dev/null 2>&1
gsettings set org.gnome.desktop.interface icon-theme '{}' >/dev/null 2>&1
gsettings set org.gnome.desktop.interface cursor-size {} >/dev/null 2>&1
if [ -d /usr/share/icons/Vimix-cursors ] || [ -d "$HOME/.local/share/icons/Vimix-cursors" ] || [ -d "$HOME/.icons/Vimix-cursors" ]; then
    cur_theme="Vimix-cursors"
else
    cur_theme="$(ls -1d /usr/share/icons/* ~/.local/share/icons/* ~/.icons/* 2>/dev/null | xargs -r -n1 basename | grep -iE 'cursor|mocha' | head -n1)"
fi
if [ -n "$cur_theme" ]; then
    gsettings set org.gnome.desktop.interface cursor-theme "$cur_theme" >/dev/null 2>&1
    mkdir -p ~/.icons/default
    printf "[Icon Theme]\nInherits=%s\n" "$cur_theme" > ~/.icons/default/index.theme
fi
if pgrep -x lizard-bar >/dev/null 2>&1; then
    pkill -x lizard-bar || true
    sleep 0.25
    nohup "$HOME/.local/bin/lizard-bar" >/dev/null 2>&1 &
fi
if [ -f ~/.config/xsettingsd/xsettingsd.conf ]; then
    sed -i 's|^Net/IconThemeName .*|Net/IconThemeName "{}"|' ~/.config/xsettingsd/xsettingsd.conf
    sed -i 's|^Gtk/FontName .*|Gtk/FontName "{} {}"|' ~/.config/xsettingsd/xsettingsd.conf
    pkill -HUP xsettingsd 2>/dev/null || true
fi"#,
                fname, c.app_font_pt, iname, c.cursor_sz, iname, fname, c.app_font_pt
            ));
        }
    }
}
fn main() {
    let app = Application::builder()
        .application_id("local.niri.settings")
        .flags(ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(|app| {
        let _home = std::env::var("HOME").unwrap_or_default();
        let display = Display::default().unwrap();
        let p_st = CssProvider::new(); p_st.load_from_data(STATIC_CSS);
        gtk4::style_context_add_provider_for_display(&display, &p_st, gtk4::STYLE_PROVIDER_PRIORITY_USER);

        let (bg, fg, acc, brd) = read_colors();
        let dyn_css = format!(
            "window.lt-backdrop, window.lt-backdrop.background, window.lt-backdrop.csd {{ background: transparent; background-image: none; border: none; box-shadow: none; }}
             .lt-win {{ background-color: {bg}; color: {fg}; border: none; border-radius: 0px; }}
             tooltip, tooltip.background, tooltip.csd {{ background: transparent; border: none; box-shadow: none; padding: 0; }}
             tooltip > box {{ background-color: {bg}; background-clip: padding-box; color: {fg}; border: 1px solid {brd}; border-radius: 999px; padding: 3px 10px; box-shadow: none; }}
             tooltip label {{ color: {fg}; font-size: 7.8pt; font-weight: 500; padding: 0; }}
             .lt-btn {{ color: {fg}; }}
             switch:checked {{ background-color: {acc}; border-color: {acc}; }}
             switch:checked slider {{ background-color: {bg}; }}
             list.ms-nav row:selected {{ background-color: alpha({acc}, 0.18); color: {acc}; }}
             list.ms-nav row:selected label, list.ms-nav row:selected image {{ color: {acc}; font-weight: 600; }}
             .ms-ico-badge {{ background-color: alpha({acc}, 0.15); color: {acc}; border-radius: 8px; min-width: 34px; max-width: 34px; min-height: 34px; max-height: 34px; }}
             .ms-hero-card {{ background-color: rgba(255, 255, 255, 0.035); border: 1px solid rgba(255, 255, 255, 0.09); border-radius: 10px; padding: 11px 16px; }}
             .ms-hero-pill {{ background-color: alpha({acc}, 0.20); color: {acc}; border-radius: 999px; padding: 4px 12px; font-size: 8.5pt; font-weight: 600; }}
             progressbar progress {{ background-color: {acc}; }}
             scale {{ min-height: 24px; padding: 2px 0; }}
             scale trough {{ min-height: 6px; border-radius: 99px; background-image: none; background-color: alpha({fg}, 0.22); border: none; }}
             scale highlight {{ min-height: 6px; border-radius: 99px; background-image: none; background-color: {acc}; border: none; }}
             scale slider {{ opacity: 1; min-width: 14px; min-height: 14px; margin: -4px 0; padding: 0; background-image: none; background-color: {fg}; border: 2px solid {acc}; border-radius: 99px; box-shadow: 0 1px 4px rgba(0, 0, 0, 0.55); }}
             scale value {{ color: {fg}; font-size: 8.5pt; padding-right: 6px; }}
             popover.background {{ background: transparent; border: none; box-shadow: none; }}
             popover.background > contents {{ background-color: {bg}; color: {fg}; border: 1.5px solid {brd}; border-radius: 10px; }}
             .ts-btn.accent, .ms-btn.ms-accent {{ background-color: {acc}; color: {bg}; }}
             .ms-btn.ms-danger:hover {{ background-color: rgba(243, 139, 168, 0.22); }}
             .ts-input {{ background-color: rgba(128,128,128,0.14); color: {fg}; }}
             .ts-wall-item.selected {{ border-color: {acc}; }}",
            bg = bg, fg = fg, acc = acc, brd = brd,
        );
        let p_dy = CssProvider::new(); p_dy.load_from_data(&dyn_css);
        gtk4::style_context_add_provider_for_display(&display, &p_dy, gtk4::STYLE_PROVIDER_PRIORITY_USER + 2);

        let win = Window::builder().application(app).title("Settings").default_width(1140).default_height(740).decorated(false).build();
        win.add_css_class("lt-backdrop");

        let drawer = GtkBox::new(Orientation::Vertical, 8);
        drawer.add_css_class("lt-win");
        drawer.set_hexpand(true);
        drawer.set_vexpand(true);

        let header = GtkBox::new(Orientation::Horizontal, 8);
        let title_col = GtkBox::new(Orientation::Vertical, 2); title_col.set_hexpand(true);
        let title = Label::new(Some("Settings")); title.add_css_class("lt-title"); title.set_xalign(0.0);
        let sub = Label::new(Some(&detect_system_env())); sub.add_css_class("lt-sub"); sub.set_xalign(0.0);
        title_col.append(&title); title_col.append(&sub);
        let close_btn = Button::new();
close_btn.add_css_class("lt-btn"); close_btn.add_css_class("lt-close-btn");
close_btn.set_size_request(28, 28);
close_btn.set_valign(Align::Center);
close_btn.set_halign(Align::Center);
let c_ico = GtkImage::from_icon_name("window-close-symbolic");
c_ico.set_pixel_size(14);
c_ico.set_halign(Align::Center);
c_ico.set_valign(Align::Center);
close_btn.set_child(Some(&c_ico));
        header.append(&title_col);

        let preset_card = GtkBox::new(Orientation::Vertical, 6); preset_card.add_css_class("lt-card");
        let preset_lbl = Label::new(Some("Quick Layout Presets")); preset_lbl.add_css_class("lt-sec"); preset_lbl.set_xalign(0.0);
        let preset_row = GtkBox::new(Orientation::Vertical, 5);
        let btn_p_def = Button::with_label("Cozy Pill (Default)"); btn_p_def.add_css_class("lt-btn");
        let btn_p_usr = Button::with_label("Load My Preset"); btn_p_usr.add_css_class("lt-btn");
        let btn_p_sav = Button::with_label("Save Current Preset"); btn_p_sav.add_css_class("lt-btn");
        for b in [&btn_p_def, &btn_p_usr, &btn_p_sav] { preset_row.append(b); }
        preset_card.append(&preset_lbl); preset_card.append(&preset_row);

        let stack = Stack::builder()
            .transition_type(StackTransitionType::SlideLeftRight)
            .transition_duration(180)
            .vexpand(true)
            .build();
        

        let state = Rc::new(RefCell::new(load_saved_cfg()));
        let dirty = Rc::new(Cell::new(false));
        let suppress = Rc::new(Cell::new(false));
        let (st_tick, dr_tick) = (state.clone(), dirty.clone());
        glib::timeout_add_local(Duration::from_millis(120), move || {
            if dr_tick.replace(false) { apply_all_geometry(*st_tick.borrow()); }
            glib::ControlFlow::Continue
        });

        let make_row = |label_txt: &str, min: f64, max: f64, step: f64, unit: &str, init: i32| -> (GtkBox, Scale, Label) {
            let row = GtkBox::new(Orientation::Horizontal, 14);
            row.add_css_class("ms-slider-row");
            row.set_hexpand(true);
            let lbl = Label::new(Some(label_txt)); lbl.add_css_class("lt-lbl");
            lbl.set_xalign(0.0); lbl.set_valign(Align::Center); lbl.set_size_request(185, -1);
            let sc = Scale::with_range(Orientation::Horizontal, min, max, step);
            sc.set_hexpand(true); sc.set_valign(Align::Center); sc.set_value(init as f64);
            let val = Label::new(Some(&format!("{}{}", init, unit)));
            val.add_css_class("lt-val"); val.set_xalign(1.0); val.set_valign(Align::Center); val.set_size_request(48, -1);
            row.append(&lbl); row.append(&sc); row.append(&val);
            (row, sc, val)
        };
        let make_chip = |label_txt: &str| -> (GtkBox, Switch) {
            let row = GtkBox::new(Orientation::Horizontal, 8);
            row.add_css_class("lt-toggle-row");
            row.add_css_class("ms-slider-row");
            let lbl = Label::new(Some(label_txt));
            lbl.add_css_class("lt-lbl");
            lbl.set_xalign(0.0);
            lbl.set_hexpand(true);
            let sw = Switch::new();
            sw.set_valign(Align::Center);
            row.append(&lbl);
            row.append(&sw);
            (row, sw)
        };
        macro_rules! bind_slider {
            ($sc:expr, $val:expr, $unit:expr, $field:ident) => {{
                let (st, dr, sp, vl) = (state.clone(), dirty.clone(), suppress.clone(), $val.clone());
                let u = $unit;
                $sc.connect_value_changed(move |s| {
                    let n = s.value().round() as i32;
                    vl.set_text(&format!("{}{}", n, u));
                    if !sp.get() { st.borrow_mut().$field = n; dr.set(true); }
                });
            }};
        }
        macro_rules! bind_chk {
            ($chk:expr, $field:ident) => {{
                let (st, dr, sp) = (state.clone(), dirty.clone(), suppress.clone());
                $chk.connect_active_notify(move |b| {
                    if !sp.get() { st.borrow_mut().$field = b.is_active(); dr.set(true); }
                });
            }};
        }
        macro_rules! bind_dd {
            ($dd:expr, $field:ident) => {{
                let (st, dr, sp) = (state.clone(), dirty.clone(), suppress.clone());
                $dd.connect_selected_notify(move |d| {
                    if !sp.get() { st.borrow_mut().$field = d.selected(); dr.set(true); }
                });
            }};
        }
let init = *state.borrow();
// ================= TAB 1: WINDOWS & MOTION (NIRI) =================
let t_win = GtkBox::new(Orientation::Vertical, 10);
        t_win.set_margin_top(2); t_win.set_margin_bottom(4); t_win.set_margin_start(2); t_win.set_margin_end(2);
t_win.add_css_class("lt-card");
let (r_wr, s_wr, v_wr) = make_row("Window Corner Radius", 0.0, 24.0, 1.0, "px", init.win_r);
let (r_wb, s_wb, v_wb) = make_row("Window Border Width", 0.0, 6.0, 1.0, "px", init.win_bw);
let (r_wg, s_wg, v_wg) = make_row("Window Gaps", 0.0, 24.0, 1.0, "px", init.win_gaps);
let (r_ws, s_ws, v_ws) = make_row("Screen Outer Struts", 0.0, 24.0, 1.0, "px", init.win_struts);
let (r_as, s_as, v_as) = make_row("Animation Speed", 25.0, 200.0, 5.0, "%", init.anim_slowdown);
for r in [&r_wr, &r_wb, &r_wg, &r_ws, &r_as] {
t_win.append(r);
}
let (r_anim, c_anim) = make_chip("Enable Niri Animations"); c_anim.set_active(init.anim_on);
let (r_tb, c_tb) = make_chip("Top Window Island"); c_tb.set_active(init.titlebars);
let (r_hc, c_hc) = make_chip("Top-Left Hot Corner"); c_hc.set_active(init.hot_corners);
let (r_ffm, c_ffm) = make_chip("Focus Follows Mouse"); c_ffm.set_active(init.focus_follows_mouse);
let (r_ac, c_ac) = make_chip("Center Single Column"); c_ac.set_active(init.always_center);
let w_toggles = GtkBox::new(Orientation::Vertical, 4);
w_toggles.set_margin_top(6);
for r in [&r_anim, &r_tb, &r_hc, &r_ffm, &r_ac] { w_toggles.append(r); }
t_win.append(&w_toggles);
bind_slider!(s_wr, v_wr, "px", win_r);
bind_slider!(s_wb, v_wb, "px", win_bw);
bind_slider!(s_wg, v_wg, "px", win_gaps);
bind_slider!(s_ws, v_ws, "px", win_struts);
bind_slider!(s_as, v_as, "%", anim_slowdown);
bind_chk!(c_anim, anim_on);
bind_chk!(c_tb, titlebars);
bind_chk!(c_hc, hot_corners);
bind_chk!(c_ffm, focus_follows_mouse);
bind_chk!(c_ac, always_center);
let sc_win = ScrolledWindow::builder().vexpand(true).hexpand(false).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::Automatic).build();
        sc_win.set_child(Some(&t_win));
        stack.add_titled(&sc_win, Some("win"), "Windows");
// ================= TAB 2: BAR & DOCK (NIRI-BAR) =================
let t_bar = GtkBox::new(Orientation::Vertical, 9);
t_bar.add_css_class("lt-card");
let b_pos_row = GtkBox::new(Orientation::Horizontal, 10);
let b_pos_lbl = Label::new(Some("Shell Bar Mode")); b_pos_lbl.add_css_class("lt-lbl");
b_pos_lbl.set_xalign(0.0);
b_pos_lbl.set_size_request(134, -1);
let dd_bpos = DropDown::from_strings(&["Bottom Bar", "Top Bar", "Pure Icon Dock (Auto-Hide)"]);
dd_bpos.set_selected(init.bar_pos);
dd_bpos.set_hexpand(true);
b_pos_row.append(&b_pos_lbl);
b_pos_row.append(&dd_bpos);
t_bar.append(&b_pos_row);
let (r_bh, s_bh, v_bh) = make_row("Bar Height", 32.0, 56.0, 1.0, "px", init.bar_h);
let (r_br_link, c_br_link) = make_chip("Link All Bar Corners");
c_br_link.set_active(init.bar_r_tl == init.bar_r_tr && init.bar_r_tl == init.bar_r_bl && init.bar_r_tl == init.bar_r_br);
let (r_br_tl, s_br_tl, v_br_tl) = make_row("Radius: Top-Left", 0.0, 24.0, 1.0, "px", init.bar_r_tl);
let (r_br_tr, s_br_tr, v_br_tr) = make_row("Radius: Top-Right", 0.0, 24.0, 1.0, "px", init.bar_r_tr);
let (r_br_br, s_br_br, v_br_br) = make_row("Radius: Bottom-Right", 0.0, 24.0, 1.0, "px", init.bar_r_br);
let (r_br_bl, s_br_bl, v_br_bl) = make_row("Radius: Bottom-Left", 0.0, 24.0, 1.0, "px", init.bar_r_bl);
let (r_bpr, s_bpr, v_bpr) = make_row("Inner Pill Radius", 0.0, 24.0, 1.0, "px", init.bar_pill_r);
let (r_bb_link, c_bb_link) = make_chip("Link All Bar Borders");
c_bb_link.set_active(init.bar_bw_t == init.bar_bw_r && init.bar_bw_t == init.bar_bw_b && init.bar_bw_t == init.bar_bw_l);
let (r_bb_t, s_bb_t, v_bb_t) = make_row("Border: Top", 0.0, 6.0, 1.0, "px", init.bar_bw_t);
let (r_bb_r, s_bb_r, v_bb_r) = make_row("Border: Right", 0.0, 6.0, 1.0, "px", init.bar_bw_r);
let (r_bb_b, s_bb_b, v_bb_b) = make_row("Border: Bottom", 0.0, 6.0, 1.0, "px", init.bar_bw_b);
let (r_bb_l, s_bb_l, v_bb_l) = make_row("Border: Left", 0.0, 6.0, 1.0, "px", init.bar_bw_l);
let (r_bp, s_bp, v_bp) = make_row("Bar Inner Padding", 2.0, 20.0, 1.0, "px", init.bar_pad);
let (r_bm_link, c_bm_link) = make_chip("Link Bar Edge Gaps");
c_bm_link.set_active(init.bar_margin_v == init.bar_margin_h);
let (r_bmv, s_bmv, v_bmv) = make_row("Vertical Edge Gap", 0.0, 24.0, 1.0, "px", init.bar_margin_v);
let (r_bmh, s_bmh, v_bmh) = make_row("Horizontal Edge Gap (Width)", 0.0, 160.0, 2.0, "px", init.bar_margin_h);
for r in [&r_bh, &r_br_link, &r_br_tl, &r_br_tr, &r_br_br, &r_br_bl, &r_bpr, &r_bb_link, &r_bb_t, &r_bb_r, &r_bb_b, &r_bb_l, &r_bp, &r_bm_link, &r_bmv, &r_bmh] {
t_bar.append(r);
}
let mods_sec = system_mod::build_modules_section();
t_bar.append(&mods_sec);
bind_dd!(dd_bpos, bar_pos);
bind_slider!(s_bh, v_bh, "px", bar_h);
{
    let syncing = std::rc::Rc::new(std::cell::Cell::new(false));
    let all_s = [s_br_tl.clone(), s_br_tr.clone(), s_br_br.clone(), s_br_bl.clone()];
    let all_v = [v_br_tl.clone(), v_br_tr.clone(), v_br_br.clone(), v_br_bl.clone()];
    {
        let st = state.clone(); let dr = dirty.clone(); let sp = suppress.clone(); let syncing = syncing.clone();
        let peers_s = all_s.clone(); let peers_v = all_v.clone();
        c_br_link.connect_state_set(move |_, active| {
            if active && !sp.get() {
                let v = peers_s[0].value().round() as i32;
                {
                    let mut c = st.borrow_mut();
                    c.bar_r_tl = v; c.bar_r_tr = v; c.bar_r_br = v; c.bar_r_bl = v;
                }
                syncing.set(true);
                for pi in 1..4 {
                    peers_s[pi].set_value(v as f64);
                    peers_v[pi].set_text(&format!("{}px", v));
                }
                syncing.set(false);
                dr.set(true);
            }
            glib::Propagation::Proceed
        });
    }
    for idx in 0..4 {
        let st = state.clone(); let dr = dirty.clone(); let sp = suppress.clone(); let chk = c_br_link.clone();
        let syncing = syncing.clone(); let peers_s = all_s.clone(); let peers_v = all_v.clone();
        all_s[idx].connect_value_changed(move |s| {
            let v = s.value().round() as i32;
            peers_v[idx].set_text(&format!("{}px", v));
            if sp.get() { return; }
            {
                let mut c = st.borrow_mut();
                match idx { 0 => c.bar_r_tl = v, 1 => c.bar_r_tr = v, 2 => c.bar_r_br = v, _ => c.bar_r_bl = v };
                if chk.is_active() {
                    c.bar_r_tl = v; c.bar_r_tr = v; c.bar_r_br = v; c.bar_r_bl = v;
                }
            }
            if chk.is_active() && !syncing.get() {
                syncing.set(true);
                for pi in 0..4 {
                    if pi != idx {
                        peers_s[pi].set_value(v as f64);
                        peers_v[pi].set_text(&format!("{}px", v));
                    }
                }
                syncing.set(false);
            }
            dr.set(true);
        });
    }
}
bind_slider!(s_bpr, v_bpr, "px", bar_pill_r);
{
    let syncing = std::rc::Rc::new(std::cell::Cell::new(false));
    let all_s = [s_bb_t.clone(), s_bb_r.clone(), s_bb_b.clone(), s_bb_l.clone()];
    let all_v = [v_bb_t.clone(), v_bb_r.clone(), v_bb_b.clone(), v_bb_l.clone()];
    {
        let st = state.clone(); let dr = dirty.clone(); let sp = suppress.clone(); let syncing = syncing.clone();
        let ps = all_s.clone(); let pv = all_v.clone();
        c_bb_link.connect_state_set(move |_, active| {
            if active && !sp.get() {
                let v = ps[0].value().round() as i32;
                { let mut c = st.borrow_mut(); c.bar_bw_t = v; c.bar_bw_r = v; c.bar_bw_b = v; c.bar_bw_l = v; }
                syncing.set(true);
                for pi in 1..4 { ps[pi].set_value(v as f64); pv[pi].set_text(&format!("{}px", v)); }
                syncing.set(false); dr.set(true);
            }
            glib::Propagation::Proceed
        });
    }
    for idx in 0..4 {
        let st = state.clone(); let dr = dirty.clone(); let sp = suppress.clone(); let chk = c_bb_link.clone();
        let syncing = syncing.clone(); let ps = all_s.clone(); let pv = all_v.clone();
        all_s[idx].connect_value_changed(move |s| {
            let v = s.value().round() as i32;
            pv[idx].set_text(&format!("{}px", v));
            if sp.get() { return; }
            {
                let mut c = st.borrow_mut();
                match idx { 0 => c.bar_bw_t = v, 1 => c.bar_bw_r = v, 2 => c.bar_bw_b = v, _ => c.bar_bw_l = v };
                if chk.is_active() { c.bar_bw_t = v; c.bar_bw_r = v; c.bar_bw_b = v; c.bar_bw_l = v; }
            }
            if chk.is_active() && !syncing.get() {
                syncing.set(true);
                for pi in 0..4 { if pi != idx { ps[pi].set_value(v as f64); pv[pi].set_text(&format!("{}px", v)); } }
                syncing.set(false);
            }
            dr.set(true);
        });
    }
}
bind_slider!(s_bp, v_bp, "px", bar_pad);
{
    let syncing = std::rc::Rc::new(std::cell::Cell::new(false));
    let all_s = [s_bmv.clone(), s_bmh.clone()];
    let all_v = [v_bmv.clone(), v_bmh.clone()];
    {
        let st = state.clone(); let dr = dirty.clone(); let sp = suppress.clone(); let syncing = syncing.clone();
        let ps = all_s.clone(); let pv = all_v.clone();
        c_bm_link.connect_state_set(move |_, active| {
            if active && !sp.get() {
                let v = ps[0].value().round() as i32;
                { let mut c = st.borrow_mut(); c.bar_margin_v = v; c.bar_margin_h = v; }
                syncing.set(true);
                ps[1].set_value(v as f64); pv[1].set_text(&format!("{}px", v));
                syncing.set(false); dr.set(true);
            }
            glib::Propagation::Proceed
        });
    }
    for idx in 0..2 {
        let st = state.clone(); let dr = dirty.clone(); let sp = suppress.clone(); let chk = c_bm_link.clone();
        let syncing = syncing.clone(); let ps = all_s.clone(); let pv = all_v.clone();
        all_s[idx].connect_value_changed(move |s| {
            let v = s.value().round() as i32;
            pv[idx].set_text(&format!("{}px", v));
            if sp.get() { return; }
            {
                let mut c = st.borrow_mut();
                if idx == 0 { c.bar_margin_v = v; } else { c.bar_margin_h = v; }
                if chk.is_active() { c.bar_margin_v = v; c.bar_margin_h = v; }
            }
            if chk.is_active() && !syncing.get() {
                syncing.set(true);
                let pi = 1 - idx;
                ps[pi].set_value(v as f64); pv[pi].set_text(&format!("{}px", v));
                syncing.set(false);
            }
            dr.set(true);
        });
    }
}

let sc_bar = ScrolledWindow::builder().vexpand(true).hexpand(false).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::Automatic).build();
        sc_bar.set_child(Some(&t_bar));
        stack.add_titled(&sc_bar, Some("bar"), "Bar");
// ================= TAB 3: DYNAMIC ISLAND & POPUPS =================
let t_pop = GtkBox::new(Orientation::Vertical, 10);
        t_pop.set_margin_top(2); t_pop.set_margin_bottom(4); t_pop.set_margin_start(2); t_pop.set_margin_end(2);

let pop_c1 = GtkBox::new(Orientation::Vertical, 8);
pop_c1.add_css_class("lt-card");
let pop_h1 = Label::new(Some("Placement & Behavior"));
pop_h1.add_css_class("lt-sec"); pop_h1.set_xalign(0.0);
pop_c1.append(&pop_h1);

let pos_row1 = GtkBox::new(Orientation::Horizontal, 8);
let lbl_di = Label::new(Some("Island Position"));
lbl_di.add_css_class("lt-lbl"); lbl_di.set_xalign(0.0); lbl_di.set_size_request(126, -1);
let dd_mako = DropDown::from_strings(&["Top-Center (Island)", "Top-Right", "Bottom-Right", "Bottom-Center", "Top-Left", "Bottom-Left"]);
dd_mako.set_selected(init.mako_pos); dd_mako.set_hexpand(true);
pos_row1.append(&lbl_di); pos_row1.append(&dd_mako);
pop_c1.append(&pos_row1);

let pos_row2 = GtkBox::new(Orientation::Horizontal, 8);
let lbl_cc = Label::new(Some("Control Center"));
lbl_cc.add_css_class("lt-lbl"); lbl_cc.set_xalign(0.0); lbl_cc.set_size_request(126, -1);
let dd_cc = DropDown::from_strings(&["Center", "Top-Center", "Bottom-Center", "Right-Center", "Left-Center", "Top-Right", "Top-Left", "Bottom-Right", "Bottom-Left"]);
dd_cc.set_selected(init.cc_side); dd_cc.set_hexpand(true);
pos_row2.append(&lbl_cc); pos_row2.append(&dd_cc);
pop_c1.append(&pos_row2);

let pos_row3 = GtkBox::new(Orientation::Horizontal, 8);
let lbl_dot = Label::new(Some("Window Dot"));
lbl_dot.add_css_class("lt-lbl"); lbl_dot.set_xalign(0.0); lbl_dot.set_size_request(126, -1);
let dd_dot = DropDown::from_strings(&["Top-Right", "Top-Left", "Bottom-Right", "Bottom-Left"]);
dd_dot.set_selected(init.dot_pos); dd_dot.set_hexpand(true);
pos_row3.append(&lbl_dot); pos_row3.append(&dd_dot);
pop_c1.append(&pos_row3);

let pos_row4 = GtkBox::new(Orientation::Horizontal, 8);
let lbl_menu = Label::new(Some("App Menu"));
lbl_menu.add_css_class("lt-lbl"); lbl_menu.set_xalign(0.0); lbl_menu.set_size_request(126, -1);
let dd_menu = DropDown::from_strings(&["Center", "Top-Center", "Bottom-Center", "Right-Center", "Left-Center", "Top-Right", "Top-Left", "Bottom-Right", "Bottom-Left"]);
dd_menu.set_selected(init.menu_pos); dd_menu.set_hexpand(true);
pos_row4.append(&lbl_menu); pos_row4.append(&dd_menu);
pop_c1.append(&pos_row4);

let (r_nt, s_nt, v_nt) = make_row("Island Timeout", 1200.0, 8000.0, 200.0, "ms", init.mako_timeout);
pop_c1.append(&r_nt);
t_pop.append(&pop_c1);

let pop_c2 = GtkBox::new(Orientation::Vertical, 8);
pop_c2.add_css_class("lt-card");
let pop_h2 = Label::new(Some("Popup & Terminal Geometry"));
pop_h2.add_css_class("lt-sec"); pop_h2.set_xalign(0.0);
pop_c2.append(&pop_h2);

let (r_pr, s_pr, v_pr) = make_row("Popup Radius", 0.0, 24.0, 1.0, "px", init.pop_r);
let (r_pb, s_pb, v_pb) = make_row("Popup Border", 0.0, 6.0, 1.0, "px", init.pop_bw);
let (r_tp, s_tp, v_tp) = make_row("Terminal Padding", 4.0, 32.0, 2.0, "px", init.term_pad);
for r in [&r_pr, &r_pb, &r_tp] { pop_c2.append(r); }
t_pop.append(&pop_c2);

let pop_c3 = GtkBox::new(Orientation::Vertical, 8);
pop_c3.add_css_class("lt-card");
let pop_h3 = Label::new(Some("Live Preview & Test"));
pop_h3.add_css_class("lt-sec"); pop_h3.set_xalign(0.0);
pop_c3.append(&pop_h3);

let test_row = GtkBox::new(Orientation::Horizontal, 6);
test_row.set_homogeneous(true);
let btn_test_notify = Button::with_label("Test Island");
btn_test_notify.add_css_class("lt-btn");
btn_test_notify.connect_clicked(|_| {
    spawn_sh(r#"notify-send -a "Layout Studio" -i preferences-desktop-theme "Dynamic Island Preview" "Live notification geometry, radius & timeout check.""#);
});
let btn_test_urg = Button::with_label("Test Urgent");
btn_test_urg.add_css_class("lt-btn");
btn_test_urg.connect_clicked(|_| {
    spawn_sh(r#"notify-send -u critical -a "System Alert" -i dialog-warning "Urgent Banner Test" "Accent border & priority alert styling.""#);
});
let btn_test_cc = Button::with_label("Toggle CC");
btn_test_cc.add_css_class("lt-btn");
btn_test_cc.connect_clicked(|_| spawn_sh("lizard-cc"));
for b in [&btn_test_notify, &btn_test_urg, &btn_test_cc] { test_row.append(b); }
pop_c3.append(&test_row);
t_pop.append(&pop_c3);

bind_dd!(dd_mako, mako_pos);
bind_dd!(dd_cc, cc_side);
bind_dd!(dd_dot, dot_pos);
bind_dd!(dd_menu, menu_pos);
bind_slider!(s_nt, v_nt, "ms", mako_timeout);
bind_slider!(s_pr, v_pr, "px", pop_r);
bind_slider!(s_pb, v_pb, "px", pop_bw);
bind_slider!(s_tp, v_tp, "px", term_pad);

let sc_pop = ScrolledWindow::builder().vexpand(true).hexpand(false).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::Automatic).build();
sc_pop.set_child(Some(&t_pop));
stack.add_titled(&sc_pop, Some("pop"), "Popups");
// ================= TAB 4: GTK & QT APPS =================
let t_app = GtkBox::new(Orientation::Vertical, 10);
        t_app.set_margin_top(2); t_app.set_margin_bottom(4); t_app.set_margin_start(2); t_app.set_margin_end(2);
t_app.add_css_class("lt-card");
let (r_ar_link, c_ar_link) = make_chip("Link All App Radii");
c_ar_link.set_active(init.app_win_r == init.app_card_r && init.app_win_r == init.app_btn_r);
let (r_awr, s_awr, v_awr) = make_row("App Window Radius", 0.0, 20.0, 1.0, "px", init.app_win_r);
let (r_acr, s_acr, v_acr) = make_row("Card / Frame Radius", 0.0, 20.0, 1.0, "px", init.app_card_r);
let (r_abr, s_abr, v_abr) = make_row("Button & Entry Radius", 0.0, 20.0, 1.0, "px", init.app_btn_r);
let (r_abw, s_abw, v_abw) = make_row("App Border Width", 0.0, 4.0, 1.0, "px", init.app_bw);
let (r_apd, s_apd, v_apd) = make_row("Control Inner Padding", 4.0, 16.0, 1.0, "px", init.app_pad);
let (r_asb, s_asb, v_asb) = make_row("Scrollbar Width", 4.0, 14.0, 1.0, "px", init.app_sb);
let (r_asbr, s_asbr, v_asbr) = make_row("Scrollbar Radius", 0.0, 14.0, 1.0, "px", init.app_sb_r);
for r in [&r_ar_link, &r_awr, &r_acr, &r_abr, &r_abw, &r_apd, &r_asb, &r_asbr] {
t_app.append(r);
}
{
    let syncing = std::rc::Rc::new(std::cell::Cell::new(false));
    let all_s = [s_awr.clone(), s_acr.clone(), s_abr.clone()];
    let all_v = [v_awr.clone(), v_acr.clone(), v_abr.clone()];
    {
        let st = state.clone(); let dr = dirty.clone(); let sp = suppress.clone(); let syncing = syncing.clone();
        let ps = all_s.clone(); let pv = all_v.clone();
        c_ar_link.connect_state_set(move |_, active| {
            if active && !sp.get() {
                let v = ps[0].value().round() as i32;
                { let mut c = st.borrow_mut(); c.app_win_r = v; c.app_card_r = v; c.app_btn_r = v; }
                syncing.set(true);
                for pi in 1..3 { ps[pi].set_value(v as f64); pv[pi].set_text(&format!("{}px", v)); }
                syncing.set(false); dr.set(true);
            }
            glib::Propagation::Proceed
        });
    }
    for idx in 0..3 {
        let st = state.clone(); let dr = dirty.clone(); let sp = suppress.clone(); let chk = c_ar_link.clone();
        let syncing = syncing.clone(); let ps = all_s.clone(); let pv = all_v.clone();
        all_s[idx].connect_value_changed(move |s| {
            let v = s.value().round() as i32;
            pv[idx].set_text(&format!("{}px", v));
            if sp.get() { return; }
            {
                let mut c = st.borrow_mut();
                match idx { 0 => c.app_win_r = v, 1 => c.app_card_r = v, _ => c.app_btn_r = v };
                if chk.is_active() { c.app_win_r = v; c.app_card_r = v; c.app_btn_r = v; }
            }
            if chk.is_active() && !syncing.get() {
                syncing.set(true);
                for pi in 0..3 { if pi != idx { ps[pi].set_value(v as f64); pv[pi].set_text(&format!("{}px", v)); } }
                syncing.set(false);
            }
            dr.set(true);
        });
    }
}
bind_slider!(s_abw, v_abw, "px", app_bw);
bind_slider!(s_apd, v_apd, "px", app_pad);
bind_slider!(s_asb, v_asb, "px", app_sb);
bind_slider!(s_asbr, v_asbr, "px", app_sb_r);
let sc_app = ScrolledWindow::builder().vexpand(true).hexpand(false).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::Automatic).build();
        sc_app.set_child(Some(&t_app));
        stack.add_titled(&sc_app, Some("app"), "Apps");

        // ================= TAB 5: STYLE, FONTS & PER-MODULE SIZES =================
        let t_sty = GtkBox::new(Orientation::Vertical, 9);
        t_sty.add_css_class("lt-card");

        let f_row = GtkBox::new(Orientation::Horizontal, 8);
        let f_lbl = Label::new(Some("Font Family")); f_lbl.add_css_class("lt-lbl"); f_lbl.set_xalign(0.0); f_lbl.set_size_request(118, -1);
        let dd_font = DropDown::from_strings(&["JetBrains Mono"]);
        dd_font.set_selected(0); dd_font.set_hexpand(true);
        f_row.append(&f_lbl); f_row.append(&dd_font);
        t_sty.append(&f_row);

        let i_row = GtkBox::new(Orientation::Horizontal, 8);
        let i_lbl = Label::new(Some("Icon Theme")); i_lbl.add_css_class("lt-lbl"); i_lbl.set_xalign(0.0); i_lbl.set_size_request(118, -1);
        let dd_icon = DropDown::from_strings(&["Papirus-Dark"]);
        dd_icon.set_selected(0); dd_icon.set_hexpand(true);
        i_row.append(&i_lbl); i_row.append(&dd_icon);
        t_sty.append(&i_row);
        let c_row = GtkBox::new(Orientation::Horizontal, 8);
        let c_lbl = Label::new(Some("Cursor Theme")); c_lbl.add_css_class("lt-lbl"); c_lbl.set_xalign(0.0); c_lbl.set_size_request(118, -1);
        let cur_list = list_cursor_themes();
        let cur_refs: Vec<&str> = cur_list.iter().map(|s| s.as_str()).collect();
        let dd_cur = DropDown::from_strings(&cur_refs);
        dd_cur.set_selected(0); dd_cur.set_hexpand(true);
        let sup_cur = suppress.clone();
        dd_cur.connect_selected_notify(move |dd| {
            if sup_cur.get() { return; }
            if let Some(item) = dd.selected_item() {
                if let Some(so) = item.downcast_ref::<gtk4::StringObject>() {
                    let chosen = so.string().to_string();
                    spawn_sh(&format!(
                        r#"gsettings set org.gnome.desktop.interface cursor-theme '{t}' >/dev/null 2>&1
mkdir -p ~/.icons/default
printf '[Icon Theme]\nInherits={t}\n' > ~/.icons/default/index.theme
if [ -f ~/.config/niri/config.kdl ]; then
    sed -i 's/XCURSOR_THEME "[^"]*"/XCURSOR_THEME "{t}"/' ~/.config/niri/config.kdl
fi"#,
                        t = chosen
                    ));
                }
            }
        });
        c_row.append(&c_lbl); c_row.append(&dd_cur);
        t_sty.append(&c_row);

        {
            let (ddf, ddi, sp_a) = (dd_font.clone(), dd_icon.clone(), suppress.clone());
            let (fi, ii) = (init.font_idx, init.icon_idx);
            let (tx, rx) = mpsc::channel::<(Vec<String>, Vec<String>)>();
            thread::spawn(move || { let _ = tx.send((scan_system_fonts(), list_icon_themes())); });
            glib::timeout_add_local(Duration::from_millis(30), move || {
                if let Ok((fl, il)) = rx.try_recv() {
                    sp_a.set(true);
                    let fr: Vec<&str> = fl.iter().map(|x| x.as_str()).collect();
                    let ir: Vec<&str> = il.iter().map(|x| x.as_str()).collect();
                    ddf.set_model(Some(&gtk4::StringList::new(&fr)));
                    ddf.set_selected(fi.min(fr.len().saturating_sub(1) as u32));
                    ddi.set_model(Some(&gtk4::StringList::new(&ir)));
                    ddi.set_selected(ii.min(ir.len().saturating_sub(1) as u32));
                    sp_a.set(false);
                    glib::ControlFlow::Break
                } else { glib::ControlFlow::Continue }
            });
        }

        let sz_lbl = Label::new(Some("Independent Element Sizes"));
        sz_lbl.add_css_class("lt-sec"); sz_lbl.set_xalign(0.0);
        t_sty.append(&sz_lbl);

        let (r_bfp, s_bfp, v_bfp) = make_row("Bar Text Size", 7.0, 13.0, 1.0, "px", init.bar_font_pt);
        let (r_clk, s_clk, v_clk) = make_row("Clock Text Size", 7.0, 14.0, 1.0, "px", init.clock_pt);
        let (r_tis, s_tis, v_tis) = make_row("Tray Icon Size", 12.0, 26.0, 1.0, "px", init.tray_icon_sz);
        let (r_tks, s_tks, v_tks) = make_row("App & Task Icons", 12.0, 26.0, 1.0, "px", init.task_icon_sz);
        let (r_sys, s_sys, v_sys) = make_row("Status Icons", 11.0, 24.0, 1.0, "px", init.sys_icon_sz);
        let (r_viz, s_viz, v_viz) = make_row("Visualizer Width", 28.0, 84.0, 2.0, "px", init.viz_w);
        let (r_afp, s_afp, v_afp) = make_row("App Font Size", 8.0, 14.0, 1.0, "px", init.app_font_pt);
        let (r_fw, s_fw, v_fw) = make_row("Font Weight", 300.0, 800.0, 100.0, "", init.font_weight);
        let (r_csz, s_csz, v_csz) = make_row("Cursor Size", 16.0, 48.0, 4.0, "px", init.cursor_sz);
        for r in [&r_bfp, &r_clk, &r_tis, &r_tks, &r_sys, &r_viz, &r_afp, &r_fw, &r_csz] { t_sty.append(r); }

        let root_btn = Button::with_label("Sync Theme, Fonts & Icons to Root");
        root_btn.add_css_class("lt-btn");
        root_btn.set_margin_top(6);
        let rb_c = root_btn.clone();
        root_btn.connect_clicked(move |_| {
            let home = std::env::var("HOME").unwrap_or_default();
            let cmd = format!(
                "pkexec bash -c 'mkdir -p /root/.config && ln -sfn {h}/.config/gtk-3.0 /root/.config/gtk-3.0 && ln -sfn {h}/.config/gtk-4.0 /root/.config/gtk-4.0 && ln -sfn {h}/.config/qt5ct /root/.config/qt5ct && ln -sfn {h}/.config/qt6ct /root/.config/qt6ct && ln -sfn {h}/.themes /root/.themes && ln -sfn {h}/.icons /root/.icons'",
                h = home
            );
            spawn_sh(&cmd);
            rb_c.set_label("Root Synced ✓");
        });
        t_sty.append(&root_btn);

        bind_dd!(dd_font, font_idx);
        bind_dd!(dd_icon, icon_idx);
        bind_slider!(s_bfp, v_bfp, "px", bar_font_pt);
        bind_slider!(s_clk, v_clk, "px", clock_pt);
        bind_slider!(s_tis, v_tis, "px", tray_icon_sz);
        bind_slider!(s_tks, v_tks, "px", task_icon_sz);
        bind_slider!(s_sys, v_sys, "px", sys_icon_sz);
        bind_slider!(s_viz, v_viz, "px", viz_w);
        bind_slider!(s_afp, v_afp, "px", app_font_pt);
        bind_slider!(s_fw, v_fw, "", font_weight);
        bind_slider!(s_fw, v_fw, "", font_weight);
        bind_slider!(s_csz, v_csz, "px", cursor_sz);

        let sc_sty = ScrolledWindow::builder().vexpand(true).hexpand(false).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::Automatic).build();
        sc_sty.set_child(Some(&t_sty));
        // sc_sty moved inside Personalization sub-tabs

        let app_host = GtkBox::new(Orientation::Vertical, 0);
        app_host.set_vexpand(true);
        app_host.set_hexpand(true);
        stack.add_titled(&app_host, Some("appearance"), "Personalization");


        let sys_host = GtkBox::new(Orientation::Vertical, 0);
        sys_host.set_vexpand(true);
        sys_host.set_hexpand(true);
        stack.add_titled(&sys_host, Some("system"), "System & Defaults");

        let ime_host = GtkBox::new(Orientation::Vertical, 0);
        ime_host.set_vexpand(true);
        ime_host.set_hexpand(true);
        stack.add_titled(&ime_host, Some("ime"), "Input & IME");

        let wdg_host = GtkBox::new(Orientation::Vertical, 0);
        wdg_host.set_vexpand(true);
        wdg_host.set_hexpand(true);
        stack.add_titled(&wdg_host, Some("widgets"), "Desktop & Widgets");

        let nav_list = ListBox::new();
        nav_list.add_css_class("ms-nav");
        nav_list.set_selection_mode(gtk4::SelectionMode::Single);
        let nav_sc = ScrolledWindow::builder()
            .vexpand(true)
            .hscrollbar_policy(PolicyType::Never)
            .vscrollbar_policy(PolicyType::Automatic)
            .build();
        nav_sc.set_child(Some(&nav_list));

        let nav_items: [(&str, &str, &str); 6] = [
            ("appearance", "Personalization", "preferences-desktop-theme-symbolic"),
            ("bar", "Bar & Modules", "view-continuous-symbolic"),
            ("win", "Windows & Niri", "preferences-system-windows-symbolic"),
            ("widgets", "Desktop & Widgets", "view-grid-symbolic"),
            ("ime", "Input & IME", "preferences-desktop-locale-symbolic"),
            ("system", "System & Defaults", "preferences-system-symbolic"),
        ];

        let mut page_keys: Vec<String> = Vec::new();
        for (key, label_txt, icon_name) in nav_items {
            let row = ListBoxRow::new();
            let hbox = GtkBox::new(Orientation::Horizontal, 10);
            let ico = GtkImage::from_icon_name(icon_name);
            ico.set_pixel_size(15);
            let lbl = Label::new(Some(label_txt));
            lbl.set_xalign(0.0);
            hbox.append(&ico);
            hbox.append(&lbl);
            row.set_child(Some(&hbox));
            nav_list.append(&row);
            page_keys.push(key.to_string());
        }

        let st_nav = stack.clone();
        let keys_c = page_keys.clone();
        let app_host_c = app_host.clone();
        let sys_host_c = sys_host.clone();
        let ime_host_c = ime_host.clone();
        let wdg_host_c = wdg_host.clone();
        let p_dy_c = p_dy.clone();
        let sc_sty_c = sc_sty.clone();
        let preset_card_c = preset_card.clone();
        nav_list.connect_row_selected(move |_, row_opt| {
            if let Some(r) = row_opt {
                let idx = r.index() as usize;
                if let Some(k) = keys_c.get(idx) {
                    match k.as_str() {
                        "appearance" if app_host_c.first_child().is_none() => {
                            let pers_wrap = GtkBox::new(Orientation::Vertical, 0);
                            pers_wrap.set_vexpand(true);
                            pers_wrap.set_hexpand(true);

                            let sub_stack = gtk4::Stack::new();
                            sub_stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
                            sub_stack.set_transition_duration(120);
                            sub_stack.set_vexpand(true);
                            sub_stack.set_hexpand(true);

                            let seg_bar = GtkBox::new(Orientation::Horizontal, 6);
                            seg_bar.set_margin_start(14);
                            seg_bar.set_margin_end(14);
                            seg_bar.set_margin_top(12);
                            seg_bar.set_margin_bottom(6);

                            let sub_tabs: [(&str, &str); 4] = [
                                ("wc", "Wallpapers & Colors"),
                                ("opacity", "App Opacity (10)"),
                                ("radius", "Radius & Borders"),
                                ("fonts", "Fonts & Icons"),
                            ];
                            let mut first_tb: Option<gtk4::ToggleButton> = None;
                            for (sk, slbl) in sub_tabs {
                                let tb = gtk4::ToggleButton::with_label(slbl);
                                tb.add_css_class("ms-btn");
                                if let Some(ref grp) = first_tb {
                                    tb.set_group(Some(grp));
                                } else {
                                    tb.set_active(true);
                                    first_tb = Some(tb.clone());
                                }
                                let ss_c = sub_stack.clone();
                                let sk_s = sk.to_string();
                                tb.connect_toggled(move |b| {
                                    if b.is_active() {
                                        ss_c.set_visible_child_name(&sk_s);
                                    }
                                });
                                seg_bar.append(&tb);
                            }

                            let pg_wc = theme_mod::build_appearance_page(&p_dy_c);
                            pg_wc.set_vexpand(true);
                            sub_stack.add_named(&pg_wc, Some("wc"));

                            let op_sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
                            let op_box = GtkBox::new(Orientation::Vertical, 10);
                            op_box.set_margin_start(14); op_box.set_margin_end(14); op_box.set_margin_top(6); op_box.set_margin_bottom(14);

                            let op_hdr_card = GtkBox::new(Orientation::Vertical, 8);
                            op_hdr_card.add_css_class("ms-card");
                            let op_t = Label::new(Some("Live Opacity — All 10 Rust Apps"));
                            op_t.add_css_class("ms-row-title"); op_t.set_xalign(0.0);
                            let op_s = Label::new(Some("Controls live surface opacity for both Layer-Shell overlays and Niri windows."));
                            op_s.add_css_class("ms-sub"); op_s.set_xalign(0.0);
                            op_hdr_card.append(&op_t);
                            op_hdr_card.append(&op_s);

                            let apps_meta: [(&str, &str); 10] = [
                                ("lizard-bar", "Lizard Bar (Status Bar & Dock)"),
                                ("lizard-cc", "Control Center"),
                                ("lizard-menu", "App Launcher (Lizard Menu)"),
                                ("lizard-notify", "Notifications & Dynamic Island"),
                                ("lizard-widgets", "Desktop Widgets"),
                                ("lizard-settings", "Settings App"),
                                ("lizard-titlebar", "Window Titlebars"),
                                ("lizard-ime", "Sinhala / IME Overlay"),
                                ("lizard-shot", "Screenshot HUD"),
                                ("lizard-super", "Overview / Super Launcher"),
                            ];

                            let home = std::env::var("HOME").unwrap_or_default();
                            let op_conf_path = format!("{}/.config/lizard-shell/opacity.conf", home);
                            let mut op_map: std::collections::HashMap<String, i32> = std::collections::HashMap::new();
                            if let Ok(raw) = fs::read_to_string(&op_conf_path) {
                                for line in raw.lines() {
                                    if let Some((ak, av)) = line.split_once('=') {
                                        if let Ok(v) = av.trim().parse::<i32>() {
                                            op_map.insert(ak.trim().to_string(), v.clamp(25, 100));
                                        }
                                    }
                                }
                            }
                            let op_state = Rc::new(RefCell::new(op_map));
                            let op_gen = Rc::new(Cell::new(0u64));
                            let apply_opacity_rules = {
                                let st_o = op_state.clone();
                                let gen_c = op_gen.clone();
                                Rc::new(move || {
                                    let next_g = gen_c.get().wrapping_add(1);
                                    gen_c.set(next_g);
                                    let gen_chk = gen_c.clone();
                                    let st_run = st_o.clone();
                                    glib::timeout_add_local_once(Duration::from_millis(120), move || {
                                        if gen_chk.get() != next_g { return; }
                                        let st_o = st_run;
                                    let h = std::env::var("HOME").unwrap_or_default();
                                    let cpath = format!("{}/.config/lizard-shell/opacity.conf", h);
                                    let css_path = format!("{}/.config/lizard-shell/opacity.css", h);
                                    let mut lines = Vec::new();
                                    let mut css_out = String::new();
                                    let mut niri_block = String::from("
// LIZARD-OPACITY-START
");
                                    for (aid, _) in apps_meta {
                                        let pct = *st_o.borrow().get(aid).unwrap_or(&90);
                                        let fval = (pct as f64) / 100.0;
                                        lines.push(format!("{}={}", aid, pct));
                                        css_out.push_str(&format!("window.op-{aid} {{ opacity: {fval:.2}; }}
"));
                                        if aid == "lizard-bar" {
                                            css_out.push_str(&format!("window.nb-win {{ opacity: {fval:.2}; }}
"));
                                        } else if aid == "lizard-cc" {
                                            css_out.push_str(&format!("window.cc-win, .cc-card {{ opacity: {fval:.2}; }}
"));
                                        } else if aid == "lizard-menu" {
                                            css_out.push_str(&format!(".sm-card {{ opacity: {fval:.2}; }}
"));
                                        } else if aid == "lizard-notify" {
                                            css_out.push_str(&format!(".di-island {{ opacity: {fval:.2}; }}
"));
                                        } else if aid == "lizard-widgets" {
                                            css_out.push_str(&format!(".nw-card {{ opacity: {fval:.2}; }}
"));
                                        } else if aid == "lizard-settings" {
                                            css_out.push_str(&format!(".lt-win {{ opacity: {fval:.2}; }}
"));
                                        }
                                        if pct < 100 {
                                            niri_block.push_str(&format!(
                                                "window-rule {{
    match app-id=\"^{}$\"
    opacity {:.2}
}}
",
                                                aid, fval
                                            ));
                                        }
                                    }
                                    niri_block.push_str("// LIZARD-OPACITY-END
");
                                    let _ = fs::create_dir_all(format!("{}/.config/lizard-shell", h));
                                    let _ = fs::write(&cpath, lines.join("
") + "
");
                                    let _ = fs::write(&css_path, &css_out);
                                    let col_p = format!("{}/.config/lizard-shell/colors.css", h);
                                    if let Ok(cc_txt) = fs::read_to_string(&col_p) { let _ = fs::write(&col_p, cc_txt); }

                                    if let Some(disp) = Display::default() {
                                        let self_pct = *st_o.borrow().get("lizard-settings").unwrap_or(&90);
                                        let prov = CssProvider::new();
                                        prov.load_from_data(&format!(".lt-win {{ opacity: {:.2}; }}", (self_pct as f64) / 100.0));
                                        gtk4::style_context_add_provider_for_display(&disp, &prov, gtk4::STYLE_PROVIDER_PRIORITY_USER);
                                    }

                                    for npath in [format!("{}/.config/niri/config.kdl", h), format!("{}/lizard-shell/.config/niri/config.kdl", h)] {
                                        if let Ok(mut kdl) = fs::read_to_string(&npath) {
                                            if let (Some(s_i), Some(e_i)) = (kdl.find("// LIZARD-OPACITY-START"), kdl.find("// LIZARD-OPACITY-END")) {
                                                let end_full = e_i + "// LIZARD-OPACITY-END".len();
                                                kdl.replace_range(s_i..end_full, niri_block.trim());
                                            } else {
                                                kdl.push_str(&niri_block);
                                            }
                                            let _ = fs::write(&npath, kdl);
                                        }
                                    }
                                        spawn_sh("niri msg action load-config-file");
                                    });
                                })
                            };

                            let master_row = GtkBox::new(Orientation::Horizontal, 10);
                            let m_lbl = Label::new(Some("Master Opacity (All 10 Apps)"));
                            m_lbl.set_hexpand(true); m_lbl.set_xalign(0.0);
                            let init_master = *op_state.borrow().get("lizard-bar").unwrap_or(&90);
                            let m_val = Label::new(Some(&format!("{}%", init_master)));
                            m_val.set_width_chars(5);
                            let m_scale = Scale::with_range(Orientation::Horizontal, 30.0, 100.0, 1.0);
                            m_scale.set_value(init_master as f64);
                            m_scale.set_size_request(200, -1);
                            let btn_op_90 = Button::with_label("Default (90%)");
                            btn_op_90.add_css_class("ms-btn");
                            master_row.append(&m_lbl);
                            master_row.append(&m_scale);
                            master_row.append(&m_val);
                            master_row.append(&btn_op_90);
                            op_hdr_card.append(&master_row);
                            op_box.append(&op_hdr_card);

                            let apps_card = GtkBox::new(Orientation::Vertical, 8);
                            apps_card.add_css_class("ms-card");
                            let mut app_sliders: Vec<(String, Scale, Label)> = Vec::new();
                            for (aid, aname) in apps_meta {
                                let row = GtkBox::new(Orientation::Horizontal, 10);
                                let lbl = Label::new(Some(aname));
                                lbl.set_hexpand(true); lbl.set_xalign(0.0);
                                let init_v = *op_state.borrow().get(aid).unwrap_or(&90);
                                let v_lbl = Label::new(Some(&format!("{}%", init_v)));
                                v_lbl.set_width_chars(5);
                                let sc = Scale::with_range(Orientation::Horizontal, 25.0, 100.0, 1.0);
                                sc.set_value(init_v as f64);
                                sc.set_size_request(190, -1);
                                let st_c = op_state.clone();
                                let ap_c = apply_opacity_rules.clone();
                                let vl_c = v_lbl.clone();
                                let aid_s = aid.to_string();
                                sc.connect_value_changed(move |s| {
                                    let v = s.value().round() as i32;
                                    vl_c.set_text(&format!("{}%", v));
                                    st_c.borrow_mut().insert(aid_s.clone(), v);
                                    ap_c();
                                });
                                row.append(&lbl);
                                row.append(&sc);
                                row.append(&v_lbl);
                                apps_card.append(&row);
                                app_sliders.push((aid.to_string(), sc, v_lbl));
                            }
                            op_box.append(&apps_card);

                            let st_m = op_state.clone();
                            let ap_m = apply_opacity_rules.clone();
                            let mv_c = m_val.clone();
                            m_scale.connect_value_changed(move |s| {
                                let v = s.value().round() as i32;
                                mv_c.set_text(&format!("{}%", v));
                                for (aid, sc, vl) in &app_sliders {
                                    st_m.borrow_mut().insert(aid.clone(), v);
                                    sc.set_value(v as f64);
                                    vl.set_text(&format!("{}%", v));
                                }
                                ap_m();
                            });
                            let m_sc_rst = m_scale.clone();
                            btn_op_90.connect_clicked(move |_| {
                                m_sc_rst.set_value(90.0);
                            });

                            op_sc.set_child(Some(&op_box));
                            sub_stack.add_named(&op_sc, Some("opacity"));

                            let rad_sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
                            let rad_box = GtkBox::new(Orientation::Vertical, 10);
                            rad_box.set_margin_start(14); rad_box.set_margin_end(14); rad_box.set_margin_top(6);
                            let rad_card = GtkBox::new(Orientation::Vertical, 10);
                            rad_card.add_css_class("ms-card");
                            let rt = Label::new(Some("Unified Corner Radius & Layout Presets"));
                            rt.add_css_class("ms-row-title"); rt.set_xalign(0.0);
                            let rs = Label::new(Some("Sync outer & inner corner radii across Niri windows, Bar, Control Center, and Menu."));
                            rs.add_css_class("ms-sub"); rs.set_xalign(0.0);
                            rad_card.append(&rt); rad_card.append(&rs);

                            let preset_row = GtkBox::new(Orientation::Horizontal, 8);
                            for (plbl, out_r, in_r) in [("Sharp (6px / 4px)", 6, 4), ("Niri Match (10px / 6px)", 10, 6), ("Rounded (16px / 11px)", 16, 11)] {
                                let pb = Button::with_label(plbl);
                                pb.add_css_class("ms-btn");
pb.connect_clicked(move |_| {
let h = std::env::var("HOME").unwrap_or_default();
let lt = format!("{}/.cache/layout-tuner.conf", h);
let mut lines: Vec<String> = fs::read_to_string(&lt).unwrap_or_default().lines()
.filter(|l| !l.starts_with("win_r=") && !l.starts_with("bar_r=") && !l.starts_with("bar_pill_r="))
.map(|l| l.to_string()).collect();
lines.push(format!("win_r={}", out_r));
lines.push(format!("bar_r={}", out_r));
lines.push(format!("bar_pill_r={}", in_r));
let _ = fs::write(&lt, lines.join("
") + "
");
for np in [format!("{}/.config/niri/config.kdl", h), format!("{}/lizard-shell/.config/niri/config.kdl", h)] {
if let Ok(kdl) = fs::read_to_string(&np) {
let upd: Vec<String> = kdl.lines().map(|l| {
if l.trim_start().starts_with("geometry-corner-radius ") {
format!("    geometry-corner-radius {}", out_r)
} else { l.to_string() }
}).collect();
let _ = fs::write(&np, upd.join("
") + "
");
}
}
spawn_sh("niri msg action load-config-file");
});
preset_row.append(&pb);
}
rad_card.append(&preset_row);
preset_card_c.remove_css_class("lt-card");
preset_card_c.add_css_class("ms-card");
rad_box.append(&rad_card);
rad_box.append(&preset_card_c);
rad_sc.set_child(Some(&rad_box));
sub_stack.add_named(&rad_sc, Some("radius"));
sub_stack.add_named(&sc_sty_c, Some("fonts"));
pers_wrap.append(&seg_bar);
pers_wrap.append(&sub_stack);
app_host_c.append(&pers_wrap);
}
                        "system" if sys_host_c.first_child().is_none() => {
                            let sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
                            let box_s = GtkBox::new(Orientation::Vertical, 12);
                            let pg_disp = system_mod::build_display_power_page();
                            pg_disp.set_vexpand(false);
                            pg_disp.set_policy(PolicyType::Never, PolicyType::Never);
                            let pg_def = system_mod::build_default_apps_page();
                            pg_def.set_vexpand(false);
                            pg_def.set_policy(PolicyType::Never, PolicyType::Never);
                            box_s.append(&pg_disp);
                            box_s.append(&pg_def);
                            sc.set_child(Some(&box_s));
                            sys_host_c.append(&sc);
                        }
                        "ime" if ime_host_c.first_child().is_none() => {
                            let sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
                            let pg = system_mod::build_ime_section();
                            sc.set_child(Some(&pg));
                            ime_host_c.append(&sc);
                        }
                        "widgets" if wdg_host_c.first_child().is_none() => {
                            let sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
                            let pg = system_mod::build_widgets_section();
                            sc.set_child(Some(&pg));
                            wdg_host_c.append(&sc);
                        }
                        _ => {}
                    }
                    st_nav.set_visible_child_name(k);
                }
            }
        });

        let tab_file = format!("{}/.cache/lizard-settings-tab", std::env::var("HOME").unwrap_or_default());
        let saved_tab = std::fs::read_to_string(&tab_file).map(|v| v.trim().to_string()).unwrap_or_default();
        let env_tab = std::env::var("MOCHA_TAB").unwrap_or_default();
        let target_key = if std::env::args().any(|a| a == "--ime") || env_tab == "ime" || saved_tab == "ime" {
            "ime"
        } else if std::env::args().any(|a| a == "--widgets") || env_tab == "widgets" || saved_tab == "widgets" {
            "widgets"
        } else {
            "appearance"
        };
        let _ = std::fs::remove_file(&tab_file);
        if let Some(pos) = page_keys.iter().position(|k| k == target_key) {
            if let Some(row) = nav_list.row_at_index(pos as i32) {
                nav_list.select_row(Some(&row));
            }
        }

        let nav_search = SearchEntry::new();
        nav_search.add_css_class("ms-search");
        nav_search.set_placeholder_text(Some("Find a setting..."));
        let nl_filter = nav_list.clone();
        nav_search.connect_search_changed(move |se| {
            let q = se.text().trim().to_lowercase();
            let mut idx = 0i32;
            while let Some(row) = nl_filter.row_at_index(idx) {
                let title_match = nav_items.get(idx as usize)
                    .map(|(k, lbl, _)| q.is_empty() || lbl.to_lowercase().contains(&q) || k.contains(&q))
                    .unwrap_or(true);
                row.set_visible(title_match);
                idx += 1;
            }
        });

        let left_top_box = GtkBox::new(Orientation::Vertical, 8);
        left_top_box.add_css_class("ms-panel-box");
        left_top_box.append(&header);
        left_top_box.append(&nav_search);

        let left_mid_box = GtkBox::new(Orientation::Vertical, 8);
        left_mid_box.add_css_class("ms-panel-box");
        left_mid_box.set_vexpand(true);
        left_mid_box.append(&nav_sc);

        let b_qa_bar = Button::with_label("Reload Shell");
        b_qa_bar.add_css_class("ms-btn");
        b_qa_bar.connect_clicked(|_| spawn_sh("pkill -x lizard-bar || true; pkill -x lizard-cc || true; sleep 0.15; nohup ~/.local/bin/lizard-bar >/dev/null 2>&1 & nohup ~/.local/bin/lizard-cc >/dev/null 2>&1 & niri msg action load-config-file"));

        let b_qa_sync = Button::with_label("Sync to GitHub");
        b_qa_sync.add_css_class("ms-btn");
        b_qa_sync.add_css_class("ms-accent");

        let sync_button = b_qa_sync.clone();
        b_qa_sync.connect_clicked(move |_| {
            if !sync_button.is_sensitive() { return; }
            sync_button.set_sensitive(false);
            sync_button.set_label("Syncing...");
            let button = sync_button.clone();
            let (tx, rx) = mpsc::channel();
            let script = format!("{}/lizard-shell/sync.sh", std::env::var("HOME").unwrap_or_default());
            thread::spawn(move || {
                let success = Command::new(&script).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
                    .status().map(|status| status.success()).unwrap_or(false);
                let _ = tx.send(success);
            });
            glib::timeout_add_local(Duration::from_millis(150), move || {
                match rx.try_recv() {
                    Ok(success) => {
                        button.set_label(if success { "Synced ✓" } else { "Sync Failed" });
                        button.set_sensitive(true);
                        let b_rst = button.clone();
                        glib::timeout_add_local_once(Duration::from_millis(2500), move || b_rst.set_label("Sync to GitHub"));
                        glib::ControlFlow::Break
                    }
                    Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        button.set_label("Sync Failed");
                        button.set_sensitive(true);
                        glib::ControlFlow::Break
                    }
                }
            });
        });

        left_mid_box.append(&b_qa_bar);
        left_mid_box.append(&b_qa_sync);

        let left_nav = GtkBox::new(Orientation::Vertical, 8);
        left_nav.set_size_request(235, -1);
        left_nav.set_vexpand(true);
        left_nav.set_hexpand(false);
        left_nav.append(&left_top_box);
        left_nav.append(&left_mid_box);

        let main_stack_box = GtkBox::new(Orientation::Vertical, 0);
        main_stack_box.add_css_class("ms-panel-box");
        main_stack_box.set_hexpand(true);
        main_stack_box.set_vexpand(true);
        main_stack_box.append(&stack);

        let body_split = GtkBox::new(Orientation::Horizontal, 8);
        body_split.set_vexpand(true);
        body_split.set_hexpand(true);
        body_split.append(&left_nav);
        body_split.append(&main_stack_box);
        drawer.append(&body_split);


        let apply_preset_fn = {
            let (st_r, dr_r, sp_r) = (state.clone(), dirty.clone(), suppress.clone());
            let (s_wr, s_wb, s_wg, s_ws, s_as) = (s_wr.clone(), s_wb.clone(), s_wg.clone(), s_ws.clone(), s_as.clone());
            let (c_anim, c_tb, c_hc, c_ffm, c_ac) = (c_anim.clone(), c_tb.clone(), c_hc.clone(), c_ffm.clone(), c_ac.clone());
            let (dd_bpos, s_bh, s_br_tl, s_br_tr, s_br_br, s_br_bl, s_bpr, s_bb_t, s_bb_r, s_bb_b, s_bb_l, s_bp, s_bmv, s_bmh) = (dd_bpos.clone(), s_bh.clone(), s_br_tl.clone(), s_br_tr.clone(), s_br_br.clone(), s_br_bl.clone(), s_bpr.clone(), s_bb_t.clone(), s_bb_r.clone(), s_bb_b.clone(), s_bb_l.clone(), s_bp.clone(), s_bmv.clone(), s_bmh.clone());
                        let (dd_mako, dd_cc, dd_dot, dd_menu, s_nt, s_pr, s_pb, s_tp) = (dd_mako.clone(), dd_cc.clone(), dd_dot.clone(), dd_menu.clone(), s_nt.clone(), s_pr.clone(), s_pb.clone(), s_tp.clone());
            let (s_awr, s_acr, s_abr, s_abw, s_apd, s_asb, s_asbr) = (s_awr.clone(), s_acr.clone(), s_abr.clone(), s_abw.clone(), s_apd.clone(), s_asb.clone(), s_asbr.clone());
            let (dd_font, dd_icon, dd_cur, cur_list, s_bfp, s_clk, s_tis, s_tks, s_sys, s_viz, s_afp, s_fw, s_csz) = (dd_font.clone(), dd_icon.clone(), dd_cur.clone(), cur_list.clone(), s_bfp.clone(), s_clk.clone(), s_tis.clone(), s_tks.clone(), s_sys.clone(), s_viz.clone(), s_afp.clone(), s_fw.clone(), s_csz.clone());
            Rc::new(move |cfg: LayoutCfg| {
                sp_r.set(true);
                s_wr.set_value(cfg.win_r as f64); s_wb.set_value(cfg.win_bw as f64);
                s_wg.set_value(cfg.win_gaps as f64); s_ws.set_value(cfg.win_struts as f64);
                s_as.set_value(cfg.anim_slowdown as f64);
                c_anim.set_active(cfg.anim_on); c_tb.set_active(cfg.titlebars);
                c_hc.set_active(cfg.hot_corners); c_ffm.set_active(cfg.focus_follows_mouse);
                c_ac.set_active(cfg.always_center); dd_bpos.set_selected(cfg.bar_pos);
                s_bh.set_value(cfg.bar_h as f64);
                s_br_tl.set_value(cfg.bar_r_tl as f64); s_br_tr.set_value(cfg.bar_r_tr as f64);
                s_br_br.set_value(cfg.bar_r_br as f64); s_br_bl.set_value(cfg.bar_r_bl as f64);
                s_bpr.set_value(cfg.bar_pill_r as f64);
                s_bb_t.set_value(cfg.bar_bw_t as f64); s_bb_r.set_value(cfg.bar_bw_r as f64);
                s_bb_b.set_value(cfg.bar_bw_b as f64); s_bb_l.set_value(cfg.bar_bw_l as f64);
                s_bp.set_value(cfg.bar_pad as f64);
                s_bmv.set_value(cfg.bar_margin_v as f64); s_bmh.set_value(cfg.bar_margin_h as f64);
                dd_mako.set_selected(cfg.mako_pos); dd_cc.set_selected(cfg.cc_side); dd_dot.set_selected(cfg.dot_pos); dd_menu.set_selected(cfg.menu_pos);
                s_nt.set_value(cfg.mako_timeout as f64); s_pr.set_value(cfg.pop_r as f64);
                s_pb.set_value(cfg.pop_bw as f64); s_tp.set_value(cfg.term_pad as f64);
                s_awr.set_value(cfg.app_win_r as f64); s_acr.set_value(cfg.app_card_r as f64);
                s_abr.set_value(cfg.app_btn_r as f64); s_abw.set_value(cfg.app_bw as f64);
                s_apd.set_value(cfg.app_pad as f64); s_asb.set_value(cfg.app_sb as f64); s_asbr.set_value(cfg.app_sb_r as f64); s_asbr.set_value(cfg.app_sb_r as f64);
                dd_font.set_selected(cfg.font_idx); dd_icon.set_selected(cfg.icon_idx);
                s_bfp.set_value(cfg.bar_font_pt as f64); s_clk.set_value(cfg.clock_pt as f64);
                s_tis.set_value(cfg.tray_icon_sz as f64); s_tks.set_value(cfg.task_icon_sz as f64);
                s_sys.set_value(cfg.sys_icon_sz as f64); s_viz.set_value(cfg.viz_w as f64); s_afp.set_value(cfg.app_font_pt as f64); s_fw.set_value(cfg.font_weight as f64); s_csz.set_value(cfg.cursor_sz as f64);
                let v_idx = cur_list.iter().position(|x| x == "Vimix-cursors").unwrap_or(0) as u32;
                dd_cur.set_selected(v_idx);
                sp_r.set(false);
                *st_r.borrow_mut() = cfg;
                dr_r.set(true);
            })
        };

        let p1 = apply_preset_fn.clone(); btn_p_def.connect_clicked(move |_| p1(LayoutCfg::default()));
        let p_usr = apply_preset_fn.clone();
        btn_p_usr.connect_clicked(move |_| {
            let home = std::env::var("HOME").unwrap_or_default();
            let custom_p = format!("{}/.cache/layout-tuner-custom.conf", home);
            let active_p = format!("{}/.cache/layout-tuner.conf", home);
            if let Ok(raw) = fs::read_to_string(&custom_p) {
                let _ = fs::write(&active_p, raw);
                p_usr(load_saved_cfg());
            } else {
                p_usr(LayoutCfg::default());
            }
        });
        let st_sav = state.clone();
        let b_sav_c = btn_p_sav.clone();
        btn_p_sav.connect_clicked(move |_| {
            let cur = st_sav.borrow().clone();
            apply_all_geometry(cur);
            let home = std::env::var("HOME").unwrap_or_default();
            let active_p = format!("{}/.cache/layout-tuner.conf", home);
            let custom_p = format!("{}/.cache/layout-tuner-custom.conf", home);
            if let Ok(raw) = fs::read_to_string(&active_p) {
                let _ = fs::write(&custom_p, raw);
            }
            b_sav_c.set_label("Saved ✓");
            let b_reset = b_sav_c.clone();
            glib::timeout_add_local_once(Duration::from_millis(1200), move || {
                b_reset.set_label("Save Preset");
            });
        });

        let rev = Revealer::builder()
            .transition_type(RevealerTransitionType::Crossfade)
            .transition_duration(150)
            .reveal_child(false)
            .vexpand(true)
            .build();
        rev.set_child(Some(&drawer));

        let close_drawer = {
            let (rv, w, ap) = (rev.clone(), win.clone(), app.clone());
            Rc::new(move || {
                rv.set_reveal_child(false);
                let (w2, a2) = (w.clone(), ap.clone());
                glib::timeout_add_local_once(Duration::from_millis(160), move || {
                    w2.set_visible(false);
                    a2.quit();
                });
            })
        };

        let cl_esc = close_drawer.clone();
        let kc2 = EventControllerKey::new();
        kc2.connect_key_pressed(move |_, k, _, _| {
            if k == gtk4::gdk::Key::Escape { cl_esc(); glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        win.add_controller(kc2);

        let cl_btn = close_drawer.clone();
        close_btn.connect_clicked(move |_| cl_btn());

        win.set_child(Some(&rev));
        win.set_visible(true);
        win.present();
        let rv_open = rev.clone();
        glib::timeout_add_local_once(Duration::from_millis(12), move || rv_open.set_reveal_child(true));
    });
    app.run();
}
