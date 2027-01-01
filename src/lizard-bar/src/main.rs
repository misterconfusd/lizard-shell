use gtk4::Popover;
mod tray;
mod glass;
// mod cc;
mod launcher;
use gtk4::gdk::Display;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CenterBox, CssProvider, DragSource, DropTarget, EventControllerMotion,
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
    border-radius: 10px;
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
    border: none;
    padding: 0; margin: 0 2px;
    border: none; outline: none;
    box-shadow: none; background-image: none;
    background: transparent;
}
.nb-task-dot {
    min-width: 4px; max-width: 4px;
    min-height: 3px; max-height: 3px;
    border-radius: 10px;
    margin-top: 2px;
    background: transparent;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}
.nb-task-dot.active { min-width: 11px; max-width: 11px; }
.nb-win-title { font-size: 11.5px; font-weight: 600; opacity: 0.9; }
.nb-viz-dots { font-family: monospace; font-size: 11px; letter-spacing: 1px; }
.nb-clock { padding: 0 10px; font-weight: bold; font-size: 12px; }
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
        bar_h: 46,
        bar_r_tl: 24,
        bar_r_tr: 24,
        bar_r_br: 24,
        bar_r_bl: 24,
        bar_bw_t: 2,
        bar_bw_r: 2,
        bar_bw_b: 2,
        bar_bw_l: 2,
        bar_pad: 6,
        pill_r: 16,
        margin_v: 5,
        margin_h: 30,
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

    if let Ok(txt) = fs::read_to_string(format!("{}/.config/lizard-shell/colors.css", home)) {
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

#[derive(Clone, Debug, PartialEq)]
struct ModProps {
    clock_24h: bool, clock_date: bool, clock_secs: bool,
    vol_pct: bool, app_max_chars: i32,
    bt_label: bool, mic_label: bool, loc_label: bool, night_label: bool,
}
impl Default for ModProps {
    fn default() -> Self {
        Self { clock_24h: true, clock_date: true, clock_secs: false, vol_pct: true, app_max_chars: 24, bt_label: true, mic_label: true, loc_label: false, night_label: false }
    }
}
fn read_mod_props() -> ModProps {
    let mut p = ModProps::default();
    let home = std::env::var("HOME").unwrap_or_default();
    if let Ok(raw) = fs::read_to_string(format!("{}/.cache/lizard-bar-props.conf", home)) {
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let val = v.trim();
                match k.trim() {
                    "clock_24h" => p.clock_24h = val == "true",
                    "clock_date" => p.clock_date = val == "true",
                    "clock_secs" => p.clock_secs = val == "true",
                    "vol_pct" => p.vol_pct = val == "true",
                    "app_max_chars" => if let Ok(n) = val.parse::<i32>() { p.app_max_chars = n.clamp(10, 48); },
                    "bt_label" => p.bt_label = val == "true",
                    "mic_label" => p.mic_label = val == "true",
                    "loc_label" => p.loc_label = val == "true",
                    "night_label" => p.night_label = val == "true",
                    _ => {}
                }
            }
        }
    }
    p
}
fn format_clock_custom(p: &ModProps) -> String {
    let fmt = match (p.clock_date, p.clock_24h, p.clock_secs) {
        (true, true, true) => "%d %b · %H:%M:%S", (true, true, false) => "%d %b · %H:%M",
        (true, false, true) => "%d %b · %I:%M:%S %p", (true, false, false) => "%d %b · %I:%M %p",
        (false, true, true) => "%H:%M:%S", (false, true, false) => "%H:%M",
        (false, false, true) => "%I:%M:%S %p", (false, false, false) => "%I:%M %p",
    };
    Command::new("date").arg(format!("+{}", fmt)).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|_| "00:00".into())
}
fn read_mic_status() -> (i32, bool) {
    if let Ok(out) = Command::new("wpctl").args(["get-volume", "@DEFAULT_AUDIO_SOURCE@"]).output() {
        let s = String::from_utf8_lossy(&out.stdout);
        let pct = s.split_whitespace().nth(1).and_then(|v| v.parse::<f32>().ok()).map(|f| (f * 100.0).round() as i32).unwrap_or(0);
        return (pct, s.contains("[MUTED]"));
    }
    (0, true)
}
fn read_bt_status() -> (bool, String) {
    if let Ok(out) = Command::new("bluetoothctl").arg("show").output() {
        if !String::from_utf8_lossy(&out.stdout).contains("Powered: yes") { return (false, "Off".into()); }
        if let Ok(dev) = Command::new("bluetoothctl").args(["devices", "Connected"]).output() {
            if let Some(line) = String::from_utf8_lossy(&dev.stdout).lines().next() {
                return (true, line.splitn(3, ' ').nth(2).unwrap_or("On").to_string());
            }
        }
        return (true, "On".into());
    }
    (false, "Off".into())
}
fn read_bat_status() -> (i32, bool, bool) {
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for e in entries.flatten() {
            let p = e.path();
            if fs::read_to_string(p.join("type")).map(|t| t.trim() == "Battery").unwrap_or(false) {
                let cap = fs::read_to_string(p.join("capacity")).ok().and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(100);
                let chg = fs::read_to_string(p.join("status")).map(|s| s.trim() == "Charging").unwrap_or(false);
                return (cap, chg, true);
            }
        }
    }
    (100, true, false)
}
fn is_proc_running(name: &str) -> bool {
    Command::new("pgrep").args(["-x", name]).output().map(|o| o.status.success()).unwrap_or(false)
}

fn apply_hex_alpha(hex: &str, app_id: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut pct = 100i32;
    if let Ok(raw) = std::fs::read_to_string(format!("{}/.config/lizard-shell/opacity.conf", home)) {
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == app_id {
                    if let Ok(n) = v.trim().parse::<i32>() {
                        pct = n.clamp(15, 100);
                    }
                }
            }
        }
    }
    if pct >= 100 { return hex.to_string(); }
    let h = hex.trim().trim_start_matches('#');
    if h.len() >= 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return format!("rgba({}, {}, {}, {:.2})", r, g, b, (pct as f64) / 100.0);
        }
    }
    hex.to_string()
}

