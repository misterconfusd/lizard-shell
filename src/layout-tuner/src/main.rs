use gtk4::gdk::Display;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CheckButton, CssProvider, DropDown,
    EventControllerKey, GestureClick, Grid, Label, Orientation, Scale, Stack, StackSwitcher,
    StackTransitionType, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use serde_json::{json, Value};
use std::{
    cell::{Cell, RefCell},
    fs,
    process::{Command, Stdio},
    rc::Rc,
    time::Duration,
};

const STATIC_CSS: &str = "
window.lt-backdrop { background-color: rgba(0, 0, 0, 0.25); }
.lt-win { border-radius: 12px; padding: 18px; }
.lt-title { font-weight: bold; font-size: 12pt; }
.lt-card { background-color: rgba(255, 255, 255, 0.06); border-radius: 10px; padding: 12px 14px; }
.lt-val { font-weight: bold; min-width: 46px; }
.lt-btn { background-color: rgba(255, 255, 255, 0.09); border-radius: 8px; padding: 7px 13px; border: none; font-weight: bold; }
.lt-btn:hover { background-color: rgba(255, 255, 255, 0.16); }
stackswitcher { background: rgba(255, 255, 255, 0.06); border-radius: 10px; padding: 4px; }
stackswitcher button { border-radius: 7px; padding: 6px 10px; margin: 0; background: transparent; border: none; box-shadow: none; outline: none; }
stackswitcher button:checked { font-weight: bold; }
scale trough { min-height: 14px; border-radius: 7px; background-color: rgba(255, 255, 255, 0.14); }
scale highlight { min-height: 14px; border-radius: 7px; }
scale slider { min-width: 0px; min-height: 0px; margin: 0; padding: 0; background: transparent; border: none; box-shadow: none; }
";

// Zone values: 0 = Left, 1 = Center, 2 = Right, 3 = Hidden
#[derive(Clone, Copy)]
struct LayoutCfg {
    // Tab 1: Windows & Motion (Niri)
    win_r: i32, win_bw: i32, win_gaps: i32, win_struts: i32,
    anim_on: bool, anim_slowdown: i32, titlebars: bool,
    hot_corners: bool, focus_follows_mouse: bool, always_center: bool,
    // Tab 2: Bar Geometry (Waybar)
    bar_pos: u32, bar_h: i32, bar_r: i32, bar_bw: i32, bar_pad: i32,
    bar_margin_v: i32, bar_margin_h: i32, bar_mod_r: i32, bar_pill_r: i32,
    // Tab 3: Module Placements (0=Left, 1=Center, 2=Right, 3=Hidden)
    z_launcher: u32, z_ws: u32, z_taskbar: u32, z_win_title: u32,
    z_clock: u32, z_media: u32, z_net: u32, z_audio: u32,
    z_sys: u32, z_bat: u32, z_bright: u32, z_tray: u32,
    // Tab 4: Deep Per-Module Tweaks
    clock_fmt: u32,      // 0=24h+Date, 1=12h+Date, 2=24h+Sec, 3=TimeOnly
    tb_icon_size: i32,   // 12..=24
    tb_show_title: bool, // false={icon}, true={icon} {title}
    net_fmt: u32,        // 0=Up/Down Speed, 1=SSID+Signal, 2=IP Address
    aud_fmt: u32,        // 0=VOL %, 1=Icon + %
    aud_step: i32,       // 1..=10
    sys_interval: i32,   // 1..=10 sec
    mem_gib: bool,       // false=%, true=GiB
    tray_icon_size: i32, // 12..=22
    // Tab 5: Popups, CC & GTK/Qt Apps
    rofi_pos: u32, mako_pos: u32, cc_side: u32,
    pop_r: i32, pop_bw: i32, pop_pad: i32, mako_w: i32, mako_timeout: i32, term_pad: i32,
    app_win_r: i32, app_card_r: i32, app_btn_r: i32, app_bw: i32, app_pad: i32, app_sb: i32,
}

impl Default for LayoutCfg {
    fn default() -> Self {
        Self {
            win_r: 10, win_bw: 2, win_gaps: 5, win_struts: 0,
            anim_on: true, anim_slowdown: 100, titlebars: false,
            hot_corners: false, focus_follows_mouse: false, always_center: false,
            bar_pos: 0, bar_h: 43, bar_r: 14, bar_bw: 2, bar_pad: 6,
            bar_margin_v: 5, bar_margin_h: 5, bar_mod_r: 8, bar_pill_r: 14,
            z_launcher: 0, z_ws: 0, z_taskbar: 0, z_win_title: 3,
            z_clock: 2, z_media: 3, z_net: 2, z_audio: 2,
            z_sys: 2, z_bat: 3, z_bright: 3, z_tray: 2,
            clock_fmt: 0, tb_icon_size: 16, tb_show_title: false,
            net_fmt: 0, aud_fmt: 0, aud_step: 5, sys_interval: 3, mem_gib: false, tray_icon_size: 14,
            rofi_pos: 0, mako_pos: 0, cc_side: 0,
            pop_r: 10, pop_bw: 2, pop_pad: 14, mako_w: 240, mako_timeout: 2500, term_pad: 15,
            app_win_r: 10, app_card_r: 10, app_btn_r: 8, app_bw: 1, app_pad: 8, app_sb: 6,
        }
    }
}

