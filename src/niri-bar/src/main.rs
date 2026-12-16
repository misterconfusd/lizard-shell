mod tray;
// mod cc;
mod launcher;
use gtk4::gdk::Display;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CenterBox, CssProvider, EventControllerMotion,
    EventControllerScroll, EventControllerScrollFlags, GestureClick, Image as GtkImage, Label,
    Orientation, Revealer, RevealerTransitionType, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    rc::Rc,
    time::{Duration, Instant},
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

window.nb-win, window.nb-win.background {
    background: transparent;
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
}
.nb-pill {
    min-height: 28px;
    margin: 5px 3px;
    padding: 0 11px;
}
.nb-group-pill {
    min-height: 28px;
    margin: 5px 3px;
    padding: 0 4px;
}
button.nb-icon-btn,
button.nb-icon-btn:focus,
button.nb-icon-btn:focus-visible,
button.nb-icon-btn:active,
button.nb-icon-btn:checked {
    min-width: 22px;
    min-height: 22px;
    padding: 0; margin: 3px 2px;
    border: none; outline: none;
    box-shadow: none; background-image: none;
    background: transparent;
    transition: background-color 150ms ease;
}
button.nb-icon-btn image { -gtk-icon-style: symbolic; }
.nb-ws-box { padding: 0 6px 0 4px; }
button.nb-ws-dot,
button.nb-ws-dot:focus,
button.nb-ws-dot:focus-visible,
button.nb-ws-dot:active {
    min-width: 8px; max-width: 8px;
    min-height: 8px; max-height: 8px;
    border-radius: 999px;
    padding: 0; margin: 10px 3px;
    border: none; outline: none;
    box-shadow: none; background-image: none;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}
button.nb-ws-dot.active { min-width: 20px; max-width: 20px; }
button.nb-task-btn,
button.nb-task-btn:focus,
button.nb-task-btn:focus-visible,
button.nb-task-btn:active {
    min-width: 22px;
    min-height: 20px; max-height: 22px;
    border: 1px solid transparent;
    padding: 0; margin: 0 2px;
    border: none; outline: none;
    box-shadow: none; background-image: none;
    background: transparent;
}
.nb-task-dot {
    min-width: 4px; max-width: 4px;
    min-height: 3px; max-height: 3px;
    border-radius: 999px;
    margin-top: 2px;
    background: transparent;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}
.nb-task-dot.active { min-width: 11px; max-width: 11px; }
.nb-win-title { font-size: 11.5px; font-weight: 600; opacity: 0.9; }
.nb-viz-dots { font-family: monospace; font-size: 11px; letter-spacing: 1px; }
.nb-clock { padding: 0 8px 0 10px; font-weight: bold; font-size: 12px; }
.nb-stat { font-weight: bold; font-size: 11.5px; }

/* Pure Icon Dock Mode (Mode 2) */
.dock-sensor {
    min-width: 440px;
    min-height: 4px;
    background-color: rgba(0, 0, 0, 0.01);
}
.dock-stadium {
    border-radius: 18px;
    padding: 8px 12px;
    margin: 8px 14px 5px 14px;
}
button.dock-circle,
button.dock-circle:focus,
button.dock-circle:focus-visible,
button.dock-circle:active {
    min-width: 42px; max-width: 42px;
    min-height: 42px; max-height: 42px;
    border-radius: 12px;
    padding: 0; margin: 0 3px;
    border: 1px solid transparent; outline: none;
    box-shadow: none; background-image: none;
    transition: all 150ms ease;
}
button.dock-circle image { -gtk-icon-style: symbolic; }
button.dock-app,
button.dock-app:focus,
button.dock-app:focus-visible,
button.dock-app:active {
    min-width: 44px; max-width: 44px;
    min-height: 44px; max-height: 44px;
    border-radius: 12px;
    padding: 0; margin: 0 3px;
    border: 1px solid transparent; outline: none;
    box-shadow: none; background-image: none;
    background: transparent;
    transition: all 150ms ease;
}
";

fn niri_action(args: &[&str]) {
    let _ = Command::new("niri").args(["msg", "action"]).args(args)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn spawn_bg(prog: &str, args: &[&str]) {
    let _ = Command::new(prog).args(args)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

#[derive(Clone, PartialEq)]
struct BarCfg {
    mode: u32,
    dot_pos: u32,
    win_gaps: i32,
    win_struts: i32,
    titlebars: bool,
    show_center_app: bool,
    show_visualizer: bool,
    show_net: bool,
    show_vol: bool,
    show_sys: bool,
    show_tray: bool,
    bar_h: i32,
    bar_r_tl: i32,
    bar_r_tr: i32,
    bar_r_br: i32,
    bar_r_bl: i32,
    bar_bw_t: i32,
    bar_bw_r: i32,
    bar_bw_b: i32,
    bar_bw_l: i32,
    bar_pad: i32,
    pill_r: i32,
    margin_v: i32,
    margin_h: i32,
    font_family: String,
    bar_font_pt: i32,
    clock_pt: i32,
    task_icon_sz: i32,
    sys_icon_sz: i32,
    viz_w: i32,
    base: String,
    surface: String,
    surface_hi: String,
    border: String,
    text: String,
    dim: String,
    blue: String,
    red: String,
}

fn read_bar_cfg() -> BarCfg {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut cfg = BarCfg {
        mode: 0,
        dot_pos: 0,
        win_gaps: 10,
        win_struts: 0,
        titlebars: true,
        show_center_app: true,
        show_visualizer: true,
        show_net: true,
        show_vol: true,
        show_sys: true,
        show_tray: true,
        bar_h: 41,
        bar_r_tl: 20,
        bar_r_tr: 20,
        bar_r_br: 20,
        bar_r_bl: 20,
        bar_bw_t: 2,
        bar_bw_r: 2,
        bar_bw_b: 2,
        bar_bw_l: 2,
        bar_pad: 6,
        pill_r: 14,
        margin_v: 5,
        margin_h: 5,
        font_family: "JetBrains Mono".into(),
        bar_font_pt: 9,
        clock_pt: 9,
        task_icon_sz: 16,
        sys_icon_sz: 15,
        viz_w: 46,
        base: "#1e1e2e".into(),
        surface: "#313244".into(),
        surface_hi: "#45475a".into(),
        border: "#45475a".into(),
        text: "#cdd6f4".into(),
        dim: "#6c7086".into(),
        blue: "#cba6f7".into(),
        red: "#f38ba8".into(),
    };

    if let Ok(txt) = fs::read_to_string(format!("{}/.cache/layout-tuner.conf", home)) {
        for line in txt.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                "titlebars" => cfg.titlebars = v.trim() == "true",
                "show_center_app" => cfg.show_center_app = v.trim() == "true",
                "show_visualizer" => cfg.show_visualizer = v.trim() == "true",
                "show_net" => cfg.show_net = v.trim() == "true",
                "show_vol" => cfg.show_vol = v.trim() == "true",
                "show_sys" => cfg.show_sys = v.trim() == "true",
                "show_tray" => cfg.show_tray = v.trim() == "true",
                "font_family" => if !v.trim().is_empty() { cfg.font_family = v.trim().to_string(); },
                _ => {}
            }
            if let Ok(n) = v.trim().parse::<i32>() {
                    match k.trim() {
                        "bar_pos" => cfg.mode = n as u32,
                        "dot_pos" => cfg.dot_pos = n as u32,
                        "win_gaps" => cfg.win_gaps = n,
                        "win_struts" => cfg.win_struts = n,
                        "bar_h" => cfg.bar_h = n.clamp(32, 56),
                        "bar_r" => { cfg.bar_r_tl = n; cfg.bar_r_tr = n; cfg.bar_r_br = n; cfg.bar_r_bl = n; }
                        "bar_r_tl" => cfg.bar_r_tl = n,
                        "bar_r_tr" => cfg.bar_r_tr = n,
                        "bar_r_br" => cfg.bar_r_br = n,
                        "bar_r_bl" => cfg.bar_r_bl = n,
                        "bar_bw" => { cfg.bar_bw_t = n; cfg.bar_bw_r = n; cfg.bar_bw_b = n; cfg.bar_bw_l = n; }
                        "bar_bw_t" => cfg.bar_bw_t = n,
                        "bar_bw_r" => cfg.bar_bw_r = n,
                        "bar_bw_b" => cfg.bar_bw_b = n,
                        "bar_bw_l" => cfg.bar_bw_l = n,
                        "bar_pad" => cfg.bar_pad = n,
                        "bar_pill_r" => cfg.pill_r = n,
                        "bar_margin_v" => cfg.margin_v = n,
                        "bar_margin_h" => cfg.margin_h = n,
                        "bar_font_pt" => cfg.bar_font_pt = n,
                        "clock_pt" => cfg.clock_pt = n,
                        "task_icon_sz" => cfg.task_icon_sz = n,
                        "sys_icon_sz" => cfg.sys_icon_sz = n,
                        "viz_w" => cfg.viz_w = n,
                        _ => {}
                    }
                }
            }
        }
    }

    if let Ok(txt) = fs::read_to_string(format!("{}/.config/waybar/colors.css", home)) {
        for line in txt.lines() {
            let p: Vec<&str> = line.trim().trim_end_matches(';').split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                let v = p[2].to_string();
                match p[1] {
                    "base" | "bg" => cfg.base = v,
                    "surface" => cfg.surface = v,
                    "surface-hi" => cfg.surface_hi = v,
                    "border" => cfg.border = v,
                    "text" => cfg.text = v,
                    "dim" => cfg.dim = v,
                    "blue" | "mauve" => cfg.blue = v,
                    "red" => cfg.red = v,
                    _ => {}
                }
            }
        }
    }
    cfg
}