fn apply_theme_css(provider: &CssProvider, c: &BarCfg) {
    let pill_h = (c.bar_h - (c.bar_pad * 2 + 6).max(18)).clamp(30, 48);
    let pad = 7;
    let bar_pad_x = (((c.bar_h - pill_h) / 2) - 2).max(4);
    let pill_pad_x = ((pill_h as f32 * 0.38).round() as i32).clamp(7, 16);
    let scale_ratio = (c.bar_h as f32 / 41.0).clamp(0.80, 1.35);
    let dyn_font_pt = ((c.bar_font_pt as f32 * scale_ratio).round() as i32).clamp(9, 16);
    let dyn_clock_pt = ((c.clock_pt as f32 * scale_ratio).round() as i32).clamp(10, 18);
    let ws_dot_sz = ((8.0 * scale_ratio).round() as i32).clamp(6, 13);
    let ws_dot_act_w = ((20.0 * scale_ratio).round() as i32).clamp(15, 32);
    let ws_dot_mv = ((pill_h - ws_dot_sz).max(4) / 2).max(2);
    let css = format!(
        "
        * {{ font-family: 'JetBrainsMono Nerd Font', 'DejaVu Sans Mono'; }}
        window.nb-win, window.nb-win.background {{
            background: transparent;
            background-color: transparent;
            background-image: none;
            border: none;
            border-radius: 0px;
            box-shadow: none;
        }}
        .nb-bar {{
            background: transparent;
            background-color: transparent;
            background-image: none;
            color: {text};
            border: none;
            box-shadow: none;
            padding: {pad}px {bar_pad_x}px {pad}px {bar_pad_x}px;
        }}
        .nb-pill, .nb-group-pill, box.nb-pill, box.nb-group-pill,
        .nb-chip, box.nb-chip, .nb-circle-pill, box.nb-circle-pill {{
            background-color: rgba(255, 255, 255, 0.055);
            background-image: none;
            color: #f4f4f6;
            border: none;
            box-shadow: none;
            border-radius: 999px;
            min-height: {pill_h}px; max-height: {pill_h}px;
            padding: 0 {pill_pad_x}px;
            margin: 0 4px;
            overflow: hidden;
            transition: background-color 140ms ease;
        }}
        .nb-pill:hover, .nb-group-pill:hover, .nb-chip:hover, box.nb-chip:hover {{
            background-color: rgba(255, 255, 255, 0.12);
            border: none;
        }}
        .nb-clock-pill {{
            background-color: rgba(255, 255, 255, 0.055);
            border: none;
        }}
        .nb-ring-pill, box.nb-pill.nb-ring-pill, .nb-tray-wrap box.nb-ring-pill {{
            background-color: rgba(255, 255, 255, 0.055);
            min-width: {pill_h}px; max-width: {pill_h}px;
            min-height: {pill_h}px; max-height: {pill_h}px;
            padding: 0;
            margin: 0 4px;
            border-radius: 999px;
        }}
        .nb-ring-pill:hover, box.nb-pill.nb-ring-pill:hover, .nb-tray-wrap box.nb-ring-pill:hover {{
            background-color: rgba(255, 255, 255, 0.12);
        }}
        .nb-pill .nb-pill, .nb-pill .nb-chip,
        .nb-chip .nb-pill, .nb-chip .nb-chip,
        .nb-group-pill .nb-pill, .nb-group-pill .nb-chip {{
            background-color: transparent;
            background-image: none;
            border: none;
            border-radius: 999px;
            padding: 0 7px;
            margin: 0 1px;
        }}
        .nb-tray-wrap, box.nb-tray-wrap,
        .nb-tray-wrap > box.nb-tray-item {{
            background-color: transparent;
            background-image: none;
            border: none;
            box-shadow: none;
            padding: 0;
            margin: 0;
        }}
        .nb-tray-wrap image {{
            margin: 0;
            padding: 0;
        }}
        .nb-pill image, .nb-group-pill image, .nb-chip image {{
            color: {blue};
        }}
        .nb-pill button.nb-task-btn image {{
            -gtk-icon-style: regular;
            color: {text};
        }}
        .nb-win-title, .nb-stat {{ font-size: {dyn_font_pt}px; }}
        .nb-clock {{ font-size: {dyn_clock_pt}px; }}
        button.nb-ws-dot,
        button.nb-ws-dot:focus,
        button.nb-ws-dot:focus-visible,
        button.nb-ws-dot:active {{
            min-width: {ws_dot_sz}px; max-width: {ws_dot_sz}px;
            min-height: {ws_dot_sz}px; max-height: {ws_dot_sz}px;
            margin: {ws_dot_mv}px 3px;
        }}
        button.nb-ws-dot.active {{
            min-width: {ws_dot_act_w}px; max-width: {ws_dot_act_w}px;
        }}
        .nb-clock-pill {{
            background-color: rgba(255, 255, 255, 0.055);
            background-image: none;
            border: none;
            box-shadow: none;
        }}
        .nb-clock, label.nb-clock {{
            color: {text};
        }}
        .nb-circle-pill, .nb-pill.nb-circle-pill, .nb-chip.nb-circle-pill, box.nb-pill.nb-circle-pill, box.nb-chip.nb-circle-pill {{
            min-width: {pill_h}px; max-width: {pill_h}px;
            min-height: {pill_h}px; max-height: {pill_h}px;
            padding: 0;
            margin: 0 2px;
        }}
        .nb-circle-pill > image, .nb-circle-pill image {{
            margin: 0;
            padding: 0;
        }}
        .nb-circle-pill button.nb-icon-btn,
        .nb-circle-pill button.nb-icon-btn:hover,
        .nb-circle-pill button.nb-icon-btn:active,
        .nb-circle-pill button.nb-icon-btn:focus {{
            min-width: {pill_h}px; max-width: {pill_h}px;
            min-height: {pill_h}px; max-height: {pill_h}px;
            padding: 0; margin: 0;
        }}
        .nb-dragging {{
            opacity: 0.45;
        }}
        .nb-drop-hover {{
            box-shadow: inset 0 0 0 1.5px {blue};
        }}
        .nb-zone-hover {{
            background-color: rgba(255, 255, 255, 0.06);
            border-style: dashed;
            border-width: 1.5px;
            border-color: rgba(255, 255, 255, 0.32);
            border-radius: 999px;
            min-height: {pill_h}px; max-height: {pill_h}px;
            padding: 0 6px;
        }}
        .nb-drop-hover {{
            background-color: rgba(255, 255, 255, 0.14);
            border: none;
            border-radius: 10px;
        }}
        button.nb-icon-btn,
        button.nb-icon-btn:hover,
        button.nb-icon-btn:active,
        button.nb-icon-btn:focus,
        button.nb-icon-btn:focus-visible,
        button.nb-task-btn,
        button.nb-task-btn:hover,
        button.nb-task-btn:active,
        button.nb-task-btn:focus,
        button.nb-task-btn:focus-visible {{
            min-width: 22px; max-width: 22px;
            min-height: 22px; max-height: 22px;
            background: transparent;
            background-color: transparent;
            background-image: none;
            border: none;
            box-shadow: none;
            outline: none;
            padding: 0; margin: 0 1px;
            color: {text};
        }}
        .nb-task-dot.active, .dock-app-dot.active {{ background-color: {blue}; }}
        .dock-app-dot.open {{ background-color: {text}; }}
        button.nb-ws-dot {{ background-color: alpha({text}, 0.28); }}
        button.nb-ws-dot:hover {{ background-color: {text}; }}
        button.nb-ws-dot.active {{ background-color: {blue}; }}
        button.nb-ws-dot.urgent {{ background-color: {red}; }}
        button.nb-ws-pill,
        button.nb-ws-pill:focus,
        button.nb-ws-pill:focus-visible,
        button.nb-ws-pill:active {{
            min-width: 6px; max-width: 6px;
            min-height: 6px; max-height: 6px;
            padding: 0; margin: 0 3px;
            border-radius: 10px;
            background-color: alpha({text}, 0.28);
            background-image: none;
            border: none;
            box-shadow: none;
            outline: none;
            transition: all 160ms cubic-bezier(0.22, 1, 0.36, 1);
        }}
        button.nb-ws-pill:hover {{
            background-color: {text};
        }}
        button.nb-ws-pill.occupied {{
            min-width: 7px; max-width: 7px;
            min-height: 7px; max-height: 7px;
            background-color: {text};
        }}
        button.nb-ws-pill.secondary-active {{
            min-width: 14px; max-width: 14px;
            min-height: 7px; max-height: 7px;
            background-color: {surface_hi};
            border: 1.5px solid {blue};
        }}
        button.nb-ws-pill.focused {{
            min-width: 18px; max-width: 18px;
            min-height: 7px; max-height: 7px;
            background-color: {blue};
        }}
        button.nb-ws-pill.urgent {{
            min-width: 8px; max-width: 8px;
            min-height: 8px; max-height: 8px;
            background-color: {red};
        }}
        .nb-ws-sep {{
            min-width: 1px; max-width: 1px;
            min-height: 10px; max-height: 10px;
            margin: 0 4px;
            background-color: {border};
        }}
        window.nb-window, window.nb-window * {{ font-family: '{font_family}', 'JetBrainsMono Nerd Font', monospace; }}
        .nb-stat, .nb-win-title, label.nb-stat, label.nb-win-title {{ color: {text}; font-size: {bar_font_pt}pt; font-weight: 500; font-variant-numeric: tabular-nums; letter-spacing: 0.2px; }}
        .nb-clock, label.nb-clock {{ color: {text}; font-size: {clock_pt}pt; font-weight: 600; font-variant-numeric: tabular-nums; letter-spacing: 0.3px; }}
        button.nb-icon-btn image, button.nb-task-btn image {{ -gtk-icon-size: {task_icon_sz}px; }}
        .nb-viz-dots {{ color: {blue}; }}
        .dock-stadium {{
            background-color: {base};
            color: {text};
            border: 2px solid {border};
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

        popover.tray-pop, .tray-pop,
        popover.bar-ctx-pop, .bar-ctx-pop {{
            background: transparent;
            background-color: transparent;
            background-image: none;
            border: none;
            box-shadow: none;
            padding: 0;
            margin: 0;
        }}
        popover.tray-pop *, .tray-pop *,
        popover.bar-ctx-pop *, .bar-ctx-pop * {{
            font-family: system-ui, -apple-system, 'Inter', 'Cantarell', 'Noto Sans', sans-serif;
        }}
        popover.tray-pop > contents, .tray-pop > contents {{
            background-color: rgba(24, 24, 27, 0.94);
            background-image: none;
            color: #f4f4f6;
            border: 1px solid rgba(255, 255, 255, 0.07);
            border-radius: 18px;
            box-shadow: 0 8px 20px rgba(0, 0, 0, 0.48);
            padding: 5px;
            min-width: 152px;
        }}
        popover.bar-ctx-pop > contents, .bar-ctx-pop > contents {{
            background-color: rgba(24, 24, 27, 0.94);
            background-image: none;
            color: #f4f4f6;
            border: 1px solid rgba(255, 255, 255, 0.07);
            border-radius: 18px;
            box-shadow: 0 8px 20px rgba(0, 0, 0, 0.48);
            padding: 6px;
            min-width: 172px;
        }}
        .tray-pop arrow, .bar-ctx-pop arrow {{
            background: transparent;
            border: none;
            min-width: 0;
            min-height: 0;
        }}
        .tray-pop .tray-group-card,
        .bar-ctx-pop .tray-group-card,
        .bar-mod-card {{
            background: transparent;
            border: none;
            box-shadow: none;
            padding: 0;
            margin: 0;
        }}
        .tray-pop separator, .bar-ctx-pop separator {{
            background-color: rgba(255, 255, 255, 0.07);
            min-height: 1px;
            margin: 3px 6px;
        }}
        .tray-pop > contents > box > label,
        .tray-pop label.tray-title {{
            color: rgba(244, 244, 246, 0.45);
            font-size: 9.5px;
            font-weight: 700;
            letter-spacing: 0.4px;
            padding: 2px 9px 4px 9px;
            margin-bottom: 2px;
            border-bottom: 1px solid rgba(255, 255, 255, 0.07);
        }}
        .tray-pop button {{
            background-color: transparent;
            background-image: none;
            color: #f4f4f6;
            border: none;
            box-shadow: none;
            border-radius: 999px;
            padding: 0 10px;
            margin: 1px 0;
            min-height: 23px;
            max-height: 23px;
            font-size: 11px;
            font-weight: 500;
            transition: background-color 120ms ease;
        }}
        .tray-pop button label {{
            color: inherit;
            font-size: 11px;
            font-weight: 500;
            padding: 0;
            margin: 0;
            border: none;
        }}
        .tray-pop button:hover {{
            background-color: rgba(255, 255, 255, 0.09);
        }}
        .bar-ctx-hdr {{
            color: rgba(244, 244, 246, 0.45);
            font-size: 9px;
            font-weight: 700;
            letter-spacing: 0.7px;
            padding: 1px 8px 3px 8px;
            border-bottom: none;
        }}
        .bar-mod-row {{
            background-color: rgba(255, 255, 255, 0.045);
            border-radius: 999px;
            padding: 2px 5px 2px 10px;
            margin: 1.5px 0;
            min-height: 22px;
            transition: background-color 120ms ease;
        }}
        .bar-mod-row:hover {{
            background-color: rgba(255, 255, 255, 0.10);
        }}
        .bar-ctx-pop label {{
            font-size: 10.5px;
            font-weight: 500;
            color: #f4f4f6;
            margin-right: 6px;
        }}
        .bar-ctx-pop scrolledwindow, .bar-ctx-pop viewport {{
            background: transparent;
            border: none;
        }}
        .bar-ctx-pop scrollbar {{
            opacity: 0.45;
            min-width: 3px;
        }}
        /* Deterministic macOS Pill Toggle */
        .mac-sw-track {{
            min-width: 26px; max-width: 26px;
            min-height: 15px; max-height: 15px;
            border-radius: 999px;
            background-color: rgba(120, 120, 128, 0.36);
            padding: 1.5px;
            transition: background-color 150ms ease;
        }}
        .mac-sw-track.on {{
            background-color: #34c759;
        }}
        .mac-sw-knob {{
            min-width: 12px; max-width: 12px;
            min-height: 12px; max-height: 12px;
            border-radius: 999px;
            background-color: #ffffff;
            box-shadow: 0 1px 2px rgba(0, 0, 0, 0.35);
        }}

        /* Mini macOS Pill Toggle Switch */
        .bar-ctx-pop switch.tray-sw {{
            min-width: 26px; max-width: 26px;
            min-height: 15px; max-height: 15px;
            border-radius: 999px;
            background-color: rgba(120, 120, 128, 0.36);
            background-image: none;
            border: none;
            box-shadow: none;
            padding: 1.5px;
            transition: background-color 160ms cubic-bezier(0.22, 1, 0.36, 1);
        }}
        .bar-ctx-pop switch.tray-sw:checked {{
            background-color: #34c759;
        }}
        .bar-ctx-pop switch.tray-sw > slider {{
            min-width: 12px; max-width: 12px;
            min-height: 12px; max-height: 12px;
            border-radius: 999px;
            background-color: #ffffff;
            background-image: none;
            border: none;
            box-shadow: 0 1px 2px rgba(0, 0, 0, 0.35);
            margin: 0;
            padding: 0;
        }}
        .bar-ctx-pop .tray-menu-btn, .bar-act-btn {{
            background-color: rgba(255, 255, 255, 0.075);
            background-image: none;
            color: #f4f4f6;
            border: none;
            box-shadow: none;
            border-radius: 999px;
            padding: 2px 8px;
            margin-top: 3px;
            min-height: 22px;
            font-size: 10.5px;
            font-weight: 600;
            transition: background-color 120ms ease;
        }}
        .bar-ctx-pop .tray-menu-btn:hover, .bar-act-btn:hover {{
            background-color: rgba(255, 255, 255, 0.14);
        }}
        .island-app-badge {{ background-color: {surface}; border: 1.5px solid {border}; border-radius: 10px; min-width: 34px; max-width: 34px; min-height: 34px; max-height: 34px; padding: 0; margin: 2px 0; }}
        button.island-btn,
        button.island-btn:focus,
        button.island-btn:focus-visible,
        button.island-btn:active {{
            background-color: {surface};
            color: {text};
            border: 1.5px solid {border};
            border-radius: 10px;
            min-width: 34px; max-width: 34px;
            min-height: 34px; max-height: 34px;
            padding: 0; margin: 2px 0;
            box-shadow: none; background-image: none; outline: none;
            transition: all 150ms cubic-bezier(0.22, 1, 0.36, 1);
        }}
        button.island-btn:hover {{ background-color: {surface_hi}; border-color: {blue}; color: {blue}; }}
        window.nb-win .nb-bar,
        window.nb-win .nb-pill, window.nb-win .nb-group-pill, window.nb-win .nb-chip,
        window.nb-win .nb-circle-pill, window.nb-win .nb-ring-pill,
        window.nb-win box.nb-pill, window.nb-win box.nb-group-pill, window.nb-win box.nb-chip,
        window.nb-win button.nb-icon-btn {{
            border: none;
            box-shadow: none;
            border-radius: 999px;
        }}
        window.nb-win .nb-bar {{
            border-radius: 999px;
        }}
        button.island-btn.island-close:hover {{ background-color: {red}; border-color: {red}; color: {base}; }}
        ",
        base = apply_hex_alpha(&c.base, "lizard-bar"),
        surface = "rgba(255, 255, 255, 0.055)".to_string(),
        surface_hi = "rgba(255, 255, 255, 0.11)".to_string(),
        border = c.border,
        text = c.text,
        
        blue = c.blue,
        red = c.red,
        
        pill_h = pill_h,
        bar_pad_x = bar_pad_x,
        pill_pad_x = pill_pad_x,
        dyn_font_pt = dyn_font_pt,
        dyn_clock_pt = dyn_clock_pt,
        ws_dot_sz = ws_dot_sz,
        ws_dot_act_w = ws_dot_act_w,
        ws_dot_mv = ws_dot_mv,
        
        font_family = c.font_family,
        bar_font_pt = c.bar_font_pt,
        clock_pt = c.clock_pt,
        task_icon_sz = c.task_icon_sz,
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
    let pin_path = format!("{}/.config/lizard-menu/pinned.txt", home);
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
struct WsInfo {
    id: u64,
    idx: u8,
    name: String,
    output: String,
    active: bool,
    focused: bool,
    urgent: bool,
    win_count: usize,
}

#[derive(Clone, PartialEq)]
struct WinInfo { id: u64, ws_id: u64, title: String, app_id: String, focused: bool, fullscreen: bool, win_w: f64, win_h: f64 }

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
                let id = item.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let idx = item.get("idx").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let output = item.get("output").and_then(|v| v.as_str()).unwrap_or("default").to_string();
                let active = item.get("is_active").and_then(|v| v.as_bool()).unwrap_or(false);
                let focused = item.get("is_focused").and_then(|v| v.as_bool()).unwrap_or(false);
                let urgent = item.get("is_urgent").and_then(|v| v.as_bool()).unwrap_or(false);
                if idx > 0 {
                    workspaces.push(WsInfo { id, idx, name, output, active, focused, urgent, win_count: 0 });
                }
            }
        }
    }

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
                if id > 0 && app_id != "waypaper" { windows.push(WinInfo { ws_id: item.get("workspace_id").and_then(|v| v.as_u64()).unwrap_or(0), id, title, app_id, focused, fullscreen, win_w, win_h }); }
            }
        }
    }
    windows.sort_by_key(|w| w.id);
    if let Some(ok) = niri_socket_req(r#""Windows""#) {
        if let Some(arr) = ok.get("Windows").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(ws_id) = item.get("workspace_id").and_then(|v| v.as_u64()) {
                    if let Some(ws) = workspaces.iter_mut().find(|w| w.id == ws_id) {
                        ws.win_count += 1;
                    }
                }
            }
        }
    }
    workspaces.sort_by(|a, b| a.output.cmp(&b.output).then_with(|| a.idx.cmp(&b.idx)));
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
    img.set_pixel_size(size); img.set_size_request(size, size); img.set_halign(Align::Center);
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

#[derive(Clone)]
enum ExtDevItem {
    Usb { label: String, blk_dev: String, part_dev: String, mounted: bool },
    Bt { name: String, mac: String },
}

fn list_detailed_devices() -> Vec<ExtDevItem> {
    let mut list = Vec::new();
    let mounts_txt = fs::read_to_string("/proc/mounts").unwrap_or_default();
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
            let label = resolve_block_label(&name, &clean_model);
            let mut part_name = name.clone();
            if let Ok(sub) = fs::read_dir(e.path()) {
                for se in sub.flatten() {
                    let sname = se.file_name().to_string_lossy().to_string();
                    if sname.starts_with(&name) && sname.len() > name.len() {
                        part_name = sname;
                        break;
                    }
                }
            }
            let blk_dev = format!("/dev/{}", name);
            let part_dev = format!("/dev/{}", part_name);
            let mounted = mounts_txt.lines().any(|l| l.starts_with(&format!("{} ", part_dev)) || l.starts_with(&format!("{} ", blk_dev)));
            list.push(ExtDevItem::Usb { label, blk_dev, part_dev, mounted });
        }
    }
    if let Ok(out) = Command::new("bluetoothctl").args(["devices", "Connected"]).stderr(Stdio::null()).output() {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let parts: Vec<&str> = line.splitn(3, ' ').collect();
            if parts.len() == 3 && parts[0] == "Device" {
                let mac = parts[1].trim().to_string();
                let bname: String = parts[2].split_whitespace().collect::<Vec<_>>().join(" ");
                if !mac.is_empty() && !bname.is_empty() {
                    list.push(ExtDevItem::Bt { name: bname, mac });
                }
            }
        }
    }
    list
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


fn wrap_center(img: &GtkImage) -> gtk4::CenterBox {
    img.set_hexpand(false);
    img.set_vexpand(false);
    img.set_halign(Align::Center);
    img.set_valign(Align::Center);
    let cb = gtk4::CenterBox::new();
    cb.set_hexpand(true);
    cb.set_vexpand(true);
    cb.set_center_widget(Some(img));
    cb
}

fn make_svg_icon(svg_body: &str, color: &str, size: i32) -> GtkImage {
    let ns = concat!("http://", "www.w3.org/2000/svg");
    let hi_s = (size * 3).max(24);
    let svg = format!(
        r#"<svg xmlns="{ns}" width="{s}" height="{s}" viewBox="0 0 16 16" fill="none" stroke="{c}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#,
        ns = ns,
        s = hi_s,
        c = color,
        body = svg_body
    );
    let stream = gtk4::gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(svg.into_bytes()));
    if let Ok(pb) = gtk4::gdk_pixbuf::Pixbuf::from_stream(&stream, gtk4::gio::Cancellable::NONE) {
        let tex = gtk4::gdk::Texture::for_pixbuf(&pb);
        let img = GtkImage::from_paintable(Some(&tex));
        img.set_pixel_size(size); img.set_size_request(size, size); img.set_halign(Align::Center);
        img.set_valign(Align::Center);
        return img;
    }
    let fallback = GtkImage::from_icon_name("utilities-system-monitor-symbolic");
    fallback.set_pixel_size(size);
    fallback
}