fn spawn_sh(cmd: &str) {
    let _ = Command::new("bash").args(["-c", cmd]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}
fn extract_hex(s: &str) -> Option<String> {
    let idx = s.find('#')?;
    let hex: String = s[idx..].chars().take(7).collect();
    if hex.len() == 7 && hex[1..].chars().all(|c| c.is_ascii_hexdigit()) { Some(hex) } else { None }
}
fn read_colors() -> (String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let (mut bg, mut fg, mut acc, mut brd) = ("#100d14".into(), "#e8e0ea".into(), "#dbb8ff".into(), "#424655".into());
    if let Ok(txt) = fs::read_to_string(format!("{}/.config/waybar/colors.css", home)) {
        for line in txt.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                if let Some(hex) = extract_hex(line) {
                    match p[1] { "base" | "bg" => bg = hex, "text" => fg = hex, "blue" => acc = hex, "border" => brd = hex, _ => {} }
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
                        "anim_on" => c.anim_on = b, "titlebars" => c.titlebars = b,
                        "hot_corners" => c.hot_corners = b, "focus_follows_mouse" => c.focus_follows_mouse = b, "always_center" => c.always_center = b,
                        "tb_show_title" => c.tb_show_title = b, "mem_gib" => c.mem_gib = b,
                        _ => {}
                    }
                } else if let Ok(n) = val.parse::<i32>() {
                    match k.trim() {
                        "win_r" => c.win_r = n, "win_bw" => c.win_bw = n, "win_gaps" => c.win_gaps = n, "win_struts" => c.win_struts = n, "anim_slowdown" => c.anim_slowdown = n,
                        "bar_pos" => c.bar_pos = n as u32, "bar_h" => c.bar_h = n, "bar_r" => c.bar_r = n, "bar_bw" => c.bar_bw = n, "bar_pad" => c.bar_pad = n,
                        "bar_margin_v" => c.bar_margin_v = n, "bar_margin_h" => c.bar_margin_h = n, "bar_mod_r" => c.bar_mod_r = n, "bar_pill_r" => c.bar_pill_r = n,
                        "z_launcher" => c.z_launcher = n as u32, "z_ws" => c.z_ws = n as u32, "z_taskbar" => c.z_taskbar = n as u32, "z_win_title" => c.z_win_title = n as u32,
                        "z_clock" => c.z_clock = n as u32, "z_media" => c.z_media = n as u32, "z_net" => c.z_net = n as u32, "z_audio" => c.z_audio = n as u32,
                        "z_sys" => c.z_sys = n as u32, "z_bat" => c.z_bat = n as u32, "z_bright" => c.z_bright = n as u32, "z_tray" => c.z_tray = n as u32,
                        "clock_fmt" => c.clock_fmt = n as u32, "tb_icon_size" => c.tb_icon_size = n, "net_fmt" => c.net_fmt = n as u32,
                        "aud_fmt" => c.aud_fmt = n as u32, "aud_step" => c.aud_step = n, "sys_interval" => c.sys_interval = n, "tray_icon_size" => c.tray_icon_size = n,
                        "rofi_pos" => c.rofi_pos = n as u32, "mako_pos" => c.mako_pos = n as u32, "cc_side" => c.cc_side = n as u32,
                        "pop_r" => c.pop_r = n, "pop_bw" => c.pop_bw = n, "pop_pad" => c.pop_pad = n, "mako_w" => c.mako_w = n, "mako_timeout" => c.mako_timeout = n, "term_pad" => c.term_pad = n,
                        "app_win_r" => c.app_win_r = n, "app_card_r" => c.app_card_r = n, "app_btn_r" => c.app_btn_r = n, "app_bw" => c.app_bw = n, "app_pad" => c.app_pad = n, "app_sb" => c.app_sb = n,
                        _ => {}
                    }
                }
            }
        }
    }
    c
}

fn parse_jsonc(raw: &str) -> Option<Value> {
    let mut clean = String::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") { continue; }
        clean.push_str(line);
        clean.push('\n');
    }
    // Strip trailing commas before } or ]
    let mut out = String::with_capacity(clean.len());
    let chars: Vec<char> = clean.chars().collect();
    for i in 0..chars.len() {
        if chars[i] == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() { j += 1; }
            if j < chars.len() && (chars[j] == '}' || chars[j] == ']') { continue; }
        }
        out.push(chars[i]);
    }
    serde_json::from_str(&out).ok()
}