fn apply_theme_css(provider: &CssProvider, c: &BarCfg) {
    let css = format!(
        "
        * {{ font-family: 'JetBrainsMono Nerd Font', 'DejaVu Sans Mono'; }}
        .nb-bar {{
            background-color: {base};
            background-clip: padding-box;
            color: {text};
            border: none;
            box-shadow: inset 0 {bar_bw_t}px 0 0 {border},
                        inset -{bar_bw_r}px 0 0 0 {border},
                        inset 0 -{bar_bw_b}px 0 0 {border},
                        inset {bar_bw_l}px 0 0 0 {border};
            border-radius: {bar_r_tl}px {bar_r_tr}px {bar_r_br}px {bar_r_bl}px;
            min-height: {bar_h}px;
            padding: 0 {bar_pad}px;
        }}
        .nb-bar.nb-three-box {{
            background: transparent;
            background-color: transparent;
            box-shadow: none;
            padding: 0;
        }}
        .nb-bar.nb-three-box .nb-island-box {{
            background-color: {base};
            background-clip: padding-box;
            color: {text};
            border: none;
            box-shadow: inset 0 {bar_bw_t}px 0 0 {border},
                        inset -{bar_bw_r}px 0 0 0 {border},
                        inset 0 -{bar_bw_b}px 0 0 {border},
                        inset {bar_bw_l}px 0 0 0 {border};
            border-radius: {bar_r_tl}px {bar_r_tr}px {bar_r_br}px {bar_r_bl}px;
            min-height: {bar_h}px;
            padding: 0 4px;
        }}
        .nb-bar.nb-three-box .nb-island-box .nb-pill,
        .nb-bar.nb-three-box .nb-island-box .nb-group-pill {{
            min-height: 29px;
            max-height: 29px;
            margin: 6px 2px;
        }}
        .nb-bar.nb-three-box box.nb-pill.nb-island-box {{
            min-height: {bar_h}px;
            max-height: {bar_h}px;
            margin: 0;
            padding: 0 14px;
        }}
        .nb-pill, .nb-group-pill, box.nb-pill, box.nb-group-pill {{
            background-color: {surface};
            color: {text};
            border-radius: {pill_r}px;
            min-height: 28px; max-height: 28px;
            padding: 0 8px;
            overflow: hidden;
        }}
        button.nb-task-btn {{ min-width: {btn_box}px; min-height: 20px; max-height: 22px; border-radius: {pill_r}px; }}
        button.nb-icon-btn, button.nb-task-btn {{ border-radius: {pill_r}px; }}
        button.nb-icon-btn, button.nb-task-btn {{ color: {text}; }}
        button.nb-icon-btn:hover, button.nb-task-btn:hover {{ background-color: {surface_hi}; }}
        .nb-task-dot.active, .dock-app-dot.active {{ background-color: {blue}; }}
        .dock-app-dot.open {{ background-color: {text}; }}
        button.nb-ws-dot {{ background-color: {dim}; }}
        button.nb-ws-dot:hover {{ background-color: {text}; }}
        button.nb-ws-dot.active {{ background-color: {blue}; }}
        button.nb-ws-dot.urgent {{ background-color: {red}; }}
        window.nb-window, window.nb-window * {{ font-family: '{font_family}', 'JetBrainsMono Nerd Font', monospace; }}
        .nb-stat, .nb-win-title, label.nb-stat, label.nb-win-title {{ color: {text}; font-size: {bar_font_pt}pt; font-weight: 700; }}
        .nb-clock, label.nb-clock {{ color: {text}; font-size: {clock_pt}pt; font-weight: 800; }}
        button.nb-icon-btn image, button.nb-task-btn image {{ -gtk-icon-size: {task_icon_sz}px; }}
        .nb-viz-dots {{ color: {blue}; }}
        .dock-stadium {{
            background-color: {base};
            color: {text};
            border: 2px solid {blue};
        }}
                button.dock-circle {{
            background-color: {surface};
            color: {text};
        }}
        button.dock-app.open {{
            background-color: {surface};
        }}
        button.dock-app.active {{
            background-color: {surface_hi};
            border: 1px solid {blue};
        }}
        button.dock-circle:hover, button.dock-app:hover {{
            background-color: {surface_hi};
        }}

                popover.tray-pop {{ background: transparent; border: none; box-shadow: none; }}
        popover.tray-pop > contents {{ background-color: {base}; color: {text}; border: 2px solid {blue}; border-radius: 12px; padding: 6px; box-shadow: 0 10px 28px rgba(0, 0, 0, 0.58); }}
        popover.tray-pop separator {{ background-color: {border}; min-height: 1px; margin: 3px 4px; }}
        .tray-menu-box {{ padding: 2px; min-width: 165px; }}
        button.tray-menu-btn {{ background: transparent; background-image: none; border: none; border-radius: 6px; padding: 4px 9px; min-height: 22px; font-size: 8.5pt; font-weight: 600; color: {text}; box-shadow: none; }}
        button.tray-menu-btn:hover {{ background-color: {surface_hi}; color: {blue}; }}
        .tray-sub-box {{ border-left: 1.5px solid {border}; padding-left: 4px; margin: 2px 0; }}
        button.island-dot,
        button.island-dot:focus,
        button.island-dot:focus-visible,
        button.island-dot:active {{
            min-width: 14px; max-width: 14px;
            min-height: 14px; max-height: 14px;
            border-radius: 999px;
            padding: 0; margin: 0;
            background-color: {base};
            border: 2px solid {blue};
            box-shadow: none; background-image: none; outline: none;
            transition: all 150ms cubic-bezier(0.22, 1, 0.36, 1);
        }}
        button.island-dot:hover, button.island-dot.open {{
            background-color: {blue};
        }}
        .island-pill {{ background: transparent; background-color: transparent; border: none; box-shadow: none; padding: 0; margin: 0; }}
        .island-title {{ color: {text}; }}
        .island-sep {{ background: transparent; min-width: 0; min-height: 0; margin: 0; }}
        .island-app-badge {{ background-color: {surface}; border: 1px solid {border}; border-radius: 999px; min-width: 34px; max-width: 34px; min-height: 34px; max-height: 34px; padding: 0; margin: 2px 0; }}
        button.island-btn,
        button.island-btn:focus,
        button.island-btn:focus-visible,
        button.island-btn:active {{
            background-color: {surface};
            color: {text};
            border: 1px solid {border};
            border-radius: 999px;
            min-width: 34px; max-width: 34px;
            min-height: 34px; max-height: 34px;
            padding: 0; margin: 2px 0;
            box-shadow: none; background-image: none; outline: none;
            transition: all 150ms cubic-bezier(0.22, 1, 0.36, 1);
        }}
        button.island-btn:hover {{ background-color: {surface_hi}; border-color: {blue}; color: {blue}; }}
        button.island-btn.island-close:hover {{ background-color: {red}; border-color: {red}; color: {base}; }}
        ",
        base = c.base,
        surface = c.surface,
        surface_hi = c.surface_hi,
        border = c.border,
        text = c.text,
        dim = c.dim,
        blue = c.blue,
        red = c.red,
        bar_r_tl = c.bar_r_tl,
        bar_r_tr = c.bar_r_tr,
        bar_r_br = c.bar_r_br,
        bar_r_bl = c.bar_r_bl,
        pill_r = c.pill_r,
        bar_bw_t = c.bar_bw_t,
        bar_bw_r = c.bar_bw_r,
        bar_bw_b = c.bar_bw_b,
        bar_bw_l = c.bar_bw_l,
        bar_h = c.bar_h,
        bar_pad = c.bar_pad,
        font_family = c.font_family,
        bar_font_pt = c.bar_font_pt,
        clock_pt = c.clock_pt,
        task_icon_sz = c.task_icon_sz,
        btn_box = c.task_icon_sz + 8,
    );
    provider.load_from_data(&css);
}

#[derive(Clone, PartialEq)]
struct PinnedApp {
    id: String,
    name: String,
    exec: String,
    icon: String,
    terminal: bool,
}

fn load_pinned_apps() -> Vec<PinnedApp> {
    let home = std::env::var("HOME").unwrap_or_default();
    let pin_path = format!("{}/.config/start-menu/pinned.txt", home);
    let ids: Vec<String> = fs::read_to_string(pin_path)
        .unwrap_or_else(|_| "foot.desktop\nthunar.desktop\nbrave-browser.desktop\nbtop.desktop".into())
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    let dirs = [
        PathBuf::from(format!("{}/.local/share/applications", home)),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/usr/share/applications"),
    ];

    let mut out = Vec::new();
    for id in ids {
        for d in &dirs {
            let p = d.join(&id);
            if let Ok(txt) = fs::read_to_string(&p) {
                let mut in_entry = false;
                let (mut name, mut exec, mut icon, mut term) = (String::new(), String::new(), String::from("application-x-executable-symbolic"), false);
                for line in txt.lines() {
                    let t = line.trim();
                    if t.starts_with('[') && t.ends_with(']') { in_entry = t == "[Desktop Entry]"; continue; }
                    if !in_entry || t.starts_with('#') || !t.contains('=') { continue; }
                    if let Some((k, v)) = t.split_once('=') {
                        match k.trim() {
                            "Name" if name.is_empty() => name = v.trim().to_string(),
                            "Exec" if exec.is_empty() => {
                                exec = v.trim().split_whitespace().filter(|tok| !tok.starts_with('%')).collect::<Vec<_>>().join(" ");
                            }
                            "Icon" => icon = v.trim().to_string(),
                            "Terminal" => term = v.trim().eq_ignore_ascii_case("true"),
                            _ => {}
                        }
                    }
                }
                if !name.is_empty() && !exec.is_empty() {
                    out.push(PinnedApp { id: id.clone(), name, exec, icon, terminal: term });
                    break;
                }
            }
        }
    }
    out
}