const ONEUI_APPS_SVG: &str = r#"<rect x="2.2" y="2.2" width="4.6" height="4.6" rx="1.8"/><rect x="9.2" y="2.2" width="4.6" height="4.6" rx="1.8"/><rect x="2.2" y="9.2" width="4.6" height="4.6" rx="1.8"/><rect x="9.2" y="9.2" width="4.6" height="4.6" rx="1.8"/>"#;
const CPU_SVG: &str = r#"<rect x="3.5" y="3.5" width="9" height="9" rx="3"/><circle cx="8" cy="8" r="1.6"/><line x1="6" y1="1.5" x2="6" y2="3.5"/><line x1="10" y1="1.5" x2="10" y2="3.5"/><line x1="6" y1="12.5" x2="6" y2="14.5"/><line x1="10" y1="12.5" x2="10" y2="14.5"/><line x1="1.5" y1="6" x2="3.5" y2="6"/><line x1="1.5" y1="10" x2="3.5" y2="10"/><line x1="12.5" y1="6" x2="14.5" y2="6"/><line x1="12.5" y1="10" x2="14.5" y2="10"/>"#;
const RAM_SVG: &str = r#"<rect x="2" y="4" width="12" height="7" rx="2.5"/><line x1="5.2" y1="6.3" x2="5.2" y2="8.7"/><line x1="8" y1="6.3" x2="8" y2="8.7"/><line x1="10.8" y1="6.3" x2="10.8" y2="8.7"/><line x1="4.5" y1="11" x2="4.5" y2="13"/><line x1="8" y1="11" x2="8" y2="13"/><line x1="11.5" y1="11" x2="11.5" y2="13"/>"#;
const VOL_SVG: &str = r#"<path d="M3 5.5h2.4L9 2.2v11.6L5.4 10.5H3a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1z"/><path d="M11.4 5.5a3.5 3.5 0 0 1 0 5"/><path d="M13.4 3.5a6.2 6.2 0 0 1 0 9"/>"#;
#[allow(dead_code)]
const MUTE_SVG: &str = r#"<path d="M4 5.5h2.4L10 2.2v11.6L6.4 10.5H4a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1z"/><line x1="2.6" y1="2.6" x2="13.4" y2="13.4"/>"#;
const MIC_SVG: &str = r#"<rect x="6" y="1.8" width="4" height="7.2" rx="2"/><path d="M3.5 7.5a4.5 4.5 0 0 0 9 0"/><line x1="8" y1="12" x2="8" y2="14.4"/><line x1="5.5" y1="14.4" x2="10.5" y2="14.4"/>"#;
const MIC_MUTE_SVG: &str = r#"<rect x="6" y="2.2" width="4" height="7" rx="2"/><line x1="8" y1="11.5" x2="8" y2="14.2"/><line x1="5.6" y1="14.2" x2="10.4" y2="14.2"/><line x1="2.8" y1="2.8" x2="13.2" y2="13.2"/>"#;
const BT_SVG: &str = r#"<polyline points="5,4.8 11,11.2 8,14.2 8,1.8 11,4.8 5,11.2"/>"#;
const NIGHT_SVG: &str = r#"<path d="M12.5 10.2A5 5 0 0 1 5.8 3.5a5 5 0 1 0 6.7 6.7z"/>"#;
const BAT_SVG: &str = r#"<rect x="1.8" y="4.4" width="10.8" height="7.2" rx="2.2"/><line x1="14.2" y1="6.8" x2="14.2" y2="9.2"/><rect x="3.8" y="6.4" width="5.4" height="3.2" rx="1"/>"#;
const AC_SVG: &str = r#"<line x1="6" y1="2" x2="6" y2="5.2"/><line x1="10" y1="2" x2="10" y2="5.2"/><rect x="4" y="5.2" width="8" height="5.5" rx="2.5"/><line x1="8" y1="10.7" x2="8" y2="14.2"/>"#;
const LOC_SVG: &str = r#"<circle cx="8" cy="8" r="5.5"/><circle cx="8" cy="8" r="1.8"/><line x1="8" y1="1.2" x2="8" y2="3.2"/><line x1="8" y1="12.8" x2="8" y2="14.8"/><line x1="1.2" y1="8" x2="3.2" y2="8"/><line x1="12.8" y1="8" x2="14.8" y2="8"/>"#;
const CC_SVG: &str = r#"<line x1="2.5" y1="5.2" x2="13.5" y2="5.2"/><circle cx="5.8" cy="5.2" r="1.8"/><line x1="2.5" y1="10.8" x2="13.5" y2="10.8"/><circle cx="10.2" cy="10.8" r="1.8"/>"#;
const DND_SVG: &str = r#"<circle cx="8" cy="8" r="5.8"/><line x1="5" y1="8" x2="11" y2="8"/>"#;
const USB_SVG: &str = r#"<rect x="4" y="5.2" width="8" height="8.4" rx="2.2"/><rect x="5.6" y="2.2" width="4.8" height="3" rx="0.8"/>"#;
const IME_SVG: &str = r#"<circle cx="8" cy="8" r="5.8"/><ellipse cx="8" cy="8" rx="2.5" ry="5.8"/><line x1="2.2" y1="8" x2="13.8" y2="8"/>"#;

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
        win.set_namespace("lizard-bar");
        win.set_keyboard_mode(KeyboardMode::None);

        // ================= MODE 0 & 1: FULL BAR =================
        let bar_box = CenterBox::new();
        bar_box.add_css_class("nb-bar");
        bar_box.set_valign(Align::Center);
        bar_box.set_hexpand(true);

        let left_box = GtkBox::new(Orientation::Horizontal, 3);
        left_box.set_valign(Align::Center);
        left_box.set_halign(Align::Start);
        left_box.set_hexpand(false);
        let center_pill = GtkBox::new(Orientation::Horizontal, 6);
        center_pill.add_css_class("nb-pill");
        center_pill.set_valign(Align::Center);
        let center_title = Label::new(Some("Desktop"));
        center_title.add_css_class("nb-win-title");
        center_title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        center_title.set_max_width_chars(24);
        center_title.set_hexpand(false);
        center_pill.append(&center_title);

        let right_box = GtkBox::new(Orientation::Horizontal, 3);
        right_box.set_valign(Align::Center);
        right_box.set_halign(Align::End);
        right_box.set_hexpand(false);

        let launcher_pill = GtkBox::new(Orientation::Horizontal, 0);
        launcher_pill.add_css_class("nb-pill");
        launcher_pill.add_css_class("nb-circle-pill");
        launcher_pill.set_valign(Align::Center);

        let ws_pill = GtkBox::new(Orientation::Horizontal, 0);
        ws_pill.add_css_class("nb-group-pill");
        ws_pill.set_valign(Align::Center);

        let btn_launcher = Button::new();
        btn_launcher.add_css_class("nb-icon-btn");
        btn_launcher.set_can_focus(false);
        btn_launcher.set_valign(Align::Center);
        btn_launcher.set_halign(Align::Center);
        btn_launcher.set_tooltip_text(Some("Applications (Super)"));
        let launcher_c = GtkBox::new(Orientation::Horizontal, 0);
        launcher_c.set_hexpand(true); launcher_c.set_vexpand(true);
        launcher_c.set_halign(Align::Center); launcher_c.set_valign(Align::Center);
        let launcher_ico = make_svg_icon(ONEUI_APPS_SVG, &init_cfg.blue, 15);
        launcher_c.append(&launcher_ico);
        btn_launcher.set_child(Some(&launcher_c));
        btn_launcher.set_focus_on_click(false);
        btn_launcher.connect_clicked(|_| {
            spawn_bg("bash", &["-c", "if pgrep -x lizard-menu >/dev/null; then pkill -x lizard-menu; else lizard-menu & fi"]);
        });
        launcher_pill.append(&btn_launcher);

        let ws_box = GtkBox::new(Orientation::Horizontal, 0);
        ws_box.add_css_class("nb-ws-box");
        let ws_scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
        ws_scroll.connect_scroll(|_, _, dy| {
            if dy < 0.0 { niri_action(&["focus-workspace-up"]); }
            else if dy > 0.0 { niri_action(&["focus-workspace-down"]); }
            glib::Propagation::Stop
        });
        ws_box.add_controller(ws_scroll);
        ws_pill.append(&ws_box);
        left_box.append(&launcher_pill);
        left_box.append(&ws_pill);

        let task_pill = GtkBox::new(Orientation::Horizontal, 2);
        task_pill.add_css_class("nb-group-pill");
        task_pill.set_valign(Align::Center);
        left_box.append(&task_pill);

        let _make_stat_pill = |icons: &[&str], show_ico: bool, init_txt: &str| -> (GtkBox, GtkImage, Label) {
            let p = GtkBox::new(Orientation::Horizontal, 6);
            p.add_css_class("nb-chip");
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

        let make_radial_pill = || -> (GtkBox, gtk4::DrawingArea) {
            let pill = GtkBox::new(Orientation::Horizontal, 0);
            pill.add_css_class("nb-pill");
            pill.add_css_class("nb-ring-pill");
            pill.set_valign(Align::Center);
            pill.set_halign(Align::Center);
            let da = gtk4::DrawingArea::new();
            da.set_hexpand(true);
            da.set_vexpand(true);
            da.set_halign(Align::Fill);
            da.set_valign(Align::Fill);
            pill.append(&da);
            (pill, da)
        };

        let draw_radial = |cr: &gtk4::cairo::Context, w: i32, h: i32, frac: f64, col: (f64, f64, f64), muted_or_off: bool, slash: bool| {
            cr.set_antialias(gtk4::cairo::Antialias::Best);
            cr.set_line_cap(gtk4::cairo::LineCap::Round);
            let cx = w as f64 * 0.5;
            let cy = h as f64 * 0.5;
            let pi = std::f64::consts::PI;
            let rad = 6.8;

            cr.new_sub_path();
            cr.arc(cx, cy, rad, 0.0, 2.0 * pi);
            cr.set_source_rgba(1.0, 1.0, 1.0, if muted_or_off { 0.10 } else { 0.16 });
            cr.set_line_width(2.0);
            let _ = cr.stroke();

            if muted_or_off {
                cr.new_sub_path();
                cr.arc(cx, cy, 1.8, 0.0, 2.0 * pi);
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
                let _ = cr.fill();
                if slash {
                    cr.new_sub_path();
                    cr.move_to(cx - 4.4, cy - 4.4);
                    cr.line_to(cx + 4.4, cy + 4.4);
                    cr.set_source_rgba(0.97, 0.44, 0.44, 0.92);
                    cr.set_line_width(1.6);
                    let _ = cr.stroke();
                }
            } else {
                let a0 = -0.5 * pi;
                let a1 = a0 + frac.clamp(0.05, 1.0) * 2.0 * pi;
                cr.new_sub_path();
                cr.arc(cx, cy, rad, a0, a1);
                cr.set_source_rgba(col.0, col.1, col.2, 0.96);
                cr.set_line_width(2.0);
                let _ = cr.stroke();

                cr.new_sub_path();
                cr.arc(cx, cy, 1.8, 0.0, 2.0 * pi);
                cr.set_source_rgba(col.0, col.1, col.2, 0.80);
                let _ = cr.fill();
            }
        };

        let net_rings_state: Rc<RefCell<(f64, f64, bool)>> = Rc::new(RefCell::new((0.0, 0.0, false)));
        let (dn_pill, dn_ring) = make_radial_pill();
        let (up_pill, up_ring) = make_radial_pill();
        {
            let st = net_rings_state.clone();
            dn_ring.set_draw_func(move |_, cr, w, h| {
                let (dn_bps, _, online) = *st.borrow();
                let frac = if dn_bps <= 256.0 { 0.05 } else { ((dn_bps.log10() - 2.4) / 4.6).clamp(0.10, 1.0) };
                draw_radial(cr, w, h, frac, (0.22, 0.74, 0.97), !online, false);
            });
        }
        {
            let st = net_rings_state.clone();
            up_ring.set_draw_func(move |_, cr, w, h| {
                let (_, up_bps, online) = *st.borrow();
                let frac = if up_bps <= 256.0 { 0.05 } else { ((up_bps.log10() - 2.4) / 4.6).clamp(0.10, 1.0) };
                draw_radial(cr, w, h, frac, (0.98, 0.58, 0.24), !online, false);
            });
        }

        let vol_tri_state: Rc<RefCell<(u32, bool)>> = Rc::new(RefCell::new((50, false)));
        let (vol_pill, vol_da) = make_radial_pill();
        let vol_ico = make_svg_icon(VOL_SVG, "#f4f4f6", 14);
        {
            let st = vol_tri_state.clone();
            vol_da.set_draw_func(move |_, cr, w, h| {
                let (vol, muted) = *st.borrow();
                draw_radial(cr, w, h, (vol as f64 / 100.0).max(0.05), (0.30, 0.88, 0.64), muted, true);
            });
        }
        {
            let vst_c = vol_tri_state.clone();
            let vda_c = vol_da.clone();
            let vp_c = vol_pill.clone();
            let gc = GestureClick::new();
            gc.set_button(1);
            gc.connect_pressed(move |_, _, _, _| {
                let _ = std::process::Command::new("wpctl")
                    .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
                    .spawn();
                let (vol, new_muted) = {
                    let mut st = vst_c.borrow_mut();
                    st.1 = !st.1;
                    (st.0, st.1)
                };
                vda_c.queue_draw();
                vp_c.set_tooltip_text(Some(&if new_muted {
                    "Volume: Muted (Click to unmute)".to_string()
                } else {
                    format!("Volume: {}%", vol)
                }));
            });
            vol_pill.add_controller(gc);
        }

        let vol_scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
        vol_scroll.connect_scroll(|_, _, dy| {
            if dy < 0.0 { spawn_bg("wpctl", &["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "5%+"]); }
            else if dy > 0.0 { spawn_bg("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", "5%-"]); }
            glib::Propagation::Stop
        });
        vol_pill.add_controller(vol_scroll);

        let cpu_pct_state: Rc<RefCell<f64>> = Rc::new(RefCell::new(0.0));
        let mem_pct_state: Rc<RefCell<f64>> = Rc::new(RefCell::new(0.0));
        let (cpu_pill, cpu_da) = make_radial_pill();
        let (mem_pill, mem_da) = make_radial_pill();
        let cpu_ico = make_svg_icon(CPU_SVG, "#f4f4f6", 15);
        let mem_ico = make_svg_icon(CPU_SVG, "#f4f4f6", 15);
        {
            let st = cpu_pct_state.clone();
            cpu_da.set_draw_func(move |_, cr, w, h| {
                draw_radial(cr, w, h, (*st.borrow() / 100.0).max(0.04), (0.24, 0.86, 0.94), false, false);
            });
        }
        {
            let st = mem_pct_state.clone();
            mem_da.set_draw_func(move |_, cr, w, h| {
                draw_radial(cr, w, h, (*st.borrow() / 100.0).max(0.04), (0.76, 0.54, 0.98), false, false);
            });
        }
        {
            let cp = cpu_pill.clone();
            let cs = cpu_pct_state.clone();
            let gc = GestureClick::new();
            gc.connect_pressed(move |_, _, _, _| {
                let pct = *cs.borrow();
                let load = std::fs::read_to_string("/proc/loadavg").ok()
                    .and_then(|s| {
                        let p: Vec<&str> = s.split_whitespace().take(3).collect();
                        if p.len() == 3 { Some(p.join(" ")) } else { None }
                    })
                    .unwrap_or_else(|| "N/A".to_string());
                let pop = gtk4::Popover::new();
                pop.set_parent(&cp);
                pop.add_css_class("bar-ctx-pop");
                let bv = GtkBox::new(Orientation::Vertical, 4);
                bv.set_margin_top(6); bv.set_margin_bottom(6); bv.set_margin_start(10); bv.set_margin_end(10);
                let l1 = Label::new(Some(&format!("CPU Load: {:.0}%", pct)));
                l1.set_halign(Align::Start);
                let l2 = Label::new(Some(&format!("Avg: {}", load)));
                l2.set_halign(Align::Start);
                bv.append(&l1); bv.append(&l2);
                pop.set_child(Some(&bv));
                pop.popup();
            });
            cpu_pill.add_controller(gc);
        }
        {
            let mp = mem_pill.clone();
            let ms = mem_pct_state.clone();
            let gc = GestureClick::new();
            gc.connect_pressed(move |_, _, _, _| {
                let pct = *ms.borrow();
                let (used_gb, tot_gb) = std::fs::read_to_string("/proc/meminfo").ok().map(|raw| {
                    let (mut tk, mut ak) = (0.0f64, 0.0f64);
                    for line in raw.lines() {
                        if let Some(r) = line.strip_prefix("MemTotal:") { tk = r.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0.0); }
                        else if let Some(r) = line.strip_prefix("MemAvailable:") { ak = r.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0.0); }
                    }
                    ((tk - ak).max(0.0) / 1048576.0, tk / 1048576.0)
                }).unwrap_or((0.0, 0.0));
                let pop = gtk4::Popover::new();
                pop.set_parent(&mp);
                pop.add_css_class("tray-pop");
                let bv = GtkBox::new(Orientation::Vertical, 4);
                bv.set_margin_top(6); bv.set_margin_bottom(6); bv.set_margin_start(10); bv.set_margin_end(10);
                let l1 = Label::new(Some(&format!("RAM Usage: {:.0}%", pct)));
                l1.set_halign(Align::Start);
                let l2 = Label::new(Some(&format!("Used: {:.1} / {:.1} GB", used_gb, tot_gb)));
                l2.set_halign(Align::Start);
                bv.append(&l1); bv.append(&l2);
                pop.set_child(Some(&bv));
                pop.popup();
            });
            mem_pill.add_controller(gc);
        }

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

        right_box.append(&dn_pill);
        right_box.append(&up_pill);
        right_box.append(&vol_pill);
        right_box.append(&cpu_pill);
        right_box.append(&mem_pill);
        right_box.append(&music_pill);

        let clock_pill = GtkBox::new(Orientation::Horizontal, 0);
        clock_pill.add_css_class("nb-pill");
        clock_pill.add_css_class("nb-clock-pill");
        clock_pill.set_valign(Align::Center);

        let clock_lbl = Label::new(Some(&format_clock()));
        clock_lbl.add_css_class("nb-clock");
        clock_lbl.set_valign(Align::Center);
        clock_pill.append(&clock_lbl);

        let ime_pill = GtkBox::new(Orientation::Horizontal, 0);
        ime_pill.add_css_class("nb-chip");
        ime_pill.add_css_class("nb-circle-pill");
        ime_pill.set_valign(Align::Center);
        let ime_ico = make_svg_icon(IME_SVG, &init_cfg.text, 14);
        ime_ico.set_hexpand(true); ime_ico.set_vexpand(true);
        ime_ico.set_halign(Align::Center); ime_ico.set_valign(Align::Center);
        ime_ico.set_opacity(0.55);
        ime_pill.set_tooltip_text(Some("Input Method: English (Click to toggle)"));
        ime_pill.append(&wrap_center(&ime_ico));
        {
            let p_c = ime_pill.clone();
            let i_c = ime_ico.clone();
            let gc = GestureClick::new();
            gc.connect_pressed(move |_, _, _, _| {
                let f = format!("{}/.cache/lizard-ime.conf", std::env::var("HOME").unwrap_or_default());
                let raw = fs::read_to_string(&f).unwrap_or_default();
                let mut act = false;
                let mut lay = "si-helakuru-phonetic".to_string();
                for line in raw.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        if k.trim() == "active" { act = v.trim() == "true"; }
                        else if k.trim() == "layout" && !v.trim().is_empty() { lay = v.trim().to_string(); }
                    }
                }
                act = !act;
                let _ = fs::write(&f, format!("active={}
layout={}
", act, lay));
                spawn_bg("pkill", &["-USR1", "-x", "lizard-ime"]);
                let cfg_now = read_bar_cfg();
                let code = lay.split('-').next().unwrap_or("IM").to_uppercase();
                let msg = if act { format!("Switched to {} ({})", lay, code) } else { "Switched to English (EN)".to_string() };
                spawn_bg("notify-send", &["-a", "Input Method", "-i", "input-keyboard-symbolic", "-t", "1800", "Input Method", &msg]);
                if act {
                    p_c.add_css_class("nb-clock-pill");
                    if let Some(p) = make_svg_icon(IME_SVG, &cfg_now.blue, 14).paintable() { i_c.set_paintable(Some(&p)); }
                    i_c.set_opacity(1.0);
                    p_c.set_tooltip_text(Some(&format!("Input Method: {} (Active)", code)));
                } else {
                    p_c.remove_css_class("nb-clock-pill");
                    if let Some(p) = make_svg_icon(IME_SVG, &cfg_now.text, 14).paintable() { i_c.set_paintable(Some(&p)); }
                    i_c.set_opacity(0.55);
                    p_c.set_tooltip_text(Some("Input Method: English (Click to toggle)"));
                }
            });
            ime_pill.add_controller(gc);
        }

        let cc_pill = GtkBox::new(Orientation::Horizontal, 0);
        cc_pill.add_css_class("nb-pill");
        cc_pill.add_css_class("nb-circle-pill");
        cc_pill.set_valign(Align::Center);

        let btn_cc = Button::new(); btn_cc.add_css_class("nb-icon-btn"); btn_cc.set_can_focus(false); btn_cc.set_halign(Align::Center); btn_cc.set_valign(Align::Center); btn_cc.set_tooltip_text(Some("Control Center"));
        let cc_c = GtkBox::new(Orientation::Horizontal, 0); cc_c.set_hexpand(true); cc_c.set_vexpand(true); cc_c.set_halign(Align::Center); cc_c.set_valign(Align::Center);
        let cc_ico = make_svg_icon(CC_SVG, &init_cfg.blue, 15); cc_c.append(&cc_ico); btn_cc.set_child(Some(&cc_c));
        btn_cc.set_focus_on_click(false);
        btn_cc.connect_clicked(|_| spawn_bg("lizard-cc", &[]));
        cc_pill.append(&btn_cc);
        let dev_pill = GtkBox::new(Orientation::Horizontal, 5);
        dev_pill.add_css_class("nb-chip");
        dev_pill.set_valign(Align::Center);
        dev_pill.set_visible(false);
        let dev_ico = make_svg_icon(USB_SVG, &init_cfg.blue, 14);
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
            else { spawn_bg("lizard-cc", &[]); }
        });
        dev_pill.add_controller(dev_click);
        right_box.append(&dev_pill);

        let tray_pill = tray::build_tray_pill();
        right_box.append(&tray_pill);
        right_box.append(&clock_pill);
        right_box.append(&cc_pill);

        let bt_pill = GtkBox::new(Orientation::Horizontal, 0); bt_pill.add_css_class("nb-chip"); bt_pill.add_css_class("nb-circle-pill"); bt_pill.set_valign(Align::Center);
        let bt_ico = make_svg_icon(BT_SVG, &init_cfg.blue, 14); bt_ico.set_hexpand(true); bt_ico.set_vexpand(true); bt_ico.set_halign(Align::Center); bt_ico.set_valign(Align::Center);
        let bt_lbl = Label::new(None); bt_lbl.set_visible(false);
        bt_pill.append(&wrap_center(&bt_ico));
        { let gc = GestureClick::new(); gc.connect_pressed(|_, _, _, _| spawn_bg("sh", &["-c", "if bluetoothctl show | grep -q 'Powered: yes'; then bluetoothctl power off; else bluetoothctl power on; fi"])); bt_pill.add_controller(gc); }

        let mic_pill = GtkBox::new(Orientation::Horizontal, 0); mic_pill.add_css_class("nb-chip"); mic_pill.add_css_class("nb-circle-pill"); mic_pill.set_valign(Align::Center);
        let mic_ico = make_svg_icon(MIC_SVG, &init_cfg.blue, 14); mic_ico.set_hexpand(true); mic_ico.set_vexpand(true); mic_ico.set_halign(Align::Center); mic_ico.set_valign(Align::Center);
        let mic_lbl = Label::new(None); mic_lbl.set_visible(false);
        mic_pill.append(&wrap_center(&mic_ico));
        { let gc = GestureClick::new(); gc.connect_pressed(|_, _, _, _| spawn_bg("wpctl", &["set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"])); mic_pill.add_controller(gc); }

        let loc_pill = GtkBox::new(Orientation::Horizontal, 0); loc_pill.add_css_class("nb-chip"); loc_pill.add_css_class("nb-circle-pill"); loc_pill.set_valign(Align::Center);
        let loc_ico = make_svg_icon(LOC_SVG, &init_cfg.blue, 14); loc_ico.set_hexpand(true); loc_ico.set_vexpand(true); loc_ico.set_halign(Align::Center); loc_ico.set_valign(Align::Center);
        let loc_lbl = Label::new(None); loc_lbl.set_visible(false);
        loc_pill.append(&wrap_center(&loc_ico));
        { let gc = GestureClick::new(); gc.connect_pressed(|_, _, _, _| spawn_bg("lizard-cc", &[])); loc_pill.add_controller(gc); }

        let bat_pill = GtkBox::new(Orientation::Horizontal, 5); bat_pill.add_css_class("nb-chip"); bat_pill.set_valign(Align::Center);
        let bat_ico = make_svg_icon(BAT_SVG, &init_cfg.blue, 14); bat_ico.set_halign(Align::Center); bat_ico.set_valign(Align::Center);
        let bat_lbl = Label::new(Some("100%")); bat_lbl.add_css_class("nb-stat");
        bat_pill.append(&bat_ico); bat_pill.append(&bat_lbl);

        let night_pill = GtkBox::new(Orientation::Horizontal, 0); night_pill.add_css_class("nb-chip"); night_pill.add_css_class("nb-circle-pill"); night_pill.set_valign(Align::Center);
        let night_ico = make_svg_icon(NIGHT_SVG, &init_cfg.blue, 14); night_ico.set_hexpand(true); night_ico.set_vexpand(true); night_ico.set_halign(Align::Center); night_ico.set_valign(Align::Center);
        let night_lbl = Label::new(None); night_lbl.set_visible(false);
        night_pill.append(&wrap_center(&night_ico));
        { let gc = GestureClick::new(); gc.connect_pressed(|_, _, _, _| spawn_bg("sh", &["-c", "if pgrep -x wlsunset >/dev/null; then pkill -x wlsunset; else nohup wlsunset -t 4200 -T 6500 >/dev/null 2>&1 & fi"])); night_pill.add_controller(gc); }

        let dnd_pill = GtkBox::new(Orientation::Horizontal, 0);
        dnd_pill.add_css_class("nb-chip");
        dnd_pill.add_css_class("nb-circle-pill");
        dnd_pill.set_valign(Align::Center);
        let dnd_ico = make_svg_icon(DND_SVG, &init_cfg.blue, 14);
        dnd_ico.set_pixel_size(14);
        dnd_ico.set_halign(Align::Center);
        dnd_ico.set_valign(Align::Center);
        dnd_ico.set_hexpand(true);
        dnd_ico.set_vexpand(true);
        dnd_pill.append(&wrap_center(&dnd_ico));
        {
            let p_c = dnd_pill.clone();
            let i_c = dnd_ico.clone();
            let gc = GestureClick::new();
            gc.connect_pressed(move |_, _, _, _| {
                let f = format!("{}/.cache/niri-dnd", std::env::var("HOME").unwrap_or_default());
                let now_on = if Path::new(&f).exists() { let _ = fs::remove_file(&f); false } else { let _ = fs::write(&f, "1"); true };
                if now_on { p_c.add_css_class("nb-clock-pill"); i_c.set_opacity(1.0); }
                else { p_c.remove_css_class("nb-clock-pill"); i_c.set_opacity(0.55); }
            });
            dnd_pill.add_controller(gc);
        }

        let center_box = GtkBox::new(Orientation::Horizontal, 4);
        center_box.set_valign(Align::Center);
        center_box.set_halign(Align::Center);
        center_box.set_hexpand(false);
        center_box.set_size_request(110, 30);
        left_box.set_size_request(44, 30);
        right_box.set_size_request(44, 30);

        left_box.add_css_class("nb-island-box");
        center_box.add_css_class("nb-island-box");
        right_box.add_css_class("nb-island-box");

        left_box.remove(&launcher_pill);
        left_box.remove(&ws_pill);
        left_box.remove(&task_pill);
        right_box.remove(&dn_pill);
        right_box.remove(&up_pill);
        right_box.remove(&vol_pill);
        right_box.remove(&cpu_pill);
        right_box.remove(&mem_pill);
        right_box.remove(&music_pill);
        right_box.remove(&dev_pill);
        right_box.remove(&tray_pill);
        right_box.remove(&clock_pill);
        right_box.remove(&cc_pill);

        let all_mod_meta: [(&str, &str); 19] = [
            ("mic", "Microphone"), ("bt", "Bluetooth"), ("loc", "Location"), ("bat", "Battery / Power"), ("night", "Night Light"), ("dnd", "Do Not Disturb"),
            ("menu", "App Menu Button"),
            ("ws", "Workspaces"),
            ("task", "Open Apps Taskbar"),
            ("app", "Active App Title"),
            
            ("vol", "Volume"),
            ("cpu", "CPU Usage"),
            ("mem", "RAM Usage"),
            ("music", "Audio Visualizer"),
            ("dev", "Devices / USB"),
            ("tray", "System Tray"),
            ("clock", "Date & Time"),
            ("ime", "Input Method Switcher (IME)"),
            ("cc", "Control Center"),
        ];

        let mod_widgets: std::collections::HashMap<String, gtk4::Widget> = [
            ("menu".to_string(), launcher_pill.clone().upcast::<gtk4::Widget>()),
            ("ws".to_string(), ws_pill.clone().upcast::<gtk4::Widget>()),
            ("task".to_string(), task_pill.clone().upcast::<gtk4::Widget>()),
            ("app".to_string(), center_pill.clone().upcast::<gtk4::Widget>()),
            ("net_dn".to_string(), dn_pill.clone().upcast::<gtk4::Widget>()),
            ("net_up".to_string(), up_pill.clone().upcast::<gtk4::Widget>()),
            ("vol".to_string(), vol_pill.clone().upcast::<gtk4::Widget>()),
            ("cpu".to_string(), cpu_pill.clone().upcast::<gtk4::Widget>()),
            ("mem".to_string(), mem_pill.clone().upcast::<gtk4::Widget>()),
            ("music".to_string(), music_pill.clone().upcast::<gtk4::Widget>()),
            ("dev".to_string(), dev_pill.clone().upcast::<gtk4::Widget>()),
            ("tray".to_string(), tray_pill.clone().upcast::<gtk4::Widget>()),
            ("mic".to_string(), mic_pill.clone().upcast::<gtk4::Widget>()), ("bt".to_string(), bt_pill.clone().upcast::<gtk4::Widget>()), ("loc".to_string(), loc_pill.clone().upcast::<gtk4::Widget>()), ("bat".to_string(), bat_pill.clone().upcast::<gtk4::Widget>()), ("night".to_string(), night_pill.clone().upcast::<gtk4::Widget>()), ("dnd".to_string(), dnd_pill.clone().upcast::<gtk4::Widget>()), ("clock".to_string(), clock_pill.clone().upcast::<gtk4::Widget>()),
            ("ime".to_string(), ime_pill.clone().upcast::<gtk4::Widget>()),
            ("cc".to_string(), cc_pill.clone().upcast::<gtk4::Widget>()),
        ].into_iter().collect();

        let order_path = format!("{}/.cache/lizard-bar-order.conf", std::env::var("HOME").unwrap_or_default());
        let load_zones = |p: &str| -> ([Vec<String>; 3], std::collections::HashSet<String>) {
            let mut zones = [
                vec!["menu".into(), "ws".into(), "task".into()],
                vec!["app".into()],
                vec!["net_dn".into(), "net_up".into(), "vol".into(), "cpu".into(), "mem".into(), "music".into(), "dev".into(), "tray".into(), "clock".into(), "cc".into()],
            ];
            let mut hidden: std::collections::HashSet<String> = ["bt", "mic", "loc", "bat", "night", "dnd"].iter().map(|s| s.to_string()).collect();
            if let Ok(raw) = std::fs::read_to_string(p) {
                let mut seen = std::collections::HashSet::new();
                let mut parsed = [Vec::new(), Vec::new(), Vec::new()];
                let mut has_any_line = false;
                for line in raw.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        has_any_line = true;
                        match k.trim() {
                            "left" | "center" | "right" => {
                                let zi = match k.trim() { "left" => 0, "center" => 1, _ => 2 };
                                for item in v.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                                    if seen.insert(item.to_string()) {
                                        parsed[zi].push(item.to_string());
                                        hidden.remove(item);
                                    }
                                }
                            }
                            "hidden" => {
                                for item in v.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                                    hidden.insert(item.to_string());
                                    seen.insert(item.to_string());
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if has_any_line {
                    for def_item in ["menu", "ws", "task", "app", "net_dn", "net_up", "vol", "cpu", "mem", "music", "dev", "tray", "clock", "cc"] {
                        if !seen.contains(def_item) {
                            parsed[2].push(def_item.to_string());
                        }
                    }
                    for opt in ["bt", "mic", "loc", "bat", "night", "dnd"] { if !seen.contains(opt) { hidden.insert(opt.to_string()); } }
                    zones = parsed;
                }
            }
            (zones, hidden)
        };

        let (init_z, init_h) = load_zones(&order_path);
        let zones_state = Rc::new(RefCell::new(init_z));
        let hidden_state = Rc::new(RefCell::new(init_h));

        let rebuild_bar_zones = {
            let lb = left_box.clone();
            let cb = center_box.clone();
            let rb = right_box.clone();
            let zs = zones_state.clone();
            let hs = hidden_state.clone();
            let mw = mod_widgets.clone();
            let op = order_path.clone();
            Rc::new(move |save: bool| {
                for box_w in [&lb, &cb, &rb] {
                    while let Some(ch) = box_w.first_child() {
                        box_w.remove(&ch);
                    }
                }
                let z = zs.borrow();
                let h = hs.borrow();
                for (zi, box_w) in [&lb, &cb, &rb].iter().enumerate() {
                    for id in &z[zi] {
                        if !h.contains(id) {
                            if let Some(w) = mw.get(id) {
                                box_w.append(w);
                            }
                        }
                    }
                }
                if save {
                    let mut h_vec: Vec<String> = h.iter().cloned().collect();
                    h_vec.sort();
                    let dump = format!(
                        "left={}
center={}
right={}
hidden={}
",
                        z[0].join(","),
                        z[1].join(","),
                        z[2].join(","),
                        h_vec.join(",")
                    );
                    let _ = std::fs::write(&op, dump);
                }
            })
        };
        rebuild_bar_zones(false);
        let dropped_inside = Rc::new(Cell::new(false));
        for (id, w) in &mod_widgets {
            let src = DragSource::new();
            src.set_actions(gtk4::gdk::DragAction::MOVE);
            let id_drag = id.clone();
            let w_drag = w.clone();
            src.connect_prepare(move |s, _x, _y| {
                let paint = gtk4::WidgetPaintable::new(Some(&w_drag));
                s.set_icon(Some(&paint), 12, 12);
                Some(gtk4::gdk::ContentProvider::for_value(&id_drag.to_value()))
            });
            let w_begin = w.clone();
            let di_begin = dropped_inside.clone();
            src.connect_drag_begin(move |_, _| {
                di_begin.set(false);
                w_begin.add_css_class("nb-dragging");
            });
            let w_end = w.clone();
            let id_end = id.clone();
            let di_end = dropped_inside.clone();
            let zs_end = zones_state.clone();
            let hs_end = hidden_state.clone();
            let rb_end = rebuild_bar_zones.clone();
            src.connect_drag_end(move |_, _, _| {
                w_end.remove_css_class("nb-dragging");
                if !di_end.get() {
                    let mut z = zs_end.borrow_mut();
                    for zi in 0..3 { z[zi].retain(|item| item != &id_end); }
                    std::mem::drop(z);
                    hs_end.borrow_mut().insert(id_end.clone());
                    rb_end(true);
                }
            });
            w.add_controller(src);

            let drop = DropTarget::new(glib::Type::STRING, gtk4::gdk::DragAction::MOVE);
            let w_enter = w.clone();
            drop.connect_enter(move |_, _, _| {
                w_enter.add_css_class("nb-drop-hover");
                gtk4::gdk::DragAction::MOVE
            });
            let w_leave = w.clone();
            drop.connect_leave(move |_| { w_leave.remove_css_class("nb-drop-hover"); });
            let w_motion = w.clone();
            drop.connect_motion(move |_, x, _| {
                if let Some(parent_box) = w_motion.parent().and_then(|p| p.downcast::<GtkBox>().ok()) {
                    let mut dragged_w: Option<gtk4::Widget> = None;
                    let mut ch = parent_box.first_child();
                    while let Some(sib) = ch {
                        if sib.has_css_class("nb-dragging") {
                            dragged_w = Some(sib);
                            break;
                        }
                        ch = sib.next_sibling();
                    }
                    if let Some(dw) = dragged_w {
                        if dw != w_motion {
                            let half = w_motion.width() as f64 * 0.5;
                            if x < half {
                                let prev = w_motion.prev_sibling();
                                if prev.as_ref() != Some(&dw) {
                                    parent_box.reorder_child_after(&dw, prev.as_ref());
                                }
                            } else if w_motion.next_sibling().as_ref() != Some(&dw) {
                                parent_box.reorder_child_after(&dw, Some(&w_motion));
                            }
                        }
                    }
                }
                gtk4::gdk::DragAction::MOVE
            });
            let target_id = id.clone();
            let di_drop = dropped_inside.clone();
            let zs_drop = zones_state.clone();
            let hs_drop = hidden_state.clone();
            let rb_drop = rebuild_bar_zones.clone();
            let w_drop = w.clone();
            drop.connect_drop(move |_, val, x, _| {
                w_drop.remove_css_class("nb-drop-hover");
                if let Ok(src_id) = val.get::<String>() {
                    di_drop.set(true);
                    if src_id != target_id {
                        let after = x > (w_drop.width() as f64 / 2.0);
                        hs_drop.borrow_mut().remove(&src_id);
                        let mut z = zs_drop.borrow_mut();
                        for zi in 0..3 { z[zi].retain(|item| item != &src_id); }
                        let mut inserted = false;
                        for zi in 0..3 {
                            if let Some(pos) = z[zi].iter().position(|item| item == &target_id) {
                                let idx = if after { pos + 1 } else { pos };
                                z[zi].insert(idx, src_id.clone());
                                inserted = true;
                                break;
                            }
                        }
                        if !inserted { z[2].push(src_id); }
                        std::mem::drop(z);
                        rb_drop(true);
                        return true;
                    }
                }
                false
            });
            w.add_controller(drop);
        }

        for (zi, zone_box) in [(0usize, &left_box), (1usize, &center_box), (2usize, &right_box)] {
            let z_drop = DropTarget::new(glib::Type::STRING, gtk4::gdk::DragAction::MOVE);
            let zb_enter = zone_box.clone();
            z_drop.connect_enter(move |_, _, _| {
                zb_enter.add_css_class("nb-zone-hover");
                gtk4::gdk::DragAction::MOVE
            });
            let zb_leave = zone_box.clone();
            z_drop.connect_leave(move |_| { zb_leave.remove_css_class("nb-zone-hover"); });
            let zb_drop = zone_box.clone();
            let di_z = dropped_inside.clone();
            let zs_z = zones_state.clone();
            let hs_z = hidden_state.clone();
            let rb_z = rebuild_bar_zones.clone();
            z_drop.connect_drop(move |_, val, _, _| {
                zb_drop.remove_css_class("nb-zone-hover");
                if let Ok(src_id) = val.get::<String>() {
                    di_z.set(true);
                    hs_z.borrow_mut().remove(&src_id);
                    let mut z = zs_z.borrow_mut();
                    for i in 0..3 { z[i].retain(|item| item != &src_id); }
                    z[zi].push(src_id);
                    std::mem::drop(z);
                    rb_z(true);
                    return true;
                }
                false
            });
            zone_box.add_controller(z_drop);
        }

        for (id, w) in &mod_widgets {
            let mod_rclick = GestureClick::new();
            mod_rclick.set_button(3);
            mod_rclick.set_propagation_phase(gtk4::PropagationPhase::Capture);
            let mod_id = id.clone();
            let mod_w = w.clone();
            let zs_m = zones_state.clone();
            let hs_m = hidden_state.clone();
            let rb_m = rebuild_bar_zones.clone();

            mod_rclick.connect_pressed(move |gest, _, x, y| {
                if mod_id == "tray" {
                    if let Some(picked) = mod_w.pick(x, y, gtk4::PickFlags::DEFAULT) {
                        if picked != mod_w && picked.ancestor(gtk4::Button::static_type()).is_some() {
                            return;
                        }
                    }
                }
                gest.set_state(gtk4::EventSequenceState::Claimed);

                let pop = Popover::new();
                pop.add_css_class("tray-pop");
                pop.set_parent(&mod_w);
                pop.set_has_arrow(false);
                pop.set_offset(0, -10);

                let root_box = GtkBox::new(Orientation::Vertical, 5);
                root_box.add_css_class("tray-menu-box");

                let title_txt = match mod_id.as_str() {
                    "menu" => "App Menu",
                    "ws" => "Workspaces",
                    "task" => "Open Apps Taskbar",
                    "app" => "Active Window",
                    "net_dn" => "Download Speed",
                    "net_up" => "Upload Speed",
                    "vol" => "Volume & Audio",
                    "mic" => "Microphone",
                    "bt" => "Bluetooth",
                    "loc" => "Location Services",
                    "bat" => "Battery & Power",
                    "night" => "Night Light",
                    "dnd" => "Do Not Disturb",
                    "cpu" => "CPU Monitor",
                    "mem" => "Memory Monitor",
                    "music" => "Media & Visualizer",
                    "dev" => "Connected Devices",
                    "tray" => "System Tray",
                    "clock" => "Date & Time",
                    "ime" => "Input Method (m17n)",
                    "cc" => "Control Center",
                    _ => "Bar Module",
                };
                let hdr = Label::new(Some(title_txt));
                hdr.add_css_class("tray-menu-hdr");
                hdr.set_xalign(0.0);
                root_box.append(&hdr);

                let act_card = GtkBox::new(Orientation::Vertical, 2);
                act_card.add_css_class("tray-group-card");

                let add_action = |card: &GtkBox, label: &str, danger: bool, f: Box<dyn Fn()>| {
                    let btn = Button::new();
                    btn.add_css_class("tray-menu-btn");
                    if danger { btn.add_css_class("tray-danger"); }
                    btn.set_can_focus(false);
                    let lbl = Label::new(Some(label));
                    lbl.set_xalign(0.0);
                    lbl.set_halign(Align::Start);
                    btn.set_child(Some(&lbl));
                    let p_c = pop.clone();
                    btn.connect_clicked(move |_| {
                        p_c.popdown();
                        f();
                    });
                    card.append(&btn);
                };

                match mod_id.as_str() {
                    "menu" => {
                        add_action(&act_card, "Open App Menu", false, Box::new(|| spawn_bg("bash", &["-c", "if pgrep -x lizard-menu >/dev/null; then pkill -x lizard-menu; else lizard-menu & fi"])));
                        add_action(&act_card, "Open Theme Studio", false, Box::new(|| spawn_bg("theme-studio", &[])));
                    }
                    "ws" => {
                        add_action(&act_card, "Toggle Overview", false, Box::new(|| niri_action(&["toggle-overview"])));
                        add_action(&act_card, "Workspace Up", false, Box::new(|| niri_action(&["focus-workspace-up"])));
                        add_action(&act_card, "Workspace Down", false, Box::new(|| niri_action(&["focus-workspace-down"])));
                    }
                    "task" => {
                        add_action(&act_card, "Next Window", false, Box::new(|| niri_action(&["focus-column-right"])));
                        add_action(&act_card, "Previous Window", false, Box::new(|| niri_action(&["focus-column-left"])));
                        add_action(&act_card, "Toggle Floating", false, Box::new(|| niri_action(&["toggle-window-floating"])));
                        add_action(&act_card, "Close Focused Window", true, Box::new(|| niri_action(&["close-window"])));
                    }
                    "app" => {
                        add_action(&act_card, "Maximize Column", false, Box::new(|| niri_action(&["maximize-column"])));
                        add_action(&act_card, "Center Column", false, Box::new(|| niri_action(&["center-column"])));
                        add_action(&act_card, "Toggle Floating", false, Box::new(|| niri_action(&["toggle-window-floating"])));
                        add_action(&act_card, "Close Active App", true, Box::new(|| niri_action(&["close-window"])));
                    }
                    "net_dn" | "net_up" => {
                        add_action(&act_card, "Wi-Fi & Network Settings", false, Box::new(|| spawn_bg("lizard-cc", &[])));
                        add_action(&act_card, "Open Network Monitor", false, Box::new(|| spawn_bg("foot", &["-e", "btop"])));
                    }
                    "ime" => {
                        add_action(&act_card, "English (EN)", false, Box::new(|| spawn_bg("lizard-ime", &["off"])));
                        let mut layouts = vec![
                            "si-helakuru-phonetic".to_string(),
                        ];
                        let home = std::env::var("HOME").unwrap_or_default();
                        if let Ok(raw) = std::fs::read_to_string(format!("{}/.cache/lizard-ime-list.conf", home)) {
                            for l in raw.lines().map(|s| s.trim()).filter(|s| !s.is_empty()) {
                                if !layouts.iter().any(|x| x == l) { layouts.push(l.to_string()); }
                            }
                        }
                        if let Ok(rd) = std::fs::read_dir(format!("{}/.m17n.d", home)) {
                            for e in rd.flatten() {
                                if e.path().extension().and_then(|s| s.to_str()) == Some("mim") {
                                    if let Some(st) = e.path().file_stem().and_then(|s| s.to_str()) {
                                        if !layouts.iter().any(|x| x == st) { layouts.push(st.to_string()); }
                                    }
                                }
                            }
                        }
                        for lay in layouts {
                            let lay_c = lay.clone();
                            add_action(&act_card, &lay, false, Box::new(move || spawn_bg("lizard-ime", &["set", &lay_c])));
                        }
                        add_action(&act_card, "Add / Manage .mim Layouts...", false, Box::new(|| spawn_bg("sh", &["-c", "echo ime > \"$HOME/.cache/lizard-settings-tab\"; pkill -x lizard-settings || true; MOCHA_TAB=ime nohup lizard-settings >/dev/null 2>&1 &"])));
                    }
                    "vol" => {
                        add_action(&act_card, "Mute / Unmute", false, Box::new(|| spawn_bg("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])));
                        add_action(&act_card, "Volume +10%", false, Box::new(|| spawn_bg("wpctl", &["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "10%+"])));
                        add_action(&act_card, "Volume -10%", false, Box::new(|| spawn_bg("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", "10%-"])));
                        add_action(&act_card, "Sound Output Settings", false, Box::new(|| spawn_bg("lizard-cc", &[])));
                    }
                    "cpu" | "mem" => {
                        add_action(&act_card, "Open System Monitor (btop)", false, Box::new(|| spawn_bg("foot", &["-e", "btop"])));
                        add_action(&act_card, "Open Control Center", false, Box::new(|| spawn_bg("lizard-cc", &[])));
                    }
                    "music" => {
                        add_action(&act_card, "Play / Pause", false, Box::new(|| spawn_bg("playerctl", &["play-pause"])));
                        add_action(&act_card, "Next Track", false, Box::new(|| spawn_bg("playerctl", &["next"])));
                        add_action(&act_card, "Previous Track", false, Box::new(|| spawn_bg("playerctl", &["previous"])));
                    }
                    "dev" => {
                        let devs = list_detailed_devices();
                        for d in devs {
                            match d {
                                ExtDevItem::Usb { label, blk_dev, part_dev, mounted } => {
                                    let sub_lbl = Label::new(Some(&format!("USB · {} ({})", label, if mounted { "Mounted" } else { "Unmounted" })));
                                    sub_lbl.add_css_class("tray-menu-hdr");
                                    sub_lbl.set_xalign(0.5);
                                    root_box.append(&sub_lbl);

                                    let u_card = GtkBox::new(Orientation::Vertical, 1);
                                    u_card.add_css_class("tray-group-card");

                                    let p_open = part_dev.clone();
                                    add_action(&u_card, "Open in Files", false, Box::new(move || {
                                        let cmd = format!("mp=$(udisksctl mount -b {p} 2>/dev/null | sed -n 's/.* at //p'); [ -z \"$mp\" ] && mp=$(findmnt -no TARGET {p} 2>/dev/null); thunar \"${{mp:-$HOME}}\" &", p = p_open);
                                        spawn_bg("bash", &["-c", &cmd]);
                                    }));

                                    if !mounted {
                                        let p_mnt = part_dev.clone();
                                        let lbl_mnt = label.clone();
                                        add_action(&u_card, "Mount Drive", false, Box::new(move || {
                                            let cmd = format!("if udisksctl mount -b {p} >/dev/null 2>&1; then notify-send -a 'Devices' -i drive-removable-media-usb-symbolic 'Drive Mounted' '{n} is ready to use'; fi", p = p_mnt, n = lbl_mnt.replace('\'', ""));
                                            spawn_bg("bash", &["-c", &cmd]);
                                        }));
                                    } else {
                                        let p_umnt = part_dev.clone();
                                        let lbl_umnt = label.clone();
                                        add_action(&u_card, "Unmount Drive", false, Box::new(move || {
                                            let cmd = format!("if udisksctl unmount -b {p} >/dev/null 2>&1; then notify-send -a 'Devices' -i drive-removable-media-usb-symbolic 'Drive Unmounted' '{n} was safely unmounted'; fi", p = p_umnt, n = lbl_umnt.replace('\'', ""));
                                            spawn_bg("bash", &["-c", &cmd]);
                                        }));
                                    }

                                    let p_ej = part_dev.clone();
                                    let b_ej = blk_dev.clone();
                                    let lbl_ej = label.clone();
                                    add_action(&u_card, "Safely Eject", true, Box::new(move || {
                                        let cmd = format!("udisksctl unmount -b {p} >/dev/null 2>&1; if udisksctl power-off -b {b} >/dev/null 2>&1; then notify-send -a 'Devices' -i drive-removable-media-usb-symbolic 'Safe to Remove' '{n} has been ejected'; fi", p = p_ej, b = b_ej, n = lbl_ej.replace('\'', ""));
                                        spawn_bg("bash", &["-c", &cmd]);
                                    }));

                                    root_box.append(&u_card);
                                }
                                ExtDevItem::Bt { name, mac } => {
                                    let sub_lbl = Label::new(Some(&format!("Bluetooth · {}", name)));
                                    sub_lbl.add_css_class("tray-menu-hdr");
                                    sub_lbl.set_xalign(0.5);
                                    root_box.append(&sub_lbl);

                                    let b_card = GtkBox::new(Orientation::Vertical, 1);
                                    b_card.add_css_class("tray-group-card");

                                    let mac_c = mac.clone();
                                    let name_c = name.clone();
                                    add_action(&b_card, "Disconnect Device", true, Box::new(move || {
                                        let cmd = format!("if bluetoothctl disconnect {m} >/dev/null 2>&1; then notify-send -a 'Bluetooth' -i bluetooth-disabled-symbolic 'Disconnected' '{n} disconnected'; fi", m = mac_c, n = name_c.replace('\'', ""));
                                        spawn_bg("bash", &["-c", &cmd]);
                                    }));

                                    root_box.append(&b_card);
                                }
                            }
                        }
                        add_action(&act_card, "Open File Manager", false, Box::new(|| spawn_bg("thunar", &[])));
                        add_action(&act_card, "Bluetooth & Devices", false, Box::new(|| spawn_bg("lizard-cc", &[])));
                    }
                    "tray" => {
                        add_action(&act_card, "Open Control Center", false, Box::new(|| spawn_bg("lizard-cc", &[])));
                    }
                    "clock" => {
                        add_action(&act_card, "Open Control Center", false, Box::new(|| spawn_bg("lizard-cc", &[])));
                    }
                    "cc" => {
                        add_action(&act_card, "Toggle Control Center", false, Box::new(|| spawn_bg("lizard-cc", &[])));
                        add_action(&act_card, "Open Layout Studio", false, Box::new(|| spawn_bg("layout-tuner", &[])));
                    }
                    _ => {}
                }
                root_box.append(&act_card);
                let pos_card = GtkBox::new(Orientation::Vertical, 1);
                pos_card.add_css_class("tray-group-card");

                for (zi, zname) in [(0usize, "Move to Left"), (1usize, "Move to Center"), (2usize, "Move to Right")] {
                    let id_mv = mod_id.clone();
                    let zs_mv = zs_m.clone();
                    let rb_mv = rb_m.clone();
                    add_action(&pos_card, zname, false, Box::new(move || {
                        let mut z = zs_mv.borrow_mut();
                        for i in 0..3 { z[i].retain(|item| item != &id_mv); }
                        z[zi].push(id_mv.clone());
                        std::mem::drop(z);
                        rb_mv(true);
                    }));
                }

                let id_hd = mod_id.clone();
                let zs_hd = zs_m.clone();
                let hs_hd = hs_m.clone();
                let rb_hd = rb_m.clone();
                add_action(&pos_card, "Remove from Bar", true, Box::new(move || {
                    let mut z = zs_hd.borrow_mut();
                    for i in 0..3 { z[i].retain(|item| item != &id_hd); }
                    std::mem::drop(z);
                    hs_hd.borrow_mut().insert(id_hd.clone());
                    rb_hd(true);
                }));

                root_box.append(&pos_card);
                pop.set_child(Some(&root_box));
                pop.popup();
            });
            w.add_controller(mod_rclick);
        }

        let bar_rclick = GestureClick::new();
        bar_rclick.set_button(3);
        let bar_for_pop = bar_box.clone();
        let zs_menu = zones_state.clone();
        let hs_menu = hidden_state.clone();
        let rb_menu = rebuild_bar_zones.clone();
        bar_rclick.connect_pressed(move |_, _, x, y| {
            let pop = Popover::new();
            pop.add_css_class("bar-ctx-pop");
            pop.add_css_class("tray-pop");
            pop.set_parent(&bar_for_pop);
            pop.set_has_arrow(false);
            pop.set_offset(0, -10);
            pop.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));

            let root_box = GtkBox::new(Orientation::Vertical, 4);
            root_box.add_css_class("tray-menu-box");

            let mod_card = GtkBox::new(Orientation::Vertical, 1);
            mod_card.add_css_class("tray-group-card");
            for (mid, mlabel) in all_mod_meta {
                let is_shown = !hs_menu.borrow().contains(mid)
                    && mod_widgets.get(mid).map(|w| w.parent().is_some() && w.is_visible()).unwrap_or(false);
                let row = GtkBox::new(Orientation::Horizontal, 8);
                row.add_css_class("tray-toggle-row");
                row.add_css_class("bar-mod-row");

                let lbl = Label::new(Some(mlabel));
                lbl.add_css_class("tray-toggle-lbl");
                lbl.set_xalign(0.0);
                lbl.set_hexpand(true);

                // Deterministic macOS pill toggle (no GTK Switch internal state quirks)
                let track = GtkBox::new(Orientation::Horizontal, 0);
                track.add_css_class("mac-sw-track");
                if is_shown { track.add_css_class("on"); }
                track.set_valign(Align::Center);

                let knob = GtkBox::new(Orientation::Horizontal, 0);
                knob.add_css_class("mac-sw-knob");
                knob.set_valign(Align::Center);
                knob.set_halign(if is_shown { Align::End } else { Align::Start });
                knob.set_hexpand(true);
                track.append(&knob);

                row.append(&lbl);
                row.append(&track);

                let state_cell = Rc::new(Cell::new(is_shown));
                let id_s = mid.to_string();
                let zs_c = zs_menu.clone();
                let hs_c = hs_menu.clone();
                let rb_c = rb_menu.clone();
                let mw_c = mod_widgets.clone();
                let track_c = track.clone();
                let knob_c = knob.clone();

                let rgc = GestureClick::new();
                rgc.connect_released(move |_, _, _, _| {
                    let next = !state_cell.get();
                    state_cell.set(next);

                    if next {
                        track_c.add_css_class("on");
                        knob_c.set_halign(Align::End);
                    } else {
                        track_c.remove_css_class("on");
                        knob_c.set_halign(Align::Start);
                    }

                    let mut h = hs_c.borrow_mut();
                    if next {
                        h.remove(&id_s);
                        if let Some(w) = mw_c.get(&id_s) {
                            w.set_visible(true);
                        }
                        let mut z = zs_c.borrow_mut();
                        let present = (0..3).any(|i| z[i].contains(&id_s));
                        if !present {
                            let def_z = match id_s.as_str() { "menu" | "ws" | "task" => 0, "app" => 1, _ => 2 };
                            z[def_z].push(id_s.clone());
                        }
                    } else {
                        h.insert(id_s.clone());
                        if let Some(w) = mw_c.get(&id_s) {
                            w.set_visible(false);
                        }
                    }
                    std::mem::drop(h);
                    rb_c(true);
                });
                row.add_controller(rgc);
                mod_card.append(&row);
            }
            root_box.append(&mod_card);

            let act_card = GtkBox::new(Orientation::Horizontal, 5);
            act_card.set_homogeneous(true);
            act_card.add_css_class("tray-group-card");

            let btn_rst = Button::new();
            btn_rst.add_css_class("tray-menu-btn");
            btn_rst.set_can_focus(false);
            let r_lbl = Label::new(Some("↺ Reset"));
            r_lbl.set_xalign(0.5);
            r_lbl.set_halign(Align::Center);
            btn_rst.set_child(Some(&r_lbl));
            let zs_r = zs_menu.clone();
            let hs_r = hs_menu.clone();
            let rb_r = rb_menu.clone();
            let pop_r = pop.clone();
            let mw_r = mod_widgets.clone();
            btn_rst.connect_clicked(move |_| {
                pop_r.popdown();
                hs_r.borrow_mut().clear();
                *zs_r.borrow_mut() = [
                    vec!["menu".into(), "ws".into(), "task".into()],
                    vec!["app".into()],
                    vec!["net_dn".into(), "net_up".into(), "vol".into(), "cpu".into(), "mem".into(), "music".into(), "dev".into(), "tray".into(), "clock".into(), "cc".into()],
                ];
                rb_r(true);
                {
                    let mut h = hs_r.borrow_mut();
                    for (k, w) in mw_r.iter() {
                        if w.parent().is_none() || !w.is_visible() {
                            h.insert(k.clone());
                        }
                    }
                }
            });
            act_card.append(&btn_rst);

            let btn_lt = Button::new();
            btn_lt.add_css_class("tray-menu-btn");
            btn_lt.set_can_focus(false);
            let l_lbl = Label::new(Some("⚙ Studio"));
            l_lbl.set_xalign(0.5);
            l_lbl.set_halign(Align::Center);
            btn_lt.set_child(Some(&l_lbl));
            let pop_l = pop.clone();
            btn_lt.connect_clicked(move |_| {
                pop_l.popdown();
                spawn_bg("layout-tuner", &[]);
            });
            act_card.append(&btn_lt);

            root_box.append(&act_card);
            let outer_v = GtkBox::new(Orientation::Vertical, 6);


            let sc = gtk4::ScrolledWindow::new();
            sc.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
            sc.set_max_content_height(178);
            sc.set_propagate_natural_height(true);
            sc.set_child(Some(&root_box));
            outer_v.append(&sc);

            if act_card.parent().is_some() {
                root_box.remove(&act_card);
            }
            act_card.set_spacing(6);
            outer_v.append(&act_card);
            pop.set_child(Some(&outer_v));
            pop.popup();
        });
        bar_box.add_controller(bar_rclick);

        bar_box.set_start_widget(Some(&left_box));
        bar_box.set_center_widget(Some(&center_box));
        let bar_bg_drop = DropTarget::new(glib::Type::STRING, gtk4::gdk::DragAction::MOVE);
        let di_bg = dropped_inside.clone();
        bar_bg_drop.connect_drop(move |_, val, _, _| {
            if val.get::<String>().is_ok() {
                di_bg.set(true);
                return true;
            }
            false
        });
        bar_box.add_controller(bar_bg_drop);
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
            spawn_bg("bash", &["-c", "if pgrep -x lizard-menu >/dev/null; then pkill -x lizard-menu; else lizard-menu & fi"]);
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
            gc.connect_released(|_, _, _, _| spawn_bg("lizard-cc", &[]));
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
win.queue_resize();
if c.bar_r_tl == 0 && c.bar_r_tr == 0 && c.bar_r_br == 0 && c.bar_r_bl == 0 && c.margin_v == 0 && c.margin_h == 0 && c.bar_bw_t > 0 {
    win.set_exclusive_zone((c.bar_h - c.bar_bw_t).max(1));
} else {
    win.set_exclusive_zone(0);
    win.auto_exclusive_zone_enable();
}
let bar_overlay = gtk4::Overlay::new();
bar_overlay.set_hexpand(true);
let bar_bg = gtk4::DrawingArea::new();
bar_bg.set_hexpand(true);
bar_bg.set_vexpand(true);
bar_bg.set_can_target(false);
let bar_glass_cache: Rc<RefCell<Option<(i32, i32, i32, i32, String, gtk4::cairo::ImageSurface)>>> = Rc::new(RefCell::new(None));
{
    let bg_cache = bar_glass_cache.clone();
    bar_bg.set_draw_func(move |_area, cr, w, h| {
        let wf = w as f64;
        let hf = h as f64;
        if wf <= 2.0 || hf <= 2.0 { return; }
        let cfg = read_bar_cfg();
        let r = 15.0f64.min((hf - 2.0) * 0.5).max(2.0);
        cr.set_antialias(gtk4::cairo::Antialias::Best);

        let (mut sw, mut sh) = (1920, 1080);
        if let Some(d) = gtk4::gdk::Display::default() {
            if let Some(mon) = d.monitors().item(0).and_downcast::<gtk4::gdk::Monitor>() {
                let g = mon.geometry();
                if g.width() > 0 && g.height() > 0 { sw = g.width(); sh = g.height(); }
            }
        }
        let bar_x = ((sw - w) / 2).max(0);
        let bar_y = if let Some(root) = _area.root().and_downcast::<gtk4::Window>() {
            if gtk4_layer_shell::LayerShell::is_anchor(&root, gtk4_layer_shell::Edge::Top) {
                gtk4_layer_shell::LayerShell::margin(&root, gtk4_layer_shell::Edge::Top)
            } else {
                (sh - h - gtk4_layer_shell::LayerShell::margin(&root, gtk4_layer_shell::Edge::Bottom)).max(0)
            }
        } else {
            (sh - h - 8).max(0)
        };
        let wall_id = glass::bar_wall_stamp();

        let need_rebuild = match *bg_cache.borrow() {
            Some((ox, oy, ow, oh, ref wid, _)) => ox != bar_x || oy != bar_y || ow != w || oh != h || wid != &wall_id,
            None => true,
        };
        if need_rebuild {
            let wall = glass::bar_get_wallpaper(sw, sh);
            if let Some(s) = glass::render_bar_liquid_glass(wall.as_deref(), sw, sh, bar_x, bar_y, w, h, r) {
                *bg_cache.borrow_mut() = Some((bar_x, bar_y, w, h, wall_id, s));
            }
        }

        let pi = std::f64::consts::PI;
        let draw_bar_path = |cr: &gtk4::cairo::Context, x: f64, y: f64, rw: f64, rh: f64, rr: f64| {
            let rad = rr.min(rw * 0.5).min(rh * 0.5).max(0.0);
            cr.new_sub_path();
            cr.arc(x + rw - rad, y + rad, rad, -0.5 * pi, 0.0);
            cr.arc(x + rw - rad, y + rh - rad, rad, 0.0, 0.5 * pi);
            cr.arc(x + rad, y + rh - rad, rad, 0.5 * pi, pi);
            cr.arc(x + rad, y + rad, rad, pi, 1.5 * pi);
            cr.close_path();
        };

        cr.save().ok();
        draw_bar_path(cr, 0.0, 0.0, wf, hf, r);
        cr.clip();
        if let Some((_, _, _, _, _, ref s)) = *bg_cache.borrow() {
            let _ = cr.set_source_surface(s, 0.0, 0.0);
            let _ = cr.paint();
        }
        cr.restore().ok();

        // LuuTinh iOS Liquid Glass directional-lit specular border on outer bar
        cr.save().ok();
        draw_bar_path(cr, 0.5, 0.5, wf - 1.0, hf - 1.0, (r - 0.5).max(1.0));
        let rim = gtk4::cairo::LinearGradient::new(0.0, 0.0, wf, hf);
        rim.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.85);
        rim.add_color_stop_rgba(0.24, 1.0, 1.0, 1.0, 0.32);
        rim.add_color_stop_rgba(0.52, 1.0, 1.0, 1.0, 0.04);
        rim.add_color_stop_rgba(0.78, 0.85, 0.94, 1.0, 0.14);
        rim.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.40);
        let _ = cr.set_source(&rim);
        cr.set_line_width(1.0);
        // borderless
        cr.restore().ok();

        // Render true Optical Liquid Glass droplets under every visible module using exact compute_bounds(_area)
        let _pill_r = (cfg.pill_r as f64).max(6.0);
        let wall_opt = glass::bar_get_wallpaper(sw, sh);
        if let Some(overlay_w) = _area.parent() {
            let mut stack: Vec<gtk4::Widget> = vec![overlay_w];
            while let Some(node) = stack.pop() {
                let mut ch = node.first_child();
                while let Some(child) = ch {
                    if child.is_visible() && &child != _area.upcast_ref::<gtk4::Widget>() {
                        let is_pill = false;
                        if is_pill {
                            if let Some(bounds) = child.compute_bounds(_area) {
                                let px = bounds.x() as f64;
                                let py = bounds.y() as f64;
                                let pw = bounds.width() as f64;
                                let ph = bounds.height() as f64;
                                if pw >= 10.0 && ph >= 10.0 && px >= 0.0 && px + pw <= wf + 1.0 {
                                    let pr = ph * 0.5;
                                    if let Some(psurf) = glass::render_cc_droplet_glass(
                                        wall_opt.as_deref(),
                                        sw,
                                        sh,
                                        bar_x + px.round() as i32,
                                        bar_y + py.round() as i32,
                                        pw.round() as i32,
                                        ph.round() as i32,
                                        pr,
                                    ) {
                                        cr.save().ok();
                                        draw_bar_path(cr, px, py, pw, ph, pr);
                                        cr.clip();
                                        let _ = cr.set_source_surface(&psurf, px, py);
                                        let _ = cr.paint();
                                        cr.restore().ok();
                                    }
                                    cr.save().ok();
                                    draw_bar_path(cr, px + 0.5, py + 0.5, pw - 1.0, ph - 1.0, (pr - 0.5).max(1.0));
                                    let prim = gtk4::cairo::LinearGradient::new(px, py, px + pw, py + ph);
                                    prim.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.92);
                                    prim.add_color_stop_rgba(0.28, 1.0, 1.0, 1.0, 0.24);
                                    prim.add_color_stop_rgba(0.55, 1.0, 1.0, 1.0, 0.03);
                                    prim.add_color_stop_rgba(0.82, 0.85, 0.94, 1.0, 0.12);
                                    prim.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.58);
                                    let _ = cr.set_source(&prim);
                                    cr.set_line_width(1.0);
                                    // borderless
                                    cr.restore().ok();
                                }
                            }
                        } else {
                            stack.push(child.clone());
                        }
                    }
                    ch = child.next_sibling();
                }
            }
        }
    });
}
bar_overlay.set_child(Some(&bar_bg));
{
    let bg_poll = bar_bg.clone();
    let _last_w_stamp = Rc::new(RefCell::new(glass::bar_wall_stamp()));
    {
        let bg_init = bg_poll.clone();
        gtk4::glib::timeout_add_local_once(Duration::from_millis(120), move || {
            bg_init.queue_draw();
        });
    }
    let last_sig = Rc::new(RefCell::new(String::new()));
    let wall_tick = Rc::new(Cell::new(0u32));
    let cached_wstamp = Rc::new(RefCell::new(glass::bar_wall_stamp()));
    bg_poll.add_tick_callback(move |bg_w, _| {
        let wt = wall_tick.get().wrapping_add(1);
        wall_tick.set(wt);
        if wt % 45 == 0 {
            *cached_wstamp.borrow_mut() = glass::bar_wall_stamp();
        }
        let mut sig = cached_wstamp.borrow().clone();
        if let Some(ov) = bg_w.parent() {
            let mut st = vec![ov];
            while let Some(nd) = st.pop() {
                let mut ch = nd.first_child();
                while let Some(c) = ch {
                    if c.is_visible() && &c != bg_w.upcast_ref::<gtk4::Widget>() {
                        if false {
                            if let Some(b) = c.compute_bounds(bg_w) {
                                sig.push_str(&format!("|{:.1},{:.1},{:.1}x{:.1}", b.x(), b.y(), b.width(), b.height()));
                            }
                        } else {
                            st.push(c.clone());
                        }
                    }
                    ch = c.next_sibling();
                }
            }
        }
        if *last_sig.borrow() != sig {
            *last_sig.borrow_mut() = sig;
            bg_w.queue_draw();
        }
        gtk4::glib::ControlFlow::Continue
    });
}
bar_overlay.add_overlay(&bar_box);
win.set_child(Some(&bar_overlay));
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
                if c.dot_pos >= 4 { w.set_visible(false); return; } else { w.set_visible(true); }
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

        isl_win.set_visible(init_cfg.titlebars && init_cfg.dot_pos < 4);
        if init_cfg.titlebars && init_cfg.dot_pos < 4 {
            isl_win.present();
        }

        launcher::mount(app);
        // cc::mount(app);
        dn_pill.set_visible(init_cfg.show_net);
        up_pill.set_visible(init_cfg.show_net);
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
let cur_tb = read_bar_cfg(); isl_win.set_visible(has_focused_win && cur_tb.titlebars && cur_tb.dot_pos < 4);
let pins = load_pinned_apps();
if *prev_ws.borrow() != ws_list {
*prev_ws.borrow_mut() = ws_list.clone();
let mut outputs: Vec<String> = Vec::new();
for w in &ws_list {
    if !outputs.contains(&w.output) { outputs.push(w.output.clone()); }
}
// Put the currently focused monitor first
if let Some(foc_out) = ws_list.iter().find(|w| w.focused).map(|w| w.output.clone()) {
    if let Some(pos) = outputs.iter().position(|o| o == &foc_out) {
        let first = outputs.remove(pos);
        outputs.insert(0, first);
    }
}
let multi_mon = outputs.len() > 1;

for container in [&ws_bar_c, &ws_dock_c] {
    while let Some(c) = container.first_child() { container.remove(&c); }
    if ws_list.len() > 7 {
        let active_ws = ws_list.iter().find(|w| w.focused).or_else(|| ws_list.iter().find(|w| w.active));
        let active_lbl = active_ws.map(|w| if w.name.is_empty() { w.idx.to_string() } else { w.name.clone() }).unwrap_or_else(|| "1".into());
        let any_urgent = ws_list.iter().any(|w| w.urgent);
        let badge = Button::with_label(&format!("{} / {}", active_lbl, ws_list.len()));
        badge.add_css_class("nb-ws-pill");
        badge.add_css_class("focused");
        if any_urgent { badge.add_css_class("urgent"); }
        badge.set_can_focus(false);
        badge.set_valign(Align::Center);
        badge.set_tooltip_text(Some("Click to switch workspace or scroll"));
        let ws_snapshot = ws_list.clone();
        badge.connect_clicked(move |btn| {
            let pop = Popover::new();
            pop.add_css_class("tray-pop");
            pop.set_parent(btn);
            pop.set_has_arrow(false);
            pop.set_offset(0, -10);
            let grid = GtkBox::new(Orientation::Horizontal, 4);
            grid.add_css_class("tray-menu-box");
            for w in &ws_snapshot {
                let lbl = if w.name.is_empty() { w.idx.to_string() } else { format!("{}:{}", w.idx, w.name) };
                let wb = Button::with_label(&lbl);
                wb.add_css_class("tray-menu-btn");
                if w.focused || w.active { wb.add_css_class("tray-checked"); }
                let idx_s = w.idx.to_string();
                let out_s = w.output.clone();
                let p_c = pop.clone();
                wb.connect_clicked(move |_| {
                    niri_action(&["focus-monitor", &out_s]);
                    niri_action(&["focus-workspace", &idx_s]);
                    p_c.popdown();
                });
                grid.append(&wb);
            }
            pop.set_child(Some(&grid));
            pop.popup();
        });
        container.append(&badge);
    } else {
        for (oi, out_name) in outputs.iter().enumerate() {
            if oi > 0 {
                let sep = GtkBox::new(Orientation::Vertical, 0);
                sep.add_css_class("nb-ws-sep");
                sep.set_valign(Align::Center);
                container.append(&sep);
            }
            let mon_ws: Vec<&WsInfo> = ws_list.iter().filter(|w| &w.output == out_name).collect();
            for ws in mon_ws {
                let b = Button::new();
                b.add_css_class("nb-ws-pill");
                b.set_can_focus(false);
                b.set_valign(Align::Center);
                if ws.focused {
                    b.add_css_class("focused");
                } else if ws.active {
                    b.add_css_class("secondary-active");
                } else if ws.win_count > 0 {
                    b.add_css_class("occupied");
                }
                if ws.urgent { b.add_css_class("urgent"); }
                if multi_mon {
                    b.set_tooltip_text(Some(&format!("{} • Workspace {}", ws.output, ws.idx)));
                }
                let idx_str = ws.idx.to_string();
                let out_str = ws.output.clone();
b.connect_clicked(move |_btn| {
if multi_mon {
niri_action(&["focus-monitor", &out_str]);
}
niri_action(&["focus-workspace", &idx_str]);
});
container.append(&b);
}
}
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
}            // Update Full Bar running windows pill (active workspace only)
            let cur_ws_id = win_list.iter().find(|w| w.focused).map(|w| w.ws_id).unwrap_or(0);
            let ws_wins: Vec<&WinInfo> = win_list.iter().filter(|w| cur_ws_id == 0 || w.ws_id == cur_ws_id).collect();
            task_bar_c.set_visible(!ws_wins.is_empty());
            while let Some(c) = task_bar_c.first_child() { task_bar_c.remove(&c); }
            for w in ws_wins {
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
let op_prov = CssProvider::new();
if let Some(d) = Display::default() {
    gtk4::style_context_add_provider_for_display(&d, &op_prov, gtk4::STYLE_PROVIDER_PRIORITY_USER + 1);
}
let op_css_path = format!("{}/.config/lizard-shell/opacity.css", std::env::var("HOME").unwrap_or_default());
if let Ok(oc) = fs::read_to_string(&op_css_path) { op_prov.load_from_data(&oc); }
    apply_theme_css(&dyn_prov, &read_bar_cfg());
    bar_box.queue_draw();
let mut op_css_mtime = fs::metadata(&op_css_path).and_then(|m| m.modified()).ok();
let theme_css_path = format!("{}/.config/lizard-shell/colors.css",
    std::env::var("HOME").unwrap_or_default());
let mut theme_css_mtime = fs::metadata(&theme_css_path)
    .and_then(|m| m.modified()).ok();

glib::timeout_add_local(Duration::from_millis(300), move || {
let current_mtime = fs::metadata(&theme_css_path)
    .and_then(|m| m.modified()).ok();

let cur_op_mtime = fs::metadata(&op_css_path).and_then(|m| m.modified()).ok();
if cur_op_mtime != op_css_mtime {
    op_css_mtime = cur_op_mtime;
    if let Ok(oc) = fs::read_to_string(&op_css_path) { op_prov.load_from_data(&oc); }
    apply_theme_css(&dyn_prov, &read_bar_cfg());
    bar_box.queue_draw();
}
if current_mtime != theme_css_mtime {
    theme_css_mtime = current_mtime;
    let cfg = read_bar_cfg();
    apply_theme_css(&dyn_prov, &cfg);
    *viz_color.borrow_mut() = cfg.blue.clone();
    bar_box.queue_draw();
}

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
|| prev_cfg.borrow().show_net != cfg.show_net
|| prev_cfg.borrow().show_sys != cfg.show_sys
|| prev_cfg.borrow().win_gaps != cfg.win_gaps
|| prev_cfg.borrow().win_struts != cfg.win_struts;
*prev_cfg.borrow_mut() = cfg.clone();

apply_theme_css(&dyn_prov, &cfg);
                *viz_color.borrow_mut() = cfg.blue.clone();
                bar_box.queue_draw();
                if let Some(p) = make_svg_icon(ONEUI_APPS_SVG, &cfg.blue, cfg.task_icon_sz).paintable() { launcher_ico.set_paintable(Some(&p)); }
                if let Some(p) = make_svg_icon(CPU_SVG, &cfg.blue, cfg.sys_icon_sz).paintable() { cpu_ico.set_paintable(Some(&p)); }
                if let Some(p) = make_svg_icon(RAM_SVG, &cfg.blue, cfg.sys_icon_sz).paintable() { mem_ico.set_paintable(Some(&p)); }
                if let Some(p) = make_svg_icon(CC_SVG, &cfg.blue, cfg.sys_icon_sz).paintable() { cc_ico.set_paintable(Some(&p)); }
                if let Some(p) = make_svg_icon(DND_SVG, &cfg.blue, cfg.sys_icon_sz).paintable() { dnd_ico.set_paintable(Some(&p)); }
                let h_scale = (cfg.bar_h as f32 / 41.0).clamp(0.80, 1.35);
                let eff_sys_ico = ((cfg.sys_icon_sz as f32 * h_scale).round() as i32).clamp(11, 22);
                                vol_ico.set_pixel_size(eff_sys_ico);
                dev_ico.set_pixel_size(eff_sys_ico);
                bt_ico.set_pixel_size(eff_sys_ico);
                mic_ico.set_pixel_size(eff_sys_ico);
                loc_ico.set_pixel_size(eff_sys_ico);
                bat_ico.set_pixel_size(eff_sys_ico);
                night_ico.set_pixel_size(eff_sys_ico);
                dnd_ico.set_pixel_size(eff_sys_ico);
                viz_area.set_content_width(cfg.viz_w);
                if let Some(img) = btn_cc.child().and_downcast::<GtkImage>() { img.set_pixel_size(cfg.sys_icon_sz); }
if mode_changed {
apply_mode(&cfg);
apply_isl_corner(&cfg);
}
dn_pill.set_visible(cfg.show_net);
up_pill.set_visible(cfg.show_net);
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
let mem_pct = read_mem_pct();
{
    let cv = cpu_pct as f64;
    if (*cpu_pct_state.borrow() - cv).abs() > 0.4 {
        *cpu_pct_state.borrow_mut() = cv;
        cpu_da.queue_draw();
    }
    cpu_pill.set_tooltip_text(Some(&format!("CPU: {}%", cpu_pct)));

    let mv = mem_pct as f64;
    if (*mem_pct_state.borrow() - mv).abs() > 0.4 {
        *mem_pct_state.borrow_mut() = mv;
        mem_da.queue_draw();
    }
    mem_pill.set_tooltip_text(Some(&format!("RAM: {}%", mem_pct)));
}
let now = Instant::now();
let cur_net = read_net_bytes();
let mut prev_n = prev_net.borrow_mut();
match (prev_n.0, cur_net) {
(Some((rx1, tx1)), Some((rx2, tx2))) => {
    let secs = now.duration_since(prev_n.1).as_secs_f64().max(0.2);
    let up_bps = tx2.saturating_sub(tx1) as f64 / secs;
    let dn_bps = rx2.saturating_sub(rx1) as f64 / secs;
    {
        let mut s = net_rings_state.borrow_mut();
        s.0 = dn_bps;
        s.1 = up_bps;
        s.2 = true;
    }
    dn_ring.queue_draw();
    up_ring.queue_draw();
    dn_pill.set_tooltip_text(Some(&format!("Download: ↓ {}", fmt_rate(dn_bps))));
    up_pill.set_tooltip_text(Some(&format!("Upload: ↑ {}", fmt_rate(up_bps))));
}
(_, None) => {
    {
        let mut s = net_rings_state.borrow_mut();
        s.0 = 0.0;
        s.1 = 0.0;
        s.2 = false;
    }
    dn_ring.queue_draw();
    up_ring.queue_draw();
    dn_pill.set_tooltip_text(Some("Download: Offline"));
    up_pill.set_tooltip_text(Some("Upload: Offline"));
}
_ => {}
}
*prev_n = (cur_net, now);
let mprops = read_mod_props();
let (vol, muted) = read_volume();
{
    let mut vst = vol_tri_state.borrow_mut();
    if vst.0 != vol || vst.1 != muted {
        vst.0 = vol;
        vst.1 = muted;
        vol_da.queue_draw();
    }
}
if muted || vol == 0 {
    vol_pill.set_tooltip_text(Some("Volume: Muted (Click to unmute)"));
} else {
    vol_pill.set_tooltip_text(Some(&format!("Volume: {}%", vol)));
}
                let playing = active_music_title().is_some();
                audio_active_flag.store(playing, std::sync::atomic::Ordering::Relaxed);
                music_pill.set_visible(playing && cfg.show_visualizer);

                if let Some((d_lbl, d_tip, is_usb)) = scan_external_devices() {
                    dev_is_usb.set(is_usb);
                    if let Some(p) = make_svg_icon(if is_usb { USB_SVG } else { BT_SVG }, &cfg.blue, 14).paintable() { dev_ico.set_paintable(Some(&p)); }
                    dev_lbl.set_text(&d_lbl);
                    dev_pill.set_tooltip_text(Some(&d_tip));
                    dev_pill.set_visible(true);
                } else {
                    dev_pill.set_visible(false);
                }
                center_title.set_max_width_chars(mprops.app_max_chars);
                clock_lbl.set_text(&format_clock_custom(&mprops));
                if bt_pill.parent().is_some() {
                    let (on, txt) = read_bt_status();
                    if let Some(p) = make_svg_icon(BT_SVG, if on { &cfg.blue } else { &cfg.text }, 14).paintable() { bt_ico.set_paintable(Some(&p)); }
                    bt_ico.set_opacity(if on { 1.0 } else { 0.45 });
                    bt_pill.set_tooltip_text(Some(&format!("Bluetooth: {}", txt)));
                }
                if mic_pill.parent().is_some() {
                    let (mp, mm) = read_mic_status();
                    if let Some(p) = make_svg_icon(if mm { MIC_MUTE_SVG } else { MIC_SVG }, if mm { &cfg.red } else { &cfg.blue }, 14).paintable() { mic_ico.set_paintable(Some(&p)); }
                    mic_pill.set_tooltip_text(Some(&if mm { "Microphone: Muted".into() } else { format!("Microphone: {}%", mp) }));
                }
                if loc_pill.parent().is_some() {
                    let on = is_proc_running("geoclue");
                    if let Some(p) = make_svg_icon(LOC_SVG, if on { &cfg.blue } else { &cfg.text }, 14).paintable() { loc_ico.set_paintable(Some(&p)); }
                    loc_ico.set_opacity(if on { 1.0 } else { 0.45 });
                    loc_pill.set_tooltip_text(Some(if on { "Location: Active" } else { "Location: Off" }));
                }
                if bat_pill.parent().is_some() {
                    let (bp, _bc, hb) = read_bat_status();
                    if !hb {
                        if let Some(p) = make_svg_icon(AC_SVG, &cfg.blue, 14).paintable() { bat_ico.set_paintable(Some(&p)); }
                        bat_ico.set_hexpand(true);
                        bat_lbl.set_visible(false);
                        bat_pill.add_css_class("nb-circle-pill");
                        bat_pill.set_tooltip_text(Some("Power: AC Connected"));
                    } else {
                        if let Some(p) = make_svg_icon(BAT_SVG, &cfg.blue, 14).paintable() { bat_ico.set_paintable(Some(&p)); }
                        bat_ico.set_hexpand(false);
                        bat_lbl.set_text(&format!("{}%", bp));
                        bat_lbl.set_visible(true);
                        bat_pill.remove_css_class("nb-circle-pill");
                        bat_pill.set_tooltip_text(Some(&format!("Battery: {}%", bp)));
                    }
                }
                if night_pill.parent().is_some() {
                    let on = is_proc_running("wlsunset") || is_proc_running("gammastep");
                    if let Some(p) = make_svg_icon(NIGHT_SVG, if on { &cfg.blue } else { &cfg.text }, 14).paintable() { night_ico.set_paintable(Some(&p)); }
                    night_ico.set_opacity(if on { 1.0 } else { 0.45 });
                    night_pill.set_tooltip_text(Some(if on { "Night Light: On" } else { "Night Light: Off" }));
                }
                if dnd_pill.parent().is_some() {
                    let on = Path::new(&format!("{}/.cache/niri-dnd", std::env::var("HOME").unwrap_or_default())).exists();
                    if on { dnd_pill.add_css_class("nb-clock-pill"); dnd_ico.set_opacity(1.0); }
                    else { dnd_pill.remove_css_class("nb-clock-pill"); dnd_ico.set_opacity(0.55); }
                }
}
glib::ControlFlow::Continue
});
    });
    app.run();
}