fn apply_all_geometry(c: LayoutCfg) {
    let home = std::env::var("HOME").unwrap_or_default();
    let _ = fs::write(
        format!("{}/.cache/layout-tuner.conf", home),
        format!(
            "win_r={}\nwin_bw={}\nwin_gaps={}\nwin_struts={}\nanim_on={}\nanim_slowdown={}\ntitlebars={}\nhot_corners={}\nfocus_follows_mouse={}\nalways_center={}\nbar_pos={}\nbar_h={}\nbar_r={}\nbar_bw={}\nbar_pad={}\nbar_margin_v={}\nbar_margin_h={}\nbar_mod_r={}\nbar_pill_r={}\nz_launcher={}\nz_ws={}\nz_taskbar={}\nz_win_title={}\nz_clock={}\nz_media={}\nz_net={}\nz_audio={}\nz_sys={}\nz_bat={}\nz_bright={}\nz_tray={}\nclock_fmt={}\ntb_icon_size={}\ntb_show_title={}\nnet_fmt={}\naud_fmt={}\naud_step={}\nsys_interval={}\nmem_gib={}\ntray_icon_size={}\nrofi_pos={}\nmako_pos={}\ncc_side={}\npop_r={}\npop_bw={}\npop_pad={}\nmako_w={}\nmako_timeout={}\nterm_pad={}\napp_win_r={}\napp_card_r={}\napp_btn_r={}\napp_bw={}\napp_pad={}\napp_sb={}\n",
            c.win_r, c.win_bw, c.win_gaps, c.win_struts, c.anim_on, c.anim_slowdown, c.titlebars, c.hot_corners, c.focus_follows_mouse, c.always_center,
            c.bar_pos, c.bar_h, c.bar_r, c.bar_bw, c.bar_pad, c.bar_margin_v, c.bar_margin_h, c.bar_mod_r, c.bar_pill_r,
            c.z_launcher, c.z_ws, c.z_taskbar, c.z_win_title, c.z_clock, c.z_media, c.z_net, c.z_audio, c.z_sys, c.z_bat, c.z_bright, c.z_tray,
            c.clock_fmt, c.tb_icon_size, c.tb_show_title, c.net_fmt, c.aud_fmt, c.aud_step, c.sys_interval, c.mem_gib, c.tray_icon_size,
            c.rofi_pos, c.mako_pos, c.cc_side, c.pop_r, c.pop_bw, c.pop_pad, c.mako_w, c.mako_timeout, c.term_pad,
            c.app_win_r, c.app_card_r, c.app_btn_r, c.app_bw, c.app_pad, c.app_sb
        ),
    );

    // 1. Niri (Windows, Titlebars, Animations, Hot Corners, Focus, Struts)
    let niri_p = format!("{}/.config/niri/config.kdl", home);
    if let Ok(txt) = fs::read_to_string(&niri_p) {
        let has_gestures = txt.lines().any(|l| l.trim() == "gestures {");
        let mut out = Vec::new();
        out.push("prefer-no-csd".into());
        let (mut in_border, mut saw_width, mut in_struts, mut skip_hc, mut in_anim) = (false, false, false, false, false);
        for line in txt.lines() {
            let t = line.trim();
            if t == "prefer-no-csd" { continue; }
            if skip_hc { if t == "}" { skip_hc = false; } continue; }
            if t == "hot-corners {" { skip_hc = true; continue; }
            if t.starts_with("focus-follows-mouse") || t.starts_with("always-center-single-column") { continue; }
            if t == "gestures {" {
                out.push(line.to_string());
                out.push(if c.hot_corners { "    hot-corners {\n        top-left\n    }".into() } else { "    hot-corners {\n        off\n    }".into() });
            } else if t == "input {" {
                out.push(line.to_string());
                if c.focus_follows_mouse { out.push("    focus-follows-mouse max-scroll-amount=\"10%\"".into()); }
            } else if t == "layout {" {
                out.push(line.to_string());
                let top_s = if c.bar_pos == 1 { c.win_struts - c.bar_margin_v } else { c.win_struts };
                let bot_s = if c.bar_pos == 0 { c.win_struts - c.bar_margin_v } else { c.win_struts };
                out.push(format!("    struts {{\n        left {}\n        right {}\n        top {}\n        bottom {}\n    }}", c.win_struts, c.win_struts, top_s, bot_s));
                if c.always_center { out.push("    always-center-single-column".into()); }
            } else if t == "animations {" {
                in_anim = true; out.push(line.to_string());
                if !c.anim_on { out.push("    off".into()); }
                out.push(format!("    slowdown {:.2}", c.anim_slowdown as f64 / 100.0));
            } else if in_anim && (t == "off" || t.starts_with("slowdown ")) {
                continue;
            } else if in_anim && t == "}" {
                in_anim = false; out.push(line.to_string());
            } else if t.starts_with("gaps ") { out.push(format!("    gaps {}", c.win_gaps)); }
            else if t.starts_with("geometry-corner-radius ") { out.push(format!("    geometry-corner-radius {}", c.win_r)); }
            else if t == "border {" { in_border = true; saw_width = false; out.push(line.to_string()); }
            else if in_border && t.starts_with("width ") { saw_width = true; out.push(format!("        width {}", c.win_bw)); }
            else if in_border && t == "}" {
                if !saw_width { out.push(format!("        width {}", c.win_bw)); }
                in_border = false; out.push(line.to_string());
            } else if t == "struts {" {
                in_struts = true;
            } else if in_struts && t == "}" { in_struts = false; }
            else if !in_struts { out.push(line.to_string()); }
        }
        if !has_gestures {
            out.push(if c.hot_corners { "gestures {\n    hot-corners {\n        top-left\n    }\n}".into() } else { "gestures {\n    hot-corners {\n        off\n    }\n}".into() });
        }
        let _ = fs::write(&niri_p, out.join("\n").trim_end().to_string() + "\n");
    }
    // 2. Waybar (JSON Structural Zone Placement + 4 New Modules + Deep Per-Module Tweaks)
    let wb_cfg = format!("{}/.config/waybar/config.jsonc", home);
    if let Ok(raw) = fs::read_to_string(&wb_cfg) {
        if let Some(mut root) = parse_jsonc(&raw) {
            if let Some(obj) = root.as_object_mut() {
                obj.insert("position".into(), json!(if c.bar_pos == 1 { "top" } else { "bottom" }));
                obj.insert("height".into(), json!(c.bar_h));
                obj.insert("margin-top".into(), json!(c.bar_margin_v));
                obj.insert("margin-bottom".into(), json!(c.bar_margin_v));
                obj.insert("margin-left".into(), json!(c.bar_margin_h));
                obj.insert("margin-right".into(), json!(c.bar_margin_h));

                let mut zones: [Vec<&str>; 3] = [Vec::new(), Vec::new(), Vec::new()];
                if c.z_launcher < 3 && c.z_ws == c.z_launcher {
                    zones[c.z_launcher as usize].push("group/nav-pill");
                } else {
                    if c.z_launcher < 3 { zones[c.z_launcher as usize].push("custom/launcher"); }
                    if c.z_ws < 3 { zones[c.z_ws as usize].push("niri/workspaces"); }
                }
                let items = [
                    (c.z_taskbar, vec!["wlr/taskbar"]),
                    (c.z_win_title, vec!["niri/window"]),
                    (c.z_media, vec!["mpris"]),
                    (c.z_net, vec!["network"]),
                    (c.z_audio, vec!["pulseaudio"]),
                    (c.z_sys, vec!["cpu", "memory"]),
                    (c.z_bat, vec!["battery"]),
                    (c.z_bright, vec!["backlight"]),
                    (c.z_tray, vec!["tray"]),
                ];
                for (z, mods) in items {
                    if z < 3 { zones[z as usize].extend(mods); }
                }
                if c.z_clock == 2 {
                    zones[2].push("group/clock-cc");
                } else {
                    if c.z_clock < 3 { zones[c.z_clock as usize].push("clock"); }
                    zones[2].push("custom/menu");
                }
                obj.insert("modules-left".into(), json!(zones[0]));
                obj.insert("modules-center".into(), json!(zones[1]));
                obj.insert("modules-right".into(), json!(zones[2]));

                // Deep Module Tweaks + 4 New Module Definitions
                let clk_str = match c.clock_fmt {
                    1 => "{:%a %b %d   %I:%M %p}",
                    2 => "{:%a %b %d   %H:%M:%S}",
                    3 => "{:%H:%M}",
                    _ => "{:%a %b %d   %H:%M}",
                };
                obj.insert("clock".into(), json!({ "format": clk_str, "tooltip-format": "<tt>{calendar}</tt>", "interval": if c.clock_fmt == 2 { 1 } else { 30 } }));

                let tb_fmt = if c.tb_show_title { "{icon} {title:.16}" } else { "{icon}" };
                obj.insert("wlr/taskbar".into(), json!({ "spacing": 6, "format": tb_fmt, "icon-size": c.tb_icon_size, "tooltip-format": "{title}", "on-click": "activate", "on-click-middle": "close", "ignore-list": ["waypaper"] }));

                let (nw_wifi, nw_eth) = match c.net_fmt {
                    1 => ("  {essid} {signalStrength}%", "    Ethernet"),
                    2 => ("  {ipaddr}", "    {ipaddr}"),
                    _ => ("{bandwidthUpBytes} UP  {bandwidthDownBytes} DN", "{bandwidthUpBytes} UP  {bandwidthDownBytes} DN"),
                };
                obj.insert("network".into(), json!({ "interface": "wlan0", "format-wifi": nw_wifi, "format-ethernet": nw_eth, "format-disconnected": "OFFLINE", "interval": if c.net_fmt == 0 { 1 } else { 5 }, "tooltip-format-wifi": "{essid}  {signalStrength}%" }));

                let (aud_f, aud_m) = if c.aud_fmt == 1 { ("  {volume}%", "  MUTED") } else { ("VOL {volume}%", "MUTED") };
                obj.insert("pulseaudio".into(), json!({ "format": aud_f, "format-muted": aud_m, "on-click": "pactl set-sink-mute @DEFAULT_SINK@ toggle", "on-click-right": "pavucontrol", "scroll-step": c.aud_step, "tooltip": false }));

                obj.insert("cpu".into(), json!({ "format": "CPU {usage}%", "interval": c.sys_interval, "tooltip": false }));
                let mem_f = if c.mem_gib { "MEM {used:0.1f}G" } else { "MEM {percentage}%" };
                obj.insert("memory".into(), json!({ "format": mem_f, "interval": c.sys_interval, "tooltip-format": "{used:0.1f} / {total:0.1f} GiB" }));
                obj.insert("tray".into(), json!({ "spacing": 6, "icon-size": c.tray_icon_size, "show-passive-items": false }));

                // 4 New Modules
                obj.insert("niri/window".into(), json!({ "format": "{title}", "max-length": 34, "separate-outputs": true }));
                obj.insert("mpris".into(), json!({ "format": "  {title} - {artist}", "format-paused": "  {title}", "max-length": 30, "on-click": "playerctl play-pause" }));
                obj.insert("battery".into(), json!({ "format": "  {capacity}%", "format-charging": "  {capacity}%", "interval": 15 }));
                obj.insert("backlight".into(), json!({ "format": "  {percent}%", "on-scroll-up": "brightnessctl s +5%", "on-scroll-down": "brightnessctl s 5%-" }));
            }
            if let Ok(pretty) = serde_json::to_string_pretty(&root) {
                let _ = fs::write(&wb_cfg, pretty + "\n");
            }
        }
    }

            let wb_geo = format!("{}/.config/waybar/geometry.css", home);
    let btn_sz = (c.bar_h - 14).clamp(24, 38);
    let inner_btn = (btn_sz - 4).max(20);
    let geo_css = format!(
        "/* Managed by layout-tuner */
window#waybar > box {{ border-radius: {}px; border: {}px solid @border; padding: 0 {}px; }}
#nav-pill, #taskbar, #clock-cc {{ min-height: {}px; border-radius: {}px; }}
#custom-launcher, #taskbar button, #custom-menu {{ min-width: {}px; min-height: {}px; border-radius: {}px; }}
#tray > widget {{ min-width: {}px; min-height: {}px; border-radius: {}px; }}
#network, #pulseaudio, #cpu, #memory, #battery, #backlight, #mpris, #window {{ min-height: {}px; border-radius: {}px; }}
",
        c.bar_r, c.bar_bw, c.bar_pad,
        btn_sz, c.bar_pill_r,
        inner_btn, inner_btn, c.bar_mod_r,
        btn_sz, btn_sz, c.bar_mod_r,
        btn_sz, c.bar_pill_r
    );
    let _ = fs::write(&wb_geo, geo_css);

    // 3. Rofi, Mako, Control Center, Foot & GTK/Qt Apps
    let rofi_p = format!("{}/.config/rofi/catppuccin.rasi", home);
    if let Ok(mut txt) = fs::read_to_string(&rofi_p) {
        let marker = "/* LAYOUT_TUNER_ROFI */";
        if let Some(idx) = txt.find(marker) { txt.truncate(idx); }
        let (loc, xoff, yoff) = match c.rofi_pos {
            1 => ("center", "0px", "0px"),
            2 => ("north west", "6px", "6px"),
            3 => ("north", "0px", "6px"),
            _ => ("south west", "5px", "0px"),
        };
        let rofi_override = format!(
            "\n{}\nwindow {{ location: {}; anchor: {}; x-offset: {}; y-offset: {}; border: {}px; border-radius: {}px; padding: {}px; }}\ninputbar, element, button {{ border-radius: {}px; padding: {}px {}px; }}\n",
            marker, loc, loc, xoff, yoff, c.pop_bw, c.pop_r, c.pop_pad, c.app_btn_r, c.app_pad, c.app_pad + 4
        );
        let _ = fs::write(&rofi_p, format!("{}{}", txt.trim_end(), rofi_override));
    }
    let mako_anchor = match c.mako_pos { 1 => "top-right", 2 => "bottom-right", 3 => "bottom-center", _ => "top-center" };
    for mp in [format!("{}/.config/mako/config", home), format!("{}/.config/matugen/templates/mako", home)] {
        if let Ok(txt) = fs::read_to_string(&mp) {
            let new_txt: Vec<String> = txt.lines().map(|l| {
                let t = l.trim();
                if t.starts_with("border-size=") { format!("border-size={}", c.pop_bw) }
                else if t.starts_with("border-radius=") { format!("border-radius={}", c.pop_r) }
                else if t.starts_with("padding=") { format!("padding={}", c.pop_pad) }
                else if t.starts_with("width=") { format!("width={}", c.mako_w) }
                else if t.starts_with("anchor=") { format!("anchor={}", mako_anchor) }
                else if t.starts_with("default-timeout=") && !l.starts_with(' ') { format!("default-timeout={}", c.mako_timeout) }
                else { l.to_string() }
            }).collect();
            let _ = fs::write(&mp, new_txt.join("\n") + "\n");
        }
    }
    let _ = fs::write(format!("{}/.cache/cc.side", home), if c.cc_side == 1 { "left" } else { "right" });

    for fp in [format!("{}/.config/foot/foot.ini", home), format!("{}/.config/matugen/templates/foot.ini", home)] {
        if let Ok(txt) = fs::read_to_string(&fp) {
            let new_txt: Vec<String> = txt.lines().map(|l| {
                if l.trim().starts_with("pad=") { format!("pad={}x{}", c.term_pad, c.term_pad) }
                else { l.to_string() }
            }).collect();
            let _ = fs::write(&fp, new_txt.join("\n") + "\n");
        }
    }

    let pad_v = (c.app_pad / 2).max(2);
    let gtk_geo = format!(
        "/* LAYOUT_TUNER_OVERRIDE */
decoration, window.csd, window.background, headerbar, popover > contents, .cc-card, .ts-win, .lt-win {{ border-radius: {}px; border-width: {}px; }}
window.popup decoration, menu, .menu, .context-menu {{ border-radius: {}px; border-width: {}px; margin: 2px; }}
frame > border, .card, .cc-drawer, .cc-slider-card, .cc-notif-card, .ts-card, .lt-card {{ border-radius: {}px; padding: {}px; border-width: {}px; }}
button, entry, combobox, spinbutton, row, .cc-tile, .cc-dev-btn, .cc-mgr-btn, .cc-power-btn, .cc-notif-item, .ts-btn, .lt-btn {{ border-radius: {}px; padding: {}px {}px; }}
scrollbar slider {{ min-width: {}px; min-height: {}px; border-radius: {}px; }}
",
        c.app_win_r, c.app_bw, c.app_win_r, c.app_bw, c.app_card_r, c.app_pad + 4, c.app_bw,
        c.app_btn_r, pad_v, c.app_pad + 2, c.app_sb, c.app_sb, c.app_sb / 2
    );
    for gp in [format!("{}/.config/gtk-3.0/gtk.css", home), format!("{}/.config/gtk-4.0/gtk.css", home)] {
        let mut base = fs::read_to_string(&gp).unwrap_or_default();
        if let Some(idx) = base.find("/* LAYOUT_TUNER_OVERRIDE */") { base.truncate(idx); }
        let _ = fs::write(&gp, format!("{}\n{}", base.trim_end(), gtk_geo));
    }

    let qt_qss = format!(
        "/* LAYOUT_TUNER_QT */
QMainWindow, QDialog, QMenu {{ border-radius: {}px; border-width: {}px; }}
QFrame, QGroupBox {{ border-radius: {}px; border-width: {}px; padding: {}px; }}
QPushButton, QLineEdit, QComboBox, QSpinBox, QTabBar::tab {{ border-radius: {}px; padding: {}px {}px; border-width: {}px; }}
QScrollBar:vertical {{ width: {}px; }} QScrollBar:horizontal {{ height: {}px; }}
QScrollBar::handle {{ border-radius: {}px; min-height: 20px; }}
",
c.app_win_r, c.app_bw, c.app_card_r, c.app_bw, c.app_pad + 4,
c.app_btn_r, pad_v, c.app_pad + 2, c.app_bw, c.app_sb, c.app_sb, c.app_sb / 2
);
for qp in [format!("{}/.config/qt5ct/qss/graphite-dynamic.qss", home), format!("{}/.config/qt6ct/qss/graphite-dynamic.qss", home)] {
if let Ok(mut base) = fs::read_to_string(&qp) {
if let Some(idx) = base.find("/* LAYOUT_TUNER_QT */") { base.truncate(idx); }
let _ = fs::write(&qp, format!("{}\n{}", base.trim_end(), qt_qss));
}
}
spawn_sh("niri msg action load-config-file; pkill -x waybar; waybar >/dev/null 2>&1 & makoctl reload");
}
fn main() {
    if std::env::var("GSK_RENDERER").is_err() {
        unsafe { std::env::set_var("GSK_RENDERER", "cairo"); }
    }
    let app = Application::builder()
        .application_id("local.niri.layouttuner")
        .flags(ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(|app| {
        let display = Display::default().unwrap();
        let p_st = CssProvider::new();
        p_st.load_from_data(STATIC_CSS);
        gtk4::style_context_add_provider_for_display(&display, &p_st, gtk4::STYLE_PROVIDER_PRIORITY_USER);

        let (bg, fg, acc, brd) = read_colors();
        let dyn_css = format!(
            ".lt-win {{ background-color: {}; color: {}; border: 2px solid {}; }}
             .lt-btn {{ color: {}; }}
             stackswitcher button:checked {{ background-color: {}; color: {}; }}
             stackswitcher button:checked label {{ color: {}; font-weight: bold; }}
             scale highlight {{ background-color: {}; }}",
            bg, fg, brd, fg, acc, bg, bg, acc
        );
        let p_dy = CssProvider::new();
        p_dy.load_from_data(&dyn_css);
        gtk4::style_context_add_provider_for_display(&display, &p_dy, gtk4::STYLE_PROVIDER_PRIORITY_USER + 2);

        let win = Window::builder().application(app).title("Desktop Layout & Module Studio").build();
        win.add_css_class("lt-backdrop");
        win.init_layer_shell();
        win.set_layer(Layer::Overlay);
        win.set_namespace("layout-tuner");
        win.set_keyboard_mode(KeyboardMode::OnDemand);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] { win.set_anchor(edge, true); }
        win.set_exclusive_zone(-1);

        let app_k = app.clone();
        let kc = EventControllerKey::new();
        kc.connect_key_pressed(move |_, k, _, _| {
            if k == gtk4::gdk::Key::Escape { app_k.quit(); glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        win.add_controller(kc);

        let card = GtkBox::new(Orientation::Vertical, 12);
        card.add_css_class("lt-win");
        card.set_size_request(680, 520);
        card.set_halign(Align::Center);
        card.set_valign(Align::Center);

        let bg_click = GestureClick::new();
        let (card_c, win_c, app_c) = (card.clone(), win.clone(), app.clone());
        bg_click.connect_pressed(move |_, _, x, y| {
            if let Some(bounds) = card_c.compute_bounds(&win_c) {
                if !bounds.contains_point(&gtk4::graphene::Point::new(x as f32, y as f32)) { app_c.quit(); }
            }
        });
        win.add_controller(bg_click);

        let stack = Stack::builder().transition_type(StackTransitionType::SlideLeftRight).transition_duration(140).vexpand(true).build();
        let switcher = StackSwitcher::builder().stack(&stack).build();

        let top = GtkBox::new(Orientation::Horizontal, 10);
        let title = Label::new(Some("Layout & Module Studio"));
        title.add_css_class("lt-title"); title.set_xalign(0.0); title.set_hexpand(true);
        top.append(&title); top.append(&switcher); card.append(&top);

        let state = Rc::new(RefCell::new(load_saved_cfg()));
        let dirty = Rc::new(Cell::new(false));
        let suppress = Rc::new(Cell::new(false));

        let st_tick = state.clone();
        let dr_tick = dirty.clone();
        glib::timeout_add_local(Duration::from_millis(120), move || {
            if dr_tick.replace(false) { apply_all_geometry(*st_tick.borrow()); }
            glib::ControlFlow::Continue
        });

        let make_row = |label_txt: &str, min: f64, max: f64, step: f64, unit: &str, init: i32| -> (GtkBox, Scale, Label) {
            let row = GtkBox::new(Orientation::Horizontal, 10);
            let lbl = Label::new(Some(label_txt)); lbl.set_xalign(0.0); lbl.set_size_request(175, -1);
            let sc = Scale::with_range(Orientation::Horizontal, min, max, step); sc.set_hexpand(true); sc.set_value(init as f64);
            let val = Label::new(Some(&format!("{} {}", init, unit))); val.add_css_class("lt-val"); val.set_xalign(1.0);
            row.append(&lbl); row.append(&sc); row.append(&val);
            (row, sc, val)
        };

        macro_rules! bind_slider {
            ($sc:expr, $val:expr, $unit:expr, $field:ident) => {{
                let (st, dr, sp, vl) = (state.clone(), dirty.clone(), suppress.clone(), $val.clone());
                let u = $unit;
                $sc.connect_value_changed(move |s| {
                    let n = s.value().round() as i32;
                    vl.set_text(&format!("{} {}", n, u));
                    if !sp.get() { st.borrow_mut().$field = n; dr.set(true); }
                });
            }};
        }
        macro_rules! bind_chk {
            ($chk:expr, $field:ident) => {{
                let (st, dr, sp) = (state.clone(), dirty.clone(), suppress.clone());
                $chk.connect_toggled(move |b| {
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

        // TAB 1: Windows & Motion (Niri)
        let t_win = GtkBox::new(Orientation::Vertical, 9); t_win.add_css_class("lt-card");
        let (r_wr, s_wr, v_wr) = make_row("Window Corner Radius", 0.0, 24.0, 1.0, "px", init.win_r);
        let (r_wb, s_wb, v_wb) = make_row("Window Border Width", 0.0, 6.0, 1.0, "px", init.win_bw);
        let (r_wg, s_wg, v_wg) = make_row("Tile Window Gaps", 0.0, 24.0, 1.0, "px", init.win_gaps);
        let (r_ws, s_ws, v_ws) = make_row("Screen Edge Struts", 0.0, 24.0, 1.0, "px", init.win_struts);
        let (r_as, s_as, v_as) = make_row("Animation Speed (%)", 30.0, 200.0, 10.0, "%", init.anim_slowdown);
        for r in [&r_wr, &r_wb, &r_wg, &r_ws, &r_as] { t_win.append(r); }
        bind_slider!(s_wr, v_wr, "px", win_r); bind_slider!(s_wb, v_wb, "px", win_bw);
        bind_slider!(s_wg, v_wg, "px", win_gaps); bind_slider!(s_ws, v_ws, "px", win_struts);
        bind_slider!(s_as, v_as, "%", anim_slowdown);

        let w_chk1 = GtkBox::new(Orientation::Horizontal, 14);
        let chk_an = CheckButton::with_label("Enable Animations"); chk_an.set_active(init.anim_on);
        let chk_tb = CheckButton::with_label("Floating Titlebar Pill"); chk_tb.set_active(init.titlebars);
        w_chk1.append(&chk_an); w_chk1.append(&chk_tb); t_win.append(&w_chk1);

        let w_chk2 = GtkBox::new(Orientation::Horizontal, 14);
        let chk_hc = CheckButton::with_label("Top-Left Hot Corner"); chk_hc.set_active(init.hot_corners);
        let chk_ffm = CheckButton::with_label("Focus Follows Mouse"); chk_ffm.set_active(init.focus_follows_mouse);
        let chk_ctr = CheckButton::with_label("Center Single Window"); chk_ctr.set_active(init.always_center);
        w_chk2.append(&chk_hc); w_chk2.append(&chk_ffm); w_chk2.append(&chk_ctr); t_win.append(&w_chk2);
        bind_chk!(chk_an, anim_on); bind_chk!(chk_tb, titlebars);
        bind_chk!(chk_hc, hot_corners); bind_chk!(chk_ffm, focus_follows_mouse); bind_chk!(chk_ctr, always_center);
        stack.add_titled(&t_win, Some("win"), "  Windows");

        // TAB 2: Bar Geometry (Waybar)
        let t_bar = GtkBox::new(Orientation::Vertical, 8); t_bar.add_css_class("lt-card");
        let b_pos_row = GtkBox::new(Orientation::Horizontal, 10);
        let b_pos_lbl = Label::new(Some("Taskbar Position")); b_pos_lbl.set_xalign(0.0); b_pos_lbl.set_size_request(175, -1);
        let dd_bpos = DropDown::from_strings(&["Bottom", "Top"]); dd_bpos.set_selected(init.bar_pos);
        b_pos_row.append(&b_pos_lbl); b_pos_row.append(&dd_bpos); t_bar.append(&b_pos_row);
        bind_dd!(dd_bpos, bar_pos);

        let (r_bh, s_bh, v_bh) = make_row("Bar Height", 30.0, 56.0, 1.0, "px", init.bar_h);
        let (r_br, s_br, v_br) = make_row("Bar Outer Radius", 0.0, 24.0, 1.0, "px", init.bar_r);
        let (r_bb, s_bb, v_bb) = make_row("Bar Border Width", 0.0, 6.0, 1.0, "px", init.bar_bw);
        let (r_bp, s_bp, v_bp) = make_row("Bar Inner Padding", 2.0, 20.0, 1.0, "px", init.bar_pad);
        let (r_bmv, s_bmv, v_bmv) = make_row("Top/Bottom Margin", 0.0, 20.0, 1.0, "px", init.bar_margin_v);
        let (r_bmh, s_bmh, v_bmh) = make_row("Left/Right Margin", 0.0, 32.0, 1.0, "px", init.bar_margin_h);
        let (r_bmr, s_bmr, v_bmr) = make_row("Icon Button Radius", 0.0, 18.0, 1.0, "px", init.bar_mod_r);
        let (r_bpr, s_bpr, v_bpr) = make_row("Text Pill Radius", 0.0, 24.0, 1.0, "px", init.bar_pill_r);
        for r in [&r_bh, &r_br, &r_bb, &r_bp, &r_bmv, &r_bmh, &r_bmr, &r_bpr] { t_bar.append(r); }
        bind_slider!(s_bh, v_bh, "px", bar_h); bind_slider!(s_br, v_br, "px", bar_r); bind_slider!(s_bb, v_bb, "px", bar_bw);
        bind_slider!(s_bp, v_bp, "px", bar_pad); bind_slider!(s_bmv, v_bmv, "px", bar_margin_v); bind_slider!(s_bmh, v_bmh, "px", bar_margin_h);
        bind_slider!(s_bmr, v_bmr, "px", bar_mod_r); bind_slider!(s_bpr, v_bpr, "px", bar_pill_r);
        stack.add_titled(&t_bar, Some("bar"), "  Bar");

        // TAB 3: Modules & Placement (Left / Center / Right / Hidden + 4 New Modules)
        let t_mod = GtkBox::new(Orientation::Vertical, 8); t_mod.add_css_class("lt-card");
        let m_grid = Grid::builder().row_spacing(8).column_spacing(14).column_homogeneous(true).build();
        let make_zone = |name: &str, init_z: u32| -> (GtkBox, DropDown) {
            let row = GtkBox::new(Orientation::Horizontal, 6);
            let lbl = Label::new(Some(name)); lbl.set_xalign(0.0); lbl.set_hexpand(true);
let dd = DropDown::from_strings(&["Left", "Center", "Right", "Hidden"]);
dd.set_selected(init_z);
row.append(&lbl); row.append(&dd);
(row, dd)
};
let (zm0, d_zl) = make_zone("Launcher", init.z_launcher);
let (zm1, d_zw) = make_zone("Workspaces", init.z_ws);
let (zm2, d_zt) = make_zone("Taskbar", init.z_taskbar);
let (zm3, d_zwt) = make_zone("Window Title ★", init.z_win_title);
let (zm4, d_zc) = make_zone("Clock", init.z_clock);
let (zm5, d_zm) = make_zone("Media Player ★", init.z_media);
let (zm6, d_zn) = make_zone("Network", init.z_net);
let (zm7, d_za) = make_zone("Audio", init.z_audio);
let (zm8, d_zs) = make_zone("CPU & RAM", init.z_sys);
let (zm9, d_zb) = make_zone("Battery ★", init.z_bat);
let (zm10, d_zbr) = make_zone("Brightness ★", init.z_bright);
let (zm11, d_ztr) = make_zone("System Tray", init.z_tray);
let all_zm = [&zm0, &zm1, &zm2, &zm3, &zm4, &zm5, &zm6, &zm7, &zm8, &zm9, &zm10, &zm11];
for (i, w) in all_zm.iter().enumerate() { m_grid.attach(*w, (i % 2) as i32, (i / 2) as i32, 1, 1); }
bind_dd!(d_zl, z_launcher); bind_dd!(d_zw, z_ws); bind_dd!(d_zt, z_taskbar); bind_dd!(d_zwt, z_win_title);
bind_dd!(d_zc, z_clock); bind_dd!(d_zm, z_media); bind_dd!(d_zn, z_net); bind_dd!(d_za, z_audio);
bind_dd!(d_zs, z_sys); bind_dd!(d_zb, z_bat); bind_dd!(d_zbr, z_bright); bind_dd!(d_ztr, z_tray);
t_mod.append(&m_grid);
stack.add_titled(&t_mod, Some("mods"), "  Modules");
        // TAB 4: Deep Per-Module Tweaks
        let t_twk = GtkBox::new(Orientation::Vertical, 8); t_twk.add_css_class("lt-card");

        let dd_row1 = GtkBox::new(Orientation::Horizontal, 8);
        let dd_clk = DropDown::from_strings(&["Clock: 24h + Date", "Clock: 12h + Date", "Clock: 24h + Sec", "Clock: Time Only"]);
        dd_clk.set_selected(init.clock_fmt);
        let dd_net = DropDown::from_strings(&["Net: Up/Down Speed", "Net: Wi-Fi SSID + %", "Net: IPv4 Address"]);
        dd_net.set_selected(init.net_fmt);
        let dd_aud = DropDown::from_strings(&["Audio: VOL 65%", "Audio: Icon + %"]);
        dd_aud.set_selected(init.aud_fmt);
        dd_row1.append(&dd_clk); dd_row1.append(&dd_net); dd_row1.append(&dd_aud);
        t_twk.append(&dd_row1);
        bind_dd!(dd_clk, clock_fmt); bind_dd!(dd_net, net_fmt); bind_dd!(dd_aud, aud_fmt);

        let (r_tbi, s_tbi, v_tbi) = make_row("Taskbar Icon Size", 12.0, 24.0, 1.0, "px", init.tb_icon_size);
        let (r_tri, s_tri, v_tri) = make_row("System Tray Icon Size", 12.0, 22.0, 1.0, "px", init.tray_icon_size);
        let (r_aus, s_aus, v_aus) = make_row("Audio Scroll Step", 1.0, 10.0, 1.0, "%", init.aud_step);
        let (r_syi, s_syi, v_syi) = make_row("CPU/RAM Poll Interval", 1.0, 10.0, 1.0, "s", init.sys_interval);
        for r in [&r_tbi, &r_tri, &r_aus, &r_syi] { t_twk.append(r); }
        bind_slider!(s_tbi, v_tbi, "px", tb_icon_size); bind_slider!(s_tri, v_tri, "px", tray_icon_size);
        bind_slider!(s_aus, v_aus, "%", aud_step); bind_slider!(s_syi, v_syi, "s", sys_interval);

        let twk_chk = GtkBox::new(Orientation::Horizontal, 16);
        let chk_tbt = CheckButton::with_label("Show Window Titles on Taskbar"); chk_tbt.set_active(init.tb_show_title);
        let chk_mem = CheckButton::with_label("Show Memory in GiB (instead of %)"); chk_mem.set_active(init.mem_gib);
        twk_chk.append(&chk_tbt); twk_chk.append(&chk_mem);
        t_twk.append(&twk_chk);
        bind_chk!(chk_tbt, tb_show_title); bind_chk!(chk_mem, mem_gib);
        stack.add_titled(&t_twk, Some("twk"), "  Tweaks");

        // TAB 5: Popups, Positions & GTK/Qt Apps
        let t_pop = GtkBox::new(Orientation::Vertical, 7); t_pop.add_css_class("lt-card");
        let pos_grid = GtkBox::new(Orientation::Horizontal, 8);
        let dd_rofi = DropDown::from_strings(&["Rofi: Bottom-Left", "Rofi: Center", "Rofi: Top-Left", "Rofi: Top-Center"]);
        dd_rofi.set_selected(init.rofi_pos);
        let dd_mako = DropDown::from_strings(&["OSD: Top-Center", "OSD: Top-Right", "OSD: Bottom-Right", "OSD: Bottom-Center"]);
        dd_mako.set_selected(init.mako_pos);
        let dd_cc = DropDown::from_strings(&["CC: Right Side", "CC: Left Side"]);
        dd_cc.set_selected(init.cc_side);
        pos_grid.append(&dd_rofi); pos_grid.append(&dd_mako); pos_grid.append(&dd_cc);
        t_pop.append(&pos_grid);
        bind_dd!(dd_rofi, rofi_pos); bind_dd!(dd_mako, mako_pos); bind_dd!(dd_cc, cc_side);

        let (r_pr, s_pr, v_pr) = make_row("Popup Outer Radius", 0.0, 24.0, 1.0, "px", init.pop_r);
        let (r_pb, s_pb, v_pb) = make_row("Popup Border Width", 0.0, 6.0, 1.0, "px", init.pop_bw);
        let (r_pp, s_pp, v_pp) = make_row("Popup / Term Padding", 6.0, 28.0, 1.0, "px", init.pop_pad);
        let (r_awr, s_awr, v_awr) = make_row("App Window/Menu Radius", 0.0, 24.0, 1.0, "px", init.app_win_r);
        let (r_abr, s_abr, v_abr) = make_row("App Button/Card Radius", 0.0, 18.0, 1.0, "px", init.app_btn_r);
        let (r_ap, s_ap, v_ap) = make_row("App Inner Padding", 2.0, 16.0, 1.0, "px", init.app_pad);
        let (r_asb, s_asb, v_asb) = make_row("App Scrollbar Width", 2.0, 16.0, 1.0, "px", init.app_sb);
        for r in [&r_pr, &r_pb, &r_pp, &r_awr, &r_abr, &r_ap, &r_asb] { t_pop.append(r); }
        bind_slider!(s_pr, v_pr, "px", pop_r); bind_slider!(s_pb, v_pb, "px", pop_bw); bind_slider!(s_pp, v_pp, "px", pop_pad);
        bind_slider!(s_awr, v_awr, "px", app_win_r); bind_slider!(s_abr, v_abr, "px", app_btn_r);
        bind_slider!(s_ap, v_ap, "px", app_pad); bind_slider!(s_asb, v_asb, "px", app_sb);

        let sample_btn = Button::with_label("  Show Sample Notification");
        sample_btn.add_css_class("lt-btn"); sample_btn.set_halign(Align::Start);
        sample_btn.connect_clicked(|_| spawn_sh("notify-send -u normal 'Sample Notification' 'Live preview of Mako radius, border & anchor'"));
        t_pop.append(&sample_btn);
        stack.add_titled(&t_pop, Some("pop"), "  Popups & Apps");

        card.append(&stack);

        let bot = GtkBox::new(Orientation::Horizontal, 10);
        let reset_btn = Button::with_label("↺  Reset All to Default");
        reset_btn.add_css_class("lt-btn");
        let close_btn = Button::with_label("Done");
        close_btn.add_css_class("lt-btn"); close_btn.set_hexpand(true); close_btn.set_halign(Align::End);

        let (st_r, sp_r) = (state.clone(), suppress.clone());
        let g_win = (s_wr, s_wb, s_wg, s_ws, s_as, chk_an, chk_tb, chk_hc, chk_ffm, chk_ctr);
        let g_bar = (dd_bpos, s_bh, s_br, s_bb, s_bp, s_bmv, s_bmh, s_bmr, s_bpr);
        let g_mod = (d_zl, d_zw, d_zt, d_zwt, d_zc, d_zm, d_zn, d_za, d_zs, d_zb, d_zbr, d_ztr);
        let g_twk = (dd_clk, dd_net, dd_aud, s_tbi, s_tri, s_aus, s_syi, chk_tbt, chk_mem);
        let g_pop = (dd_rofi, dd_mako, dd_cc, s_pr, s_pb, s_pp, s_awr, s_abr, s_ap, s_asb);
        reset_btn.connect_clicked(move |_| {
            let def = LayoutCfg::default();
            sp_r.set(true);
            g_win.0.set_value(def.win_r as f64); g_win.1.set_value(def.win_bw as f64); g_win.2.set_value(def.win_gaps as f64); g_win.3.set_value(def.win_struts as f64); g_win.4.set_value(def.anim_slowdown as f64);
            g_win.5.set_active(def.anim_on); g_win.6.set_active(def.titlebars); g_win.7.set_active(def.hot_corners); g_win.8.set_active(def.focus_follows_mouse); g_win.9.set_active(def.always_center);
            g_bar.0.set_selected(def.bar_pos); g_bar.1.set_value(def.bar_h as f64); g_bar.2.set_value(def.bar_r as f64); g_bar.3.set_value(def.bar_bw as f64); g_bar.4.set_value(def.bar_pad as f64); g_bar.5.set_value(def.bar_margin_v as f64); g_bar.6.set_value(def.bar_margin_h as f64); g_bar.7.set_value(def.bar_mod_r as f64); g_bar.8.set_value(def.bar_pill_r as f64);
            g_mod.0.set_selected(def.z_launcher); g_mod.1.set_selected(def.z_ws); g_mod.2.set_selected(def.z_taskbar); g_mod.3.set_selected(def.z_win_title); g_mod.4.set_selected(def.z_clock); g_mod.5.set_selected(def.z_media); g_mod.6.set_selected(def.z_net); g_mod.7.set_selected(def.z_audio); g_mod.8.set_selected(def.z_sys); g_mod.9.set_selected(def.z_bat); g_mod.10.set_selected(def.z_bright); g_mod.11.set_selected(def.z_tray);
            g_twk.0.set_selected(def.clock_fmt); g_twk.1.set_selected(def.net_fmt); g_twk.2.set_selected(def.aud_fmt);
            g_twk.3.set_value(def.tb_icon_size as f64); g_twk.4.set_value(def.tray_icon_size as f64); g_twk.5.set_value(def.aud_step as f64); g_twk.6.set_value(def.sys_interval as f64);
            g_twk.7.set_active(def.tb_show_title); g_twk.8.set_active(def.mem_gib);
            g_pop.0.set_selected(def.rofi_pos); g_pop.1.set_selected(def.mako_pos); g_pop.2.set_selected(def.cc_side);
            g_pop.3.set_value(def.pop_r as f64); g_pop.4.set_value(def.pop_bw as f64); g_pop.5.set_value(def.pop_pad as f64); g_pop.6.set_value(def.app_win_r as f64); g_pop.7.set_value(def.app_btn_r as f64); g_pop.8.set_value(def.app_pad as f64); g_pop.9.set_value(def.app_sb as f64);
            sp_r.set(false);
            *st_r.borrow_mut() = def;
            apply_all_geometry(def);
        });

        let app_done = app.clone();
        close_btn.connect_clicked(move |_| app_done.quit());

        bot.append(&reset_btn); bot.append(&close_btn); card.append(&bot);
        win.set_child(Some(&card)); win.present();
    });

    app.run();
}