fn read_cpu_sample() -> (u64, u64) {
    if let Ok(txt) = fs::read_to_string("/proc/stat") {
        if let Some(line) = txt.lines().next() {
            let nums: Vec<u64> = line.split_whitespace().skip(1).filter_map(|s| s.parse().ok()).collect();
            if nums.len() >= 4 {
                let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
                let total: u64 = nums.iter().sum();
                return (idle, total);
            }
        }
    }
    (0, 0)
}

fn read_mem_pct() -> u64 {
    if let Ok(txt) = fs::read_to_string("/proc/meminfo") {
        let (mut total, mut avail) = (0u64, 0u64);
        for line in txt.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
            }
        }
        if total > 0 { return ((total.saturating_sub(avail)) * 100) / total; }
    }
    0
}

fn read_net_bytes() -> Option<(u64, u64)> {
    let entries = fs::read_dir("/sys/class/net").ok()?;
    let (mut rx_sum, mut tx_sum, mut active) = (0u64, 0u64, false);
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "lo" || name.starts_with("docker") || name.starts_with("veth") { continue; }
        let oper = fs::read_to_string(entry.path().join("operstate")).unwrap_or_default();
        let st = oper.trim();
        if st == "up" || st == "unknown" {
            active = true;
            rx_sum += fs::read_to_string(entry.path().join("statistics/rx_bytes")).unwrap_or_default().trim().parse().unwrap_or(0);
            tx_sum += fs::read_to_string(entry.path().join("statistics/tx_bytes")).unwrap_or_default().trim().parse().unwrap_or(0);
        }
    }
    if active { Some((rx_sum, tx_sum)) } else { None }
}

fn fmt_rate(bps: f64) -> String {
    if bps >= 1_048_576.0 { format!("{:.1}M", bps / 1_048_576.0) }
    else if bps >= 1024.0 { format!("{:.0}K", bps / 1024.0) }
    else { format!("{:.0}B", bps) }
}

fn read_volume() -> (u32, bool) {
    let out = Command::new("wpctl").args(["get-volume", "@DEFAULT_AUDIO_SINK@"]).stderr(Stdio::null()).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let muted = out.contains("[MUTED]");
    let pct = out.split_whitespace().nth(1).and_then(|s| s.parse::<f64>().ok()).map(|v| (v * 100.0).round() as u32).unwrap_or(0);
    (pct, muted)
}

#[derive(Clone, PartialEq)]
struct WsInfo { idx: u8, active: bool, urgent: bool }

#[derive(Clone, PartialEq)]
struct WinInfo { id: u64, title: String, app_id: String, focused: bool, fullscreen: bool, win_w: f64, win_h: f64 }

fn niri_socket_req(req: &str) -> Option<serde_json::Value> {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;
    let sock_path = std::env::var("NIRI_SOCKET").ok()?;
    let mut stream = UnixStream::connect(sock_path).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(80)));
    stream.write_all(req.as_bytes()).ok()?;
    stream.write_all(b"
").ok()?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).ok()?;
    let root: serde_json::Value = serde_json::from_str(&line).ok()?;
    root.get("Ok").cloned()
}

fn query_niri_state() -> (Vec<WsInfo>, Vec<WinInfo>) {
    let mut workspaces = Vec::new();
    let mut windows = Vec::new();

    if let Some(ok) = niri_socket_req(r#""Workspaces""#) {
        if let Some(arr) = ok.get("Workspaces").and_then(|v| v.as_array()) {
            for item in arr {
                let idx = item.get("idx").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                let active = item.get("is_active").and_then(|v| v.as_bool()).unwrap_or(false);
                let urgent = item.get("is_urgent").and_then(|v| v.as_bool()).unwrap_or(false);
                if idx > 0 { workspaces.push(WsInfo { idx, active, urgent }); }
            }
        }
    }
    workspaces.sort_by_key(|w| w.idx);

    if let Some(ok) = niri_socket_req(r#""Windows""#) {
        if let Some(arr) = ok.get("Windows").and_then(|v| v.as_array()) {
            for item in arr {
                let id = item.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let app_id = item.get("app_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let focused = item.get("is_focused").and_then(|v| v.as_bool()).unwrap_or(false);
                let fullscreen = item.get("is_fullscreen").and_then(|v| v.as_bool()).unwrap_or(false)
                    || item.get("is_windowed_fullscreen").and_then(|v| v.as_bool()).unwrap_or(false);
                let wsz = item.get("layout").and_then(|l| l.get("window_size")).and_then(|s| s.as_array());
                let win_w = wsz.and_then(|a| a.first()).and_then(|v| v.as_f64()).unwrap_or(0.0);
                let win_h = wsz.and_then(|a| a.get(1)).and_then(|v| v.as_f64()).unwrap_or(0.0);
                if id > 0 && app_id != "waypaper" { windows.push(WinInfo { id, title, app_id, focused, fullscreen, win_w, win_h }); }
            }
        }
    }
    windows.sort_by_key(|w| w.id);
    (workspaces, windows)
}

fn make_app_icon(icon_str: &str, size: i32) -> GtkImage {
    let lower = icon_str.to_lowercase();
    let img = if icon_str.starts_with('/') && Path::new(icon_str).exists() {
        GtkImage::from_file(icon_str)
    } else if let Some(disp) = Display::default() {
        let theme = gtk4::IconTheme::for_display(&disp);
        if theme.has_icon(icon_str) { GtkImage::from_icon_name(icon_str) }
        else if theme.has_icon(&lower) { GtkImage::from_icon_name(&lower) }
        else { GtkImage::from_icon_name("application-x-executable-symbolic") }
    } else {
        GtkImage::from_icon_name("application-x-executable-symbolic")
    };
    img.set_pixel_size(size);
    img
}


fn clean_app_name(app_id: &str, title: &str) -> String {
    let raw = if !app_id.is_empty() { app_id } else { title };
    let base = raw.rsplit('.').next().unwrap_or(raw);
    let short = base.split(['-', '_']).next().unwrap_or(base);
    let mut chars = short.chars();
    match chars.next() {
        None => "Desktop".to_string(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

fn resolve_block_label(dev_name: &str, clean_model: &str) -> String {
    if let Ok(entries) = fs::read_dir("/dev/disk/by-label") {
        for e in entries.flatten() {
            if let Ok(target) = fs::read_link(e.path()) {
                let t_str = target.to_string_lossy();
                if t_str.ends_with(dev_name) || t_str.contains(&format!("/{}", dev_name)) {
                    let lbl = e.file_name().to_string_lossy().replace("\\x20", " ");
                    let trimmed = lbl.trim();
                    if !trimmed.is_empty() { return trimmed.to_string(); }
                }
            }
        }
    }
    if clean_model.to_lowercase().contains("reader") {
        return "SD Card".to_string();
    }
    if clean_model.is_empty() { "USB Drive".to_string() } else { clean_model.to_string() }
}

fn scan_external_devices() -> Option<(String, String, bool)> {
    let mut devs: Vec<String> = Vec::new();
    let mut has_usb_drive = false;
    if let Ok(entries) = fs::read_dir("/sys/block") {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("loop") || name.starts_with("zram") || name.starts_with("nvme") || name.starts_with("sr") { continue; }
            let rem = fs::read_to_string(e.path().join("removable")).unwrap_or_default();
            if rem.trim() != "1" { continue; }
            let sz: u64 = fs::read_to_string(e.path().join("size")).unwrap_or_default().trim().parse().unwrap_or(0);
            if sz == 0 { continue; }
            let raw_model = fs::read_to_string(e.path().join("device/model")).unwrap_or_default();
            let clean_model: String = raw_model.split_whitespace().collect::<Vec<_>>().join(" ");
            has_usb_drive = true;
            devs.push(resolve_block_label(&name, &clean_model));
        }
    }
    if let Ok(out) = Command::new("bluetoothctl").args(["devices", "Connected"]).stderr(Stdio::null()).output() {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let parts: Vec<&str> = line.splitn(3, ' ').collect();
            if parts.len() == 3 && parts[0] == "Device" {
                let bname: String = parts[2].split_whitespace().collect::<Vec<_>>().join(" ");
                if !bname.is_empty() { devs.push(bname); }
            }
        }
    }
    if devs.is_empty() { return None; }
    let label = if devs.len() == 1 { devs[0].clone() } else { format!("{} Devices", devs.len()) };
    let tip = format!("Connected: {}", devs.join(", "));
    Some((label, tip, has_usb_drive))
}

fn active_music_title() -> Option<String> {
    let pw_running = Command::new("pactl")
        .args(["list", "sink-inputs"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("Corked: no"))
        .unwrap_or(false);

    let mpris_status = Command::new("playerctl")
        .arg("status")
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    if !pw_running && mpris_status != "Playing" {
        return None;
    }

    let title = Command::new("playerctl")
        .args(["metadata", "--format", "{{title}}"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    Some(if title.is_empty() { "Audio".to_string() } else { title })
}


fn make_svg_icon(svg_body: &str, color: &str, size: i32) -> GtkImage {
    let ns = concat!("http://", "www.w3.org/2000/svg");
    let svg = format!(
        r#"<svg xmlns="{ns}" width="{s}" height="{s}" viewBox="0 0 16 16" fill="none" stroke="{c}" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#,
        ns = ns,
        s = size,
        c = color,
        body = svg_body
    );
    let stream = gtk4::gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(svg.into_bytes()));
    if let Ok(pb) = gtk4::gdk_pixbuf::Pixbuf::from_stream(&stream, gtk4::gio::Cancellable::NONE) {
        let tex = gtk4::gdk::Texture::for_pixbuf(&pb);
        let img = GtkImage::from_paintable(Some(&tex));
        img.set_pixel_size(size);
        img.set_valign(Align::Center);
        return img;
    }
    let fallback = GtkImage::from_icon_name("utilities-system-monitor-symbolic");
    fallback.set_pixel_size(size);
    fallback
}

const CPU_SVG: &str = r#"<rect x="4" y="4" width="8" height="8" rx="1.5"/><rect x="6.5" y="6.5" width="3" height="3"/><line x1="6" y1="1.5" x2="6" y2="4"/><line x1="10" y1="1.5" x2="10" y2="4"/><line x1="6" y1="12" x2="6" y2="14.5"/><line x1="10" y1="12" x2="10" y2="14.5"/><line x1="1.5" y1="6" x2="4" y2="6"/><line x1="1.5" y1="10" x2="4" y2="10"/><line x1="12" y1="6" x2="14.5" y2="6"/><line x1="12" y1="10" x2="14.5" y2="10"/>"#;
const RAM_SVG: &str = r#"<rect x="1.5" y="4.5" width="13" height="6" rx="1.2"/><line x1="4.5" y1="6.5" x2="4.5" y2="8.5"/><line x1="8" y1="6.5" x2="8" y2="8.5"/><line x1="11.5" y1="6.5" x2="11.5" y2="8.5"/><line x1="3.5" y1="10.5" x2="3.5" y2="12.5"/><line x1="6.5" y1="10.5" x2="6.5" y2="12.5"/><line x1="9.5" y1="10.5" x2="9.5" y2="12.5"/><line x1="12.5" y1="10.5" x2="12.5" y2="12.5"/>"#;

fn start_spectrum_listener() -> (std::sync::Arc<[std::sync::atomic::AtomicU32; 8]>, std::sync::Arc<std::sync::atomic::AtomicBool>) {
    use std::io::Read;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::Arc;

    let bands = Arc::new([
        AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
        AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    ]);
    let active_flag = Arc::new(AtomicBool::new(false));
    let bands_c = bands.clone();
    let flag_c = active_flag.clone();

    fn band_energy(samples: &[f64], target_hz: f64, rate: f64) -> f64 {
        let w = 2.0 * std::f64::consts::PI * target_hz / rate;
        let coeff = 2.0 * w.cos();
        let (mut s1, mut s2) = (0.0, 0.0);
        for &x in samples {
            let s0 = x + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0);
        (power.sqrt() / (samples.len() as f64 * 0.5)).min(1.0)
    }

    std::thread::spawn(move || {
        let freqs = [90.0, 180.0, 340.0, 620.0, 1100.0, 1800.0, 2700.0, 3600.0];
        let gains = [1.8, 2.0, 2.3, 2.6, 3.0, 3.4, 3.8, 4.4];
        loop {
            if !flag_c.load(Ordering::Relaxed) { for b in 0..8 { bands_c[b].store(0, Ordering::Relaxed); } std::thread::sleep(Duration::from_millis(350)); continue; }
            let child = Command::new("parec")
                .args([
                    "--device=@DEFAULT_SINK@.monitor",
                    "--format=s16le",
                    "--rate=8000",
                    "--channels=1",
                    "--latency-msec=25",
                ])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn();

            if let Ok(mut proc) = child {
                if let Some(mut out) = proc.stdout.take() {
                    let mut buf = [0u8; 320];
                    let mut samples = [0.0f64; 160];
                    let mut agc_peaks = [0.035_f64; 8];
                    while flag_c.load(Ordering::Relaxed) && out.read_exact(&mut buf).is_ok() {
                        for (i, chunk) in buf.chunks_exact(2).enumerate() {
                            samples[i] = i16::from_le_bytes([chunk[0], chunk[1]]) as f64 / 32768.0;
                        }
                        for b in 0..8 {
                            let raw = band_energy(&samples, freqs[b], 8000.0) * gains[b];
                            if raw > agc_peaks[b] {
                                agc_peaks[b] = agc_peaks[b] * 0.35 + raw * 0.65;
                            } else {
                                agc_peaks[b] = (agc_peaks[b] * 0.985).max(0.018);
                            }
                            let norm = (raw / agc_peaks[b]).clamp(0.0, 1.0);
                            let val = (norm.powf(0.85) * 92.0).min(100.0) as u32;
                            bands_c[b].store(val, Ordering::Relaxed);
                        }
                    }
                }
                let _ = proc.kill(); let _ = proc.wait();
            }
            for b in 0..8 {
                bands_c[b].store(0, Ordering::Relaxed);
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });

    (bands, active_flag)
}

fn parse_hex_rgb(hx: &str) -> (f64, f64, f64) {
    let h = hx.trim_start_matches('#');
    if h.len() >= 6 {
        let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(203) as f64 / 255.0;
        let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(166) as f64 / 255.0;
        let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(247) as f64 / 255.0;
        return (r, g, b);
    }
    (0.8, 0.65, 0.97)
}

fn format_clock() -> String {
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let t_val = now_secs as libc::time_t;
    unsafe { libc::localtime_r(&t_val, &mut tm); }
    let mons = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let m = mons.get(tm.tm_mon as usize).unwrap_or(&"");
    format!("{:02} {} · {:02}:{:02}", tm.tm_mday, m, tm.tm_hour, tm.tm_min)
}

fn main() {
    unsafe {
        std::env::set_var("GSK_RENDERER", "cairo");
        std::env::set_var("GDK_DEBUG", "no-portals");
    }

    let app = Application::builder()
        .application_id("local.niri.bar")
        .flags(ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(|app| {
        let display = Display::default().expect("No display");
        let scr_w = display.monitors().item(0)
            .and_then(|o| o.downcast::<gtk4::gdk::Monitor>().ok())
            .map(|m| m.geometry().width().max(800))
            .unwrap_or(1600);

        let pick_icon = |names: &[&str]| -> String {
            let theme = gtk4::IconTheme::for_display(&display);
            names.iter().copied().find(|n| theme.has_icon(n)).unwrap_or(names[0]).to_string()
        };

        let static_prov = CssProvider::new();
        static_prov.load_from_data(STATIC_CSS);
        gtk4::style_context_add_provider_for_display(&display, &static_prov, gtk4::STYLE_PROVIDER_PRIORITY_USER);

        let dyn_prov = CssProvider::new();
        let init_cfg = read_bar_cfg();
        apply_theme_css(&dyn_prov, &init_cfg);
        gtk4::style_context_add_provider_for_display(&display, &dyn_prov, gtk4::STYLE_PROVIDER_PRIORITY_USER + 10);

        let win = Window::builder()
            .application(app)
            .title("Niri Bar")
            .resizable(false)
            .decorated(false)
            .build();
        win.add_css_class("nb-win");

        win.init_layer_shell();
        win.set_layer(Layer::Top);
        win.set_namespace("niri-bar");
        win.set_keyboard_mode(KeyboardMode::None);

        // ================= MODE 0 & 1: FULL BAR =================
        let bar_box = CenterBox::new();
        bar_box.add_css_class("nb-bar");
        bar_box.set_hexpand(true);

        let left_box = GtkBox::new(Orientation::Horizontal, 4);
        left_box.set_valign(Align::Center);
        left_box.set_halign(Align::Start);
        left_box.set_hexpand(false);
        let center_pill = GtkBox::new(Orientation::Horizontal, 6);
        center_pill.add_css_class("nb-pill");
        center_pill.set_valign(Align::Center);
        let center_title = Label::new(Some("Desktop"));
        center_title.add_css_class("nb-win-title");
        center_title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        center_title.set_max_width_chars(32);
        center_pill.append(&center_title);

        let right_box = GtkBox::new(Orientation::Horizontal, 2);
        right_box.set_valign(Align::Center);
        right_box.set_halign(Align::End);
        right_box.set_hexpand(false);

        let nav_pill = GtkBox::new(Orientation::Horizontal, 2);
        nav_pill.add_css_class("nb-group-pill");
        nav_pill.set_valign(Align::Center);
        nav_pill.set_halign(Align::Start);
        nav_pill.set_hexpand(false);

        let make_bar_icon_btn = |icons: &[&str], tip: &str, px: i32| -> Button {
            let b = Button::new();
            b.add_css_class("nb-icon-btn");
            b.set_can_focus(false);
            b.set_valign(Align::Center);
            b.set_halign(Align::Center);
            b.set_tooltip_text(Some(tip));
            let c = GtkBox::new(Orientation::Horizontal, 0);
            c.set_hexpand(true); c.set_vexpand(true);
            c.set_halign(Align::Center); c.set_valign(Align::Center);
            let img = GtkImage::from_icon_name(&pick_icon(icons));
            img.set_pixel_size(px);
            c.append(&img);
            b.set_child(Some(&c));
            b
        };

        let btn_launcher = make_bar_icon_btn(&["view-app-grid-symbolic", "applications-other-symbolic"], "Applications (Super)", 15);
        btn_launcher.set_focus_on_click(false);
        btn_launcher.connect_clicked(|_| {
            spawn_bg("bash", &["-c", "if pgrep -x start-menu >/dev/null; then pkill -x start-menu; else start-menu & fi"]);
        });
        nav_pill.append(&btn_launcher);

        let ws_box = GtkBox::new(Orientation::Horizontal, 0);
        ws_box.add_css_class("nb-ws-box");
        let ws_scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
        ws_scroll.connect_scroll(|_, _, dy| {
            if dy < 0.0 { niri_action(&["focus-workspace-up"]); }
            else if dy > 0.0 { niri_action(&["focus-workspace-down"]); }
            glib::Propagation::Stop
        });
        ws_box.add_controller(ws_scroll);
        nav_pill.append(&ws_box);
        left_box.append(&nav_pill);

        let task_pill = GtkBox::new(Orientation::Horizontal, 2);
        task_pill.add_css_class("nb-group-pill");
        task_pill.set_valign(Align::Center);
        left_box.append(&task_pill);

        let make_stat_pill = |icons: &[&str], show_ico: bool, init_txt: &str| -> (GtkBox, GtkImage, Label) {
            let p = GtkBox::new(Orientation::Horizontal, 6);
            p.add_css_class("nb-pill");
            p.set_valign(Align::Center);
            let img = GtkImage::from_icon_name(&pick_icon(icons));
            img.set_pixel_size(14);
            img.set_valign(Align::Center);
            img.set_visible(show_ico);
            let l = Label::new(Some(init_txt));
            l.add_css_class("nb-stat");
            l.set_valign(Align::Center);
            p.append(&img);
            p.append(&l);
            (p, img, l)
        };

        let (net_pill, net_ico, net_lbl) = make_stat_pill(&["network-transmit-receive-symbolic"], false, "↑ 0B  ↓ 0B");
        let (vol_pill, vol_ico, vol_lbl) = make_stat_pill(&["audio-volume-high-symbolic"], true, "50%");
        let cpu_pill = GtkBox::new(Orientation::Horizontal, 6);
        cpu_pill.add_css_class("nb-pill");
        cpu_pill.set_valign(Align::Center);
        let cpu_ico = make_svg_icon(CPU_SVG, &init_cfg.text, 15);
        let cpu_lbl = Label::new(Some("0%"));
        cpu_lbl.add_css_class("nb-stat");
        cpu_lbl.set_valign(Align::Center);
        cpu_pill.append(&cpu_ico);
        cpu_pill.append(&cpu_lbl);

        let mem_pill = GtkBox::new(Orientation::Horizontal, 6);
        mem_pill.add_css_class("nb-pill");
        mem_pill.set_valign(Align::Center);
        let mem_ico = make_svg_icon(RAM_SVG, &init_cfg.text, 15);
        let mem_lbl = Label::new(Some("0%"));
        mem_lbl.add_css_class("nb-stat");
        mem_lbl.set_valign(Align::Center);
        mem_pill.append(&mem_ico);
        mem_pill.append(&mem_lbl);

        let vol_click = GestureClick::new();
        vol_click.connect_pressed(|_, _, _, _| spawn_bg("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]));
        vol_pill.add_controller(vol_click);

        let vol_scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
        vol_scroll.connect_scroll(|_, _, dy| {
            if dy < 0.0 { spawn_bg("wpctl", &["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "5%+"]); }
            else if dy > 0.0 { spawn_bg("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", "5%-"]); }
            glib::Propagation::Stop
        });
        vol_pill.add_controller(vol_scroll);

        let sys_click1 = GestureClick::new();
        sys_click1.connect_pressed(|_, _, _, _| spawn_bg("foot", &["-e", "btop"]));
        cpu_pill.add_controller(sys_click1);
        let sys_click2 = GestureClick::new();
        sys_click2.connect_pressed(|_, _, _, _| spawn_bg("foot", &["-e", "btop"]));
        mem_pill.add_controller(sys_click2);

                // 8-Band Dotted Spectrum Visualizer Pill (dots only, wider & lower profile)
        let music_pill = GtkBox::new(Orientation::Horizontal, 0);
        music_pill.add_css_class("nb-pill");
        music_pill.set_valign(Align::Center);
        music_pill.set_visible(false);

        let viz_area = gtk4::DrawingArea::new();
        viz_area.set_content_width(46);
        viz_area.set_content_height(13);
        viz_area.set_valign(Align::Center);
        music_pill.append(&viz_area);

        let m_click = GestureClick::new();
        m_click.connect_pressed(|_g, _n, _x, _y| spawn_bg("playerctl", &["play-pause"]));
        music_pill.add_controller(m_click);

        let m_scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
        m_scroll.connect_scroll(|_, _, dy| {
            if dy < 0.0 { spawn_bg("playerctl", &["previous"]); }
            else if dy > 0.0 { spawn_bg("playerctl", &["next"]); }
            glib::Propagation::Stop
        });
        music_pill.add_controller(m_scroll);

        right_box.append(&net_pill);
        right_box.append(&vol_pill);
        right_box.append(&cpu_pill);
        right_box.append(&mem_pill);
        right_box.append(&music_pill);

        let clock_cc = GtkBox::new(Orientation::Horizontal, 2);
        clock_cc.add_css_class("nb-group-pill");
        clock_cc.set_valign(Align::Center);
        clock_cc.set_halign(Align::End);
        clock_cc.set_hexpand(false);

        let clock_lbl = Label::new(Some(&format_clock()));
        clock_lbl.add_css_class("nb-clock");
        clock_lbl.set_valign(Align::Center);
        clock_cc.append(&clock_lbl);

        let btn_cc = make_bar_icon_btn(&["preferences-system-notifications-symbolic", "bell-symbolic", "user-available-symbolic"], "Control Center", 15);
        btn_cc.set_focus_on_click(false);
        btn_cc.connect_clicked(|_| spawn_bg("control-center", &[]));
        clock_cc.append(&btn_cc);
        let dev_pill = GtkBox::new(Orientation::Horizontal, 5);
        dev_pill.add_css_class("nb-pill");
        dev_pill.set_valign(Align::Center);
        dev_pill.set_visible(false);
        let dev_ico = GtkImage::from_icon_name("drive-removable-media-usb-symbolic");
        dev_ico.set_pixel_size(14);
        let dev_lbl = Label::new(None);
        dev_lbl.add_css_class("nb-stat");
        dev_lbl.set_max_width_chars(14);
        dev_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        dev_pill.append(&dev_ico);
        dev_pill.append(&dev_lbl);
        let dev_is_usb = Rc::new(Cell::new(false));
        let dev_usb_c = dev_is_usb.clone();
        let dev_click = GestureClick::new();
        dev_click.connect_pressed(move |_, _, _, _| {
            if dev_usb_c.get() { spawn_bg("thunar", &[]); }
            else { spawn_bg("control-center", &[]); }
        });
        dev_pill.add_controller(dev_click);
        right_box.append(&dev_pill);

        let tray_pill = tray::build_tray_pill();
        right_box.append(&tray_pill);
        right_box.append(&clock_cc);

        left_box.add_css_class("nb-island-box");
        center_pill.add_css_class("nb-island-box");
        right_box.add_css_class("nb-island-box");
        let is_cozy_init = init_cfg.bar_r_tl == 20 && init_cfg.bar_r_tr == 20 && init_cfg.bar_r_br == 20 && init_cfg.bar_r_bl == 20 && init_cfg.bar_h == 41 && init_cfg.margin_v == 5;
        if is_cozy_init {
            bar_box.add_css_class("nb-three-box");
        }
        bar_box.set_start_widget(Some(&left_box));
        bar_box.set_center_widget(Some(&center_pill));
        bar_box.set_end_widget(Some(&right_box));

        // ================= MODE 2: PURE ICON DOCK (AUTO-HIDE) =================
        let dock_root = GtkBox::new(Orientation::Vertical, 0);
        dock_root.set_halign(Align::Center);

        let dock_rev = Revealer::builder()
            .transition_type(RevealerTransitionType::SlideUp)
            .transition_duration(170)
            .reveal_child(false)
            .build();

        let dock_pill = GtkBox::new(Orientation::Horizontal, 2);
        dock_pill.add_css_class("dock-stadium");
        dock_pill.set_halign(Align::Center);
        dock_pill.set_valign(Align::Center);

        let make_dock_circle = |icons: &[&str], tip: &str, px: i32| -> Button {
            let b = Button::new();
            b.add_css_class("dock-circle");
            b.set_can_focus(false);
            b.set_valign(Align::Center);
            b.set_halign(Align::Center);
            b.set_tooltip_text(Some(tip));
            let c = GtkBox::new(Orientation::Horizontal, 0);
            c.set_hexpand(true); c.set_vexpand(true);
            c.set_halign(Align::Center); c.set_valign(Align::Center);
            let img = GtkImage::from_icon_name(&pick_icon(icons));
            img.set_pixel_size(px);
            c.append(&img);
            b.set_child(Some(&c));
            b
        };

        let dock_launch = make_dock_circle(&["view-app-grid-symbolic", "applications-other-symbolic"], "Applications (Super)", 19);
        dock_launch.set_focus_on_click(false);
        dock_launch.connect_clicked(|_| {
            spawn_bg("bash", &["-c", "if pgrep -x start-menu >/dev/null; then pkill -x start-menu; else start-menu & fi"]);
        });
        dock_pill.append(&dock_launch);

        let dock_ws = GtkBox::new(Orientation::Horizontal, 0);
        dock_ws.add_css_class("dock-ws-box");
        dock_ws.set_margin_start(4);
        dock_ws.set_margin_end(4);
        dock_ws.set_valign(Align::Center);
        let dock_ws_scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
        dock_ws_scroll.connect_scroll(|_, _, dy| {
            if dy < 0.0 { niri_action(&["focus-workspace-up"]); }
            else if dy > 0.0 { niri_action(&["focus-workspace-down"]); }
            glib::Propagation::Stop
        });
        dock_ws.add_controller(dock_ws_scroll);
        dock_pill.append(&dock_ws);

        let dock_apps = GtkBox::new(Orientation::Horizontal, 2);
        dock_apps.set_valign(Align::Center);
        dock_pill.append(&dock_apps);

        let dock_sep2 = GtkBox::new(Orientation::Vertical, 0);
        dock_sep2.add_css_class("dock-sep");
        dock_sep2.set_valign(Align::Center);
dock_pill.append(&dock_sep2);
let dock_cc = make_dock_circle(&["preferences-system-notifications-symbolic", "bell-symbolic", "user-available-symbolic"], "Control Center", 19);
        {
            let gc = gtk4::GestureClick::new();
            gc.set_propagation_phase(gtk4::PropagationPhase::Capture);
            gc.connect_released(|_, _, _, _| spawn_bg("control-center", &[]));
            dock_cc.add_controller(gc);
        }
dock_pill.append(&dock_cc);
dock_rev.set_child(Some(&dock_pill));
dock_root.append(&dock_rev);
let dock_sensor = GtkBox::new(Orientation::Horizontal, 0);
dock_sensor.add_css_class("dock-sensor");
dock_sensor.set_size_request(440, 4);
        dock_sensor.set_halign(Align::Center);
dock_root.append(&dock_sensor);
let hovered = Rc::new(Cell::new(false));
let hide_gen = Rc::new(Cell::new(0u64));
let motion = EventControllerMotion::new();
{
let h = hovered.clone(); let g = hide_gen.clone(); let r = dock_rev.clone();
motion.connect_enter(move |_c, _x, _y| {
h.set(true); g.set(g.get().wrapping_add(1)); r.set_reveal_child(true);
});
}
{
let h = hovered.clone(); let g = hide_gen.clone(); let r = dock_rev.clone();
motion.connect_leave(move |_c| {
h.set(false);
let cur_g = g.get().wrapping_add(1);
g.set(cur_g);
let hc = h.clone(); let gc = g.clone(); let rc = r.clone();
glib::timeout_add_local(Duration::from_millis(280), move || {
if !hc.get() && gc.get() == cur_g { rc.set_reveal_child(false); }
glib::ControlFlow::Break
});
});
}
dock_root.add_controller(motion);
// Apply layout mode dynamically (0 = Bottom Bar, 1 = Top Bar, 2 = Pure Icon Dock)
let apply_mode = {
let win = win.clone();
let bar_box = bar_box.clone();
let dock_root = dock_root.clone();
let dock_rev = dock_rev.clone();
move |c: &BarCfg| {
if c.mode == 2 {
dock_rev.set_reveal_child(false);
win.set_default_width(-1);
win.set_default_height(-1);
win.set_anchor(Edge::Top, false);
win.set_anchor(Edge::Bottom, true);
win.set_anchor(Edge::Left, false);
win.set_anchor(Edge::Right, false);
win.set_margin(Edge::Bottom, 0);
win.set_margin(Edge::Top, 0);
win.set_margin(Edge::Left, 0);
win.set_margin(Edge::Right, 0);
win.set_exclusive_zone(-1);
win.set_child(Some(&dock_root));
} else {
let is_top = c.mode == 1;
win.set_default_width(scr_w - c.margin_h * 2);
win.set_default_height(c.bar_h);
win.set_anchor(Edge::Top, is_top);
win.set_anchor(Edge::Bottom, !is_top);
win.set_anchor(Edge::Left, true);
win.set_anchor(Edge::Right, true);
win.set_margin(Edge::Top, if is_top { c.margin_v } else { 0 });
win.set_margin(Edge::Bottom, if is_top { 0 } else { c.margin_v });
win.set_margin(Edge::Left, c.margin_h);
win.set_margin(Edge::Right, c.margin_h);
if c.bar_r_tl == 0 && c.bar_r_tr == 0 && c.bar_r_br == 0 && c.bar_r_bl == 0 && c.margin_v == 0 && c.margin_h == 0 && c.bar_bw_t > 0 {
    win.set_exclusive_zone((c.bar_h - c.bar_bw_t).max(1));
} else {
    win.auto_exclusive_zone_enable();
}
win.set_child(Some(&bar_box));
}
}
};

        // ================= INTEGRATED TOP DYNAMIC WINDOW ISLAND =================
        let isl_win = Window::builder()
            .application(app)
            .title("Niri Window Island")
            .resizable(false)
            .decorated(false)
            .build();
        isl_win.add_css_class("nb-win");
        isl_win.init_layer_shell();
        isl_win.set_layer(Layer::Overlay);
        isl_win.set_namespace("niri-window-island");
        isl_win.set_keyboard_mode(KeyboardMode::None);
        isl_win.set_default_width(46);
        isl_win.set_default_height(14);
        isl_win.set_exclusive_zone(-1);

        let isl_root = GtkBox::new(Orientation::Vertical, 6);
        isl_root.set_size_request(46, -1);
        isl_root.set_halign(Align::Center);

        let isl_dot = Button::new();
        isl_dot.add_css_class("island-dot");
        isl_dot.set_can_focus(false);
        isl_dot.set_focus_on_click(false);
        isl_dot.set_tooltip_text(Some("Window Controls"));

        let isl_rev = Revealer::builder()
            .transition_type(RevealerTransitionType::SlideDown)
            .transition_duration(170)
            .reveal_child(false)
            .visible(false)
            .build();

        let isl_pill = GtkBox::new(Orientation::Vertical, 2);
        isl_pill.add_css_class("island-pill");
        isl_pill.set_halign(Align::Center);
        isl_pill.set_valign(Align::Center);

        let isl_icon_holder = GtkBox::new(Orientation::Horizontal, 0);
        isl_icon_holder.add_css_class("island-app-badge");
        isl_icon_holder.set_halign(Align::Center);
        isl_icon_holder.set_valign(Align::Center);
        let init_ico = make_app_icon("user-desktop-symbolic", 16);
        init_ico.set_hexpand(true); init_ico.set_vexpand(true);
        init_ico.set_halign(Align::Center); init_ico.set_valign(Align::Center);
        isl_icon_holder.append(&init_ico);
        isl_pill.append(&isl_icon_holder);

        let isl_title = Label::new(Some("Desktop"));
        isl_title.add_css_class("island-title");
        isl_title.set_visible(false);

        let isl_sep = GtkBox::new(Orientation::Horizontal, 0);
        isl_sep.add_css_class("island-sep");
        isl_sep.set_halign(Align::Center);
        isl_pill.append(&isl_sep);

        let mk_isl_btn = |icons: &[&str], tip: &str, cls: Option<&str>| -> Button {
            let b = Button::new();
            b.add_css_class("island-btn");
            if let Some(c) = cls { b.add_css_class(c); }
            b.set_can_focus(false);
            b.set_tooltip_text(Some(tip));
            let c = GtkBox::new(Orientation::Horizontal, 0);
            c.set_hexpand(true); c.set_vexpand(true);
            c.set_halign(Align::Center); c.set_valign(Align::Center);
            let img = GtkImage::from_icon_name(&pick_icon(icons));
            img.set_pixel_size(14);
            c.append(&img);
            b.set_child(Some(&c));
            b
        };

        let ib_flt = mk_isl_btn(&["window-restore-symbolic", "view-paged-symbolic"], "Toggle Floating", None);
        ib_flt.connect_clicked(|_b| niri_action(&["toggle-window-floating"]));
        let ib_ctr = mk_isl_btn(&["format-justify-center-symbolic", "zoom-fit-best-symbolic"], "Center Column", None);
        ib_ctr.connect_clicked(|_b| niri_action(&["center-column"]));
        let ib_max = mk_isl_btn(&["window-maximize-symbolic", "view-fullscreen-symbolic"], "Maximize Column", None);
        ib_max.connect_clicked(|_b| niri_action(&["maximize-column"]));
        let ib_ful = mk_isl_btn(&["view-fullscreen-symbolic"], "Fullscreen Window", None);
        ib_ful.connect_clicked(|_b| niri_action(&["fullscreen-window"]));
        let ib_cls = mk_isl_btn(&["window-close-symbolic"], "Close Window", Some("island-close"));
        ib_cls.connect_clicked(|_b| niri_action(&["close-window"]));

        isl_pill.append(&ib_flt);
        isl_pill.append(&ib_ctr);
        isl_pill.append(&ib_max);
        isl_pill.append(&ib_ful);
        isl_pill.append(&ib_cls);

        isl_rev.set_child(Some(&isl_pill));
        isl_root.append(&isl_dot);
        isl_root.append(&isl_rev);
        isl_win.set_child(Some(&isl_root));

        let apply_isl_corner = {
            let w = isl_win.clone();
            let rt = isl_root.clone();
            let dt = isl_dot.clone();
            let rv = isl_rev.clone();
            move |c: &BarCfg| {
                let is_left = c.dot_pos == 1 || c.dot_pos == 3;
                let is_bottom = c.dot_pos == 2 || c.dot_pos == 3;
                let bar_offset = if c.mode != 2 { c.bar_h + c.margin_v } else { 0 };
                let win_inset_x = c.win_gaps + c.win_struts;
                let win_inset_y = c.win_gaps + c.win_struts;
                let dot_pad = 8; // exact 8px from window border on BOTH axes!
                let target_x = win_inset_x + dot_pad;
                let target_y = win_inset_y + dot_pad;
                // Center 14px dot inside the 46px column (16px inner offset) or align with 6px margin
                let win_margin_x = (target_x - 6).max(0);
                let dot_inner_x = (target_x - win_margin_x).max(0);

                w.set_anchor(Edge::Top, !is_bottom);
                w.set_anchor(Edge::Bottom, is_bottom);
                w.set_anchor(Edge::Right, !is_left);
                w.set_anchor(Edge::Left, is_left);
                w.set_margin(Edge::Top, if !is_bottom { target_y + if c.mode == 1 { bar_offset } else { 0 } } else { 0 });
                w.set_margin(Edge::Bottom, if is_bottom { target_y + if c.mode == 0 { bar_offset } else { 0 } } else { 0 });
                w.set_margin(Edge::Right, if !is_left { win_margin_x } else { 0 });
                w.set_margin(Edge::Left, if is_left { win_margin_x } else { 0 });

                rt.set_valign(if is_bottom { Align::End } else { Align::Start });
                dt.set_valign(if is_bottom { Align::End } else { Align::Start });
                dt.set_halign(if is_left { Align::Start } else { Align::End });
                dt.set_margin_start(if is_left { dot_inner_x } else { 0 });
                dt.set_margin_end(if !is_left { dot_inner_x } else { 0 });

                rv.set_halign(if is_left { Align::End } else { Align::Start });
                rv.set_transition_type(if is_bottom { RevealerTransitionType::SlideUp } else { RevealerTransitionType::SlideDown });

                while let Some(ch) = rt.first_child() { rt.remove(&ch); }
                if is_bottom {
                    rt.append(&rv);
                    rt.append(&dt);
                } else {
                    rt.append(&dt);
                    rt.append(&rv);
                }
            }
        };
        apply_isl_corner(&init_cfg);

        let isl_scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
        isl_scroll.connect_scroll(|_, _, dy| {
            if dy < 0.0 { niri_action(&["focus-column-left"]); }
            else if dy > 0.0 { niri_action(&["focus-column-right"]); }
            glib::Propagation::Stop
        });
        isl_pill.add_controller(isl_scroll);

        let isl_open = Rc::new(Cell::new(false));
        {
            let st = isl_open.clone();
            let r = isl_rev.clone();
            let d = isl_dot.clone();
            let w = isl_win.clone();
            isl_dot.connect_clicked(move |_| {
                let next = !st.get();
                st.set(next);
                if next {
                    d.add_css_class("open");
                    r.set_visible(true);
                    r.set_reveal_child(true);
                } else {
                    d.remove_css_class("open");
                    r.set_reveal_child(false);
                    let r2 = r.clone();
                    let w2 = w.clone();
                    let st2 = st.clone();
                    glib::timeout_add_local_once(Duration::from_millis(175), move || {
                        if !st2.get() {
                            r2.set_visible(false);
                            w2.set_default_width(14);
                            w2.set_default_height(14);
                        }
                    });
                }
            });
        }

        isl_win.set_visible(init_cfg.titlebars);
        if init_cfg.titlebars {
            isl_win.present();
        }

        launcher::mount(app);
        // cc::mount(app);
        net_pill.set_visible(init_cfg.show_net);
        vol_pill.set_visible(init_cfg.show_vol);
        cpu_pill.set_visible(init_cfg.show_sys);
        mem_pill.set_visible(init_cfg.show_sys);
        apply_mode(&init_cfg);
win.present();
// Sync workspaces & windows into both bar and dock containers
let prev_ws = Rc::new(RefCell::new(Vec::new()));
let prev_wins = Rc::new(RefCell::new(Vec::new()));
let prev_pins = Rc::new(RefCell::new(Vec::new()));
let ws_bar_c = ws_box.clone();
let ws_dock_c = dock_ws.clone();
let task_bar_c = task_pill.clone();
let task_dock_c = dock_apps.clone();
let center_pill_c = center_pill.clone();
let center_title_c = center_title.clone();
        let isl_title_c = isl_title.clone();
        let isl_icon_c = isl_icon_holder.clone();
let sync_niri = move || {
let (ws_list, win_list) = query_niri_state();
 win_list.iter().any(|w| w.focused && (w.fullscreen || (w.win_w >= 1919.0 && w.win_h >= 1079.0)));
let fs_hidden = win_list.iter().any(|w| w.focused && (w.fullscreen || (w.win_w >= 1919.0 && w.win_h >= 1079.0)));
win.set_visible(!fs_hidden);
let has_focused_win = win_list.iter().any(|w| w.focused);
isl_win.set_visible(has_focused_win);
let pins = load_pinned_apps();
if *prev_ws.borrow() != ws_list {
*prev_ws.borrow_mut() = ws_list.clone();
for container in [&ws_bar_c, &ws_dock_c] {
while let Some(c) = container.first_child() { container.remove(&c); }
for ws in &ws_list {
let b = Button::new();
b.add_css_class("nb-ws-dot");
b.set_can_focus(false);
if ws.active { b.add_css_class("active"); }
if ws.urgent { b.add_css_class("urgent"); }
let idx_str = ws.idx.to_string();
b.connect_clicked(move |_btn| niri_action(&["focus-workspace", &idx_str]));
container.append(&b);
}
}
}
if *prev_wins.borrow() != win_list || *prev_pins.borrow() != *pins {
*prev_wins.borrow_mut() = win_list.clone();
*prev_pins.borrow_mut() = pins.to_vec();
// Update center active window title in Full Bar
if let Some(focused) = win_list.iter().find(|w| w.focused) {
center_pill_c.set_visible(read_bar_cfg().show_center_app);
let _t = if focused.title.is_empty() { &focused.app_id } else { &focused.title };
center_title_c.set_text(&clean_app_name(&focused.app_id, &focused.title));
                    let raw_t = if focused.title.is_empty() { &focused.app_id } else { &focused.title };
                    isl_title_c.set_text(raw_t);
                    while let Some(c) = isl_icon_c.first_child() { isl_icon_c.remove(&c); }
                    let ico = make_app_icon(&focused.app_id, 16);
                    ico.set_hexpand(true); ico.set_vexpand(true);
                    ico.set_halign(Align::Center); ico.set_valign(Align::Center);
                    isl_icon_c.append(&ico);
} else {
center_pill_c.set_visible(false);
                    isl_title_c.set_text("Empty Workspace");
                    while let Some(c) = isl_icon_c.first_child() { isl_icon_c.remove(&c); }
                    let ico = make_app_icon("user-desktop-symbolic", 16);
                    ico.set_hexpand(true); ico.set_vexpand(true);
                    ico.set_halign(Align::Center); ico.set_valign(Align::Center);
                    isl_icon_c.append(&ico);
}
// Update Full Bar running windows pill
task_bar_c.set_visible(!win_list.is_empty());
while let Some(c) = task_bar_c.first_child() { task_bar_c.remove(&c); }
for w in &win_list {
let b = Button::new();
b.add_css_class("nb-task-btn");
b.set_can_focus(false);
b.set_tooltip_text(Some(&w.title));
if w.focused { b.add_css_class("active"); }
                    let center = GtkBox::new(Orientation::Horizontal, 0);
                    center.set_hexpand(true); center.set_vexpand(true);
                    center.set_halign(Align::Center); center.set_valign(Align::Center);
                    let ico = make_app_icon(&w.app_id, read_bar_cfg().task_icon_sz);
                    center.append(&ico);
                    b.set_child(Some(&center));
let id_str = w.id.to_string();
let id_mid = id_str.clone();
b.connect_clicked(move |_btn| niri_action(&["focus-window", "--id", &id_str]));
let mid = GestureClick::new();
mid.set_button(2);
mid.connect_pressed(move |_g, _n, _x, _y| niri_action(&["close-window", "--id", &id_mid]));
b.add_controller(mid);
task_bar_c.append(&b);
}
// Update Pure Icon Dock (Pinned Apps + Any Extra Running Windows)
while let Some(c) = task_dock_c.first_child() { task_dock_c.remove(&c); }
let mut matched_win_ids = HashSet::new();

for p in pins {
let p_key = p.id.trim_end_matches(".desktop").to_lowercase();
let matching_win = win_list.iter().find(|w| {
let aid = w.app_id.to_lowercase();
!aid.is_empty() && (aid == p_key || aid.contains(&p_key) || p_key.contains(&aid))
});

let b = Button::new();
b.add_css_class("dock-app");
b.set_can_focus(false);
b.set_tooltip_text(Some(&p.name));

if let Some(mw) = matching_win {
matched_win_ids.insert(mw.id);
if mw.focused { b.add_css_class("active"); } else { b.add_css_class("open"); }
}

let center = GtkBox::new(Orientation::Horizontal, 0);
center.set_hexpand(true);
center.set_vexpand(true);
center.set_halign(Align::Center);
center.set_valign(Align::Center);
center.append(&make_app_icon(&p.icon, 30));
b.set_child(Some(&center));

if let Some(mw) = matching_win {
let id_str = mw.id.to_string();
b.connect_clicked(move |_btn| niri_action(&["focus-window", "--id", &id_str]));
} else {
let cmd_str = if p.terminal { format!("foot -e {}", p.exec) } else { p.exec.clone() };
b.connect_clicked(move |_btn| spawn_bg("sh", &["-c", &cmd_str]));
}
task_dock_c.append(&b);
}

for w in &win_list {
if matched_win_ids.contains(&w.id) { continue; }
let b = Button::new();
b.add_css_class("dock-app");
b.add_css_class(if w.focused { "active" } else { "open" });
b.set_can_focus(false);
b.set_tooltip_text(Some(&w.title));

let center = GtkBox::new(Orientation::Horizontal, 0);
center.set_hexpand(true);
center.set_vexpand(true);
center.set_halign(Align::Center);
center.set_valign(Align::Center);
center.append(&make_app_icon(&w.app_id, 30));
b.set_child(Some(&center));

let id_str = w.id.to_string();
let id_mid = id_str.clone();
b.connect_clicked(move |_btn| niri_action(&["focus-window", "--id", &id_str]));
let mid = GestureClick::new();
mid.set_button(2);
mid.connect_pressed(move |_g, _n, _x, _y| niri_action(&["close-window", "--id", &id_mid]));
b.add_controller(mid);
task_dock_c.append(&b);
}
}
};
sync_niri();
glib::timeout_add_local(Duration::from_millis(160), move || {
sync_niri();
glib::ControlFlow::Continue
});
        let (spectrum, audio_active_flag) = start_spectrum_listener();
        let smooth_levels = Rc::new(RefCell::new([0.10_f64; 8]));
        let viz_color = Rc::new(RefCell::new(init_cfg.blue.clone()));

        {
            let levels_draw = smooth_levels.clone();
            let color_draw = viz_color.clone();
            viz_area.set_draw_func(move |_area, cr, w, h| {
                let (r, g, b) = parse_hex_rgb(&color_draw.borrow());
                let lvls = *levels_draw.borrow();
                let cols = 8;
                let rows = 4;
                let dot_r = 1.25;
                let step_x = (w as f64 - 4.0) / (cols as f64 - 1.0);
                let step_y = (h as f64 - 3.0) / (rows as f64 - 1.0);

                for col in 0..cols {
                    let cx = 2.0 + col as f64 * step_x;
                    let active_dots = lvls[col] * rows as f64;
                    for row in 0..rows {
                        let inv_row = (rows - 1 - row) as f64;
                        let cy = 1.5 + row as f64 * step_y;
                        let alpha = if active_dots >= inv_row + 0.85 {
                            1.0
                        } else if active_dots > inv_row {
                            0.22 + 0.78 * (active_dots - inv_row)
                        } else {
                            0.16
                        };
                        cr.set_source_rgba(r, g, b, alpha);
                        cr.arc(cx, cy, dot_r, 0.0, 2.0 * std::f64::consts::PI);
                        let _ = cr.fill();
                    }
                }
            });
        }

        let viz_area_c = viz_area.clone();
        let music_pill_c = music_pill.clone();
        let levels_tick = smooth_levels.clone();
        glib::timeout_add_local(Duration::from_millis(16), move || {
            if music_pill_c.is_visible() {
                let mut lvls = levels_tick.borrow_mut();
                for i in 0..8 {
                    let target = (spectrum[i].load(std::sync::atomic::Ordering::Relaxed) as f64 / 100.0).max(0.08);
                    if target > lvls[i] {
                        lvls[i] = lvls[i] * 0.35 + target * 0.65;
                    } else {
                        lvls[i] = (lvls[i] * 0.83).max(0.08);
                    }
                }
                viz_area_c.queue_draw();
            }
            glib::ControlFlow::Continue
        });

        let prev_cpu = Rc::new(Cell::new(read_cpu_sample()));
let prev_net = Rc::new(RefCell::new((read_net_bytes(), Instant::now())));
let prev_cfg = Rc::new(RefCell::new(init_cfg));
glib::timeout_add_local(Duration::from_millis(300), move || {
let cfg = read_bar_cfg();
if *prev_cfg.borrow() != cfg {
let _col_changed = prev_cfg.borrow().text != cfg.text;
                let mode_changed = prev_cfg.borrow().mode != cfg.mode
|| prev_cfg.borrow().margin_v != cfg.margin_v
|| prev_cfg.borrow().margin_h != cfg.margin_h
|| prev_cfg.borrow().bar_h != cfg.bar_h
|| prev_cfg.borrow().bar_r_tl != cfg.bar_r_tl
|| prev_cfg.borrow().bar_bw_t != cfg.bar_bw_t
|| prev_cfg.borrow().dot_pos != cfg.dot_pos
|| prev_cfg.borrow().win_gaps != cfg.win_gaps
|| prev_cfg.borrow().win_struts != cfg.win_struts;
*prev_cfg.borrow_mut() = cfg.clone();
let is_cozy = cfg.bar_r_tl == 20 && cfg.bar_r_tr == 20 && cfg.bar_r_br == 20 && cfg.bar_r_bl == 20 && cfg.bar_h == 41 && cfg.margin_v == 5;
if is_cozy {
    bar_box.add_css_class("nb-three-box");
} else {
    bar_box.remove_css_class("nb-three-box");
}
apply_theme_css(&dyn_prov, &cfg);
                *viz_color.borrow_mut() = cfg.blue.clone();
                if let Some(p) = make_svg_icon(CPU_SVG, &cfg.text, cfg.sys_icon_sz).paintable() { cpu_ico.set_paintable(Some(&p)); }
                if let Some(p) = make_svg_icon(RAM_SVG, &cfg.text, cfg.sys_icon_sz).paintable() { mem_ico.set_paintable(Some(&p)); }
                net_ico.set_pixel_size(cfg.sys_icon_sz);
                vol_ico.set_pixel_size(cfg.sys_icon_sz);
                dev_ico.set_pixel_size(cfg.sys_icon_sz);
                viz_area.set_content_width(cfg.viz_w);
                if let Some(img) = btn_cc.child().and_downcast::<GtkImage>() { img.set_pixel_size(cfg.sys_icon_sz); }
if mode_changed {
apply_mode(&cfg);
apply_isl_corner(&cfg);
}
net_pill.set_visible(cfg.show_net);
vol_pill.set_visible(cfg.show_vol);
cpu_pill.set_visible(cfg.show_sys);
mem_pill.set_visible(cfg.show_sys);
tray_pill.set_visible(cfg.show_tray);
if !cfg.show_center_app { center_pill.set_visible(false); }
}
if cfg.mode != 2 {
let (idle1, tot1) = prev_cpu.get();
let (idle2, tot2) = read_cpu_sample();
prev_cpu.set((idle2, tot2));
let dt = tot2.saturating_sub(tot1);
let di = idle2.saturating_sub(idle1);
let cpu_pct = if dt > 0 { ((dt.saturating_sub(di)) * 100) / dt } else { 0 };
cpu_lbl.set_text(&format!("{}%", cpu_pct));
mem_lbl.set_text(&format!("{}%", read_mem_pct()));
let now = Instant::now();
let cur_net = read_net_bytes();
let mut prev_n = prev_net.borrow_mut();
match (prev_n.0, cur_net) {
(Some((rx1, tx1)), Some((rx2, tx2))) => {
let secs = now.duration_since(prev_n.1).as_secs_f64().max(0.2);
let up = fmt_rate(tx2.saturating_sub(tx1) as f64 / secs);
let dn = fmt_rate(rx2.saturating_sub(rx1) as f64 / secs);
net_lbl.set_text(&format!("↑ {}  ↓ {}", up, dn));
}
(_, None) => net_lbl.set_text("Off"),
_ => {}
}
*prev_n = (cur_net, now);
let (vol, muted) = read_volume();
if muted {
vol_ico.set_icon_name(Some("audio-volume-muted-symbolic"));
vol_lbl.set_text("Mute");
} else {
let v_icon = if vol == 0 { "audio-volume-muted-symbolic" }
else if vol < 35 { "audio-volume-low-symbolic" }
else if vol < 70 { "audio-volume-medium-symbolic" }
else { "audio-volume-high-symbolic" };
vol_ico.set_icon_name(Some(v_icon));
vol_lbl.set_text(&format!("{}%", vol));
}
                let playing = active_music_title().is_some();
                audio_active_flag.store(playing, std::sync::atomic::Ordering::Relaxed);
                music_pill.set_visible(playing && cfg.show_visualizer);

                if let Some((d_lbl, d_tip, is_usb)) = scan_external_devices() {
                    dev_is_usb.set(is_usb);
                    dev_ico.set_icon_name(Some(if is_usb { "drive-removable-media-usb-symbolic" } else { "bluetooth-active-symbolic" }));
                    dev_lbl.set_text(&d_lbl);
                    dev_pill.set_tooltip_text(Some(&d_tip));
                    dev_pill.set_visible(true);
                } else {
                    dev_pill.set_visible(false);
                }
                clock_lbl.set_text(&format_clock());
}
glib::ControlFlow::Continue
});
});
app.run();
}
