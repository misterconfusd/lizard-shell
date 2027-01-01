mod glass;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CssProvider, Entry, EventControllerKey,
    EventControllerScroll, EventControllerScrollFlags, GestureClick, Image as GtkImage, Label,
    Orientation, PasswordEntry, PolicyType, Revealer, RevealerTransitionType, Scale,
    ScrolledWindow, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use qrcode::{types::Color as QrColor, QrCode};
use std::{
    cell::{Cell, RefCell},
    fs,
    io::Write,
    os::unix::net::{UnixListener, UnixStream},
    process::{Command, Stdio},
    rc::Rc,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const STATIC_CSS: &str = "
button {
    transition: background-color 140ms cubic-bezier(0.22, 1, 0.36, 1),
                color 140ms cubic-bezier(0.22, 1, 0.36, 1),
                border-color 140ms cubic-bezier(0.22, 1, 0.36, 1);
}
* { font-family: 'JetBrainsMono Nerd Font', 'DejaVu Sans Mono'; }
window.cc-window, window.cc-window.background, window.cc-window.csd, window.cc-window.solid-csd, window.cc-window > revealer, window.cc-window > revealer > box {
    background-color: transparent; background-image: none; border: none; box-shadow: none; outline: none;
}
.cc-card { background: transparent; background-color: transparent; background-image: none; border: none; margin: 0px; padding: 14px 16px; border-radius: 22px; box-shadow: none; }
.cc-header { font-weight: 600; font-size: 10.5pt; letter-spacing: 0.1px; opacity: 0.95; }
.cc-subhdr { font-weight: 500; font-size: 8.6pt; opacity: 0.85; letter-spacing: 0.1px; }
.cc-pill { background-color: transparent; border-radius: 999px; padding: 0; font-size: 7pt; line-height: 1; }
.cc-pill.rec { background-color: transparent; color: #f38ba8; }
.cc-pill.vpn { background-color: transparent; color: #a6e3a1; }
.cc-drawer { background: transparent; background-color: transparent; border: none; padding: 2px 0 0 0; margin-top: 6px; }
.cc-dev-btn { background: transparent; border-radius: 999px; padding: 7px 12px; margin: 2px 0; border: none; font-size: 8.8pt; }
.cc-dev-btn:hover { background-color: rgba(255, 255, 255, 0.13); border-color: rgba(255, 255, 255, 0.14); }
.cc-mgr-btn { background: transparent; border: none; border-radius: 999px; padding: 7px 12px; margin-top: 2px; font-weight: 600; font-size: 8.8pt; }
.cc-entry { background-color: rgba(0, 0, 0, 0.25); border: 1px solid rgba(255, 255, 255, 0.20); border-radius: 8px; padding: 5px 8px; }
.cc-prop-box { background-color: rgba(0, 0, 0, 0.22); border-radius: 8px; padding: 7px 9px; font-size: 8.5pt; }
.cc-qr { font-family: monospace; font-size: 5pt; line-height: 0.9; background-color: #ffffff; color: #000000; border-radius: 8px; padding: 6px; }
.cc-mute-btn, .cc-mute-btn:disabled { min-width: 32px; min-height: 32px; padding: 0; margin: 0; border-radius: 999px; background-color: transparent; background-image: none; border: none; opacity: 1.0; }
.cc-mute-btn:focus { outline: none; box-shadow: none; }
.cc-mute-btn image { -gtk-icon-style: symbolic; color: currentColor; opacity: 1.0; }
.cc-mute-btn.muted { background-color: rgba(243, 139, 168, 0.32); }
scale trough { min-height: 22px; border-radius: 999px; background-color: rgba(255, 255, 255, 0.03); border: 1px solid rgba(255, 255, 255, 0.24); box-shadow: inset 0 1px 2px rgba(255, 255, 255, 0.24), inset 0 -1px 2px rgba(0, 0, 0, 0.35); }
scale highlight { min-height: 22px; border-radius: 999px; background-color: rgba(255, 255, 255, 0.24); background-image: linear-gradient(180deg, rgba(255, 255, 255, 0.42) 0%, rgba(255, 255, 255, 0.14) 55%, rgba(255, 255, 255, 0.26) 100%); border: 1px solid rgba(255, 255, 255, 0.48); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.75); }
scale slider { min-width: 0px; min-height: 0px; margin: 0; padding: 0; background: transparent; border: none; box-shadow: none; }
.cc-notif-item { background-color: rgba(255, 255, 255, 0.07); border-radius: 6px; padding: 8px 12px; }
.cc-notif-app { font-size: 7.5pt; opacity: 0.65; font-weight: 600; }
.cc-notif-item label { margin: 0; }
.cc-notif-title { font-size: 8.8pt; font-weight: 400; opacity: 0.94; }
.cc-notif-body { font-size: 8.0pt; font-weight: 300; opacity: 0.78; }
.cc-clear-btn { background-color: rgba(255, 255, 255, 0.11); border-radius: 6px; padding: 3px 8px; font-size: 8pt; border: none; }
.cc-top-act { min-width: 32px; min-height: 32px; padding: 0; font-size: 8.2pt; font-weight: 600; }
.cc-top-act.danger:hover, .cc-round-btn.danger:hover { background-color: rgba(243, 139, 168, 0.28); color: #f38ba8; }
.cc-power-bar { padding: 7px 18px; border-radius: 999px; }
.cc-stat-pill { padding: 7px 11px 7px 8px; border-radius: 18px; }
.cc-stat-pill:hover { background-color: rgba(255, 255, 255, 0.06); }
.cc-stat-k { font-size: 7.0pt; font-weight: 700; letter-spacing: 0.05em; opacity: 0.58; }
.cc-stat-v { font-size: 9.0pt; font-weight: 700; opacity: 0.96; }

.cc-top-toggles { padding: 10px 14px; }
flowboxchild { padding: 0; margin: 0; border-radius: 999px; background: transparent; }
.cc-cal-hdr { font-size: 8.8pt; font-weight: 700; letter-spacing: 0.04em; opacity: 0.96; }
.cc-cal-title-pill { background: transparent; border: none; border-radius: 999px; padding: 2px 14px; min-height: 24px; }
.cc-cal-wk-bar { background-color: rgba(255, 255, 255, 0.06); border: 1px solid rgba(255, 255, 255, 0.14); border-radius: 999px; padding: 2px 0; }
.cc-cal-wk { font-size: 7.4pt; font-weight: 700; opacity: 0.72; }
.cc-cal-day { font-size: 8.2pt; font-weight: 600; min-width: 26px; min-height: 26px; border-radius: 999px; border: 1px solid transparent; }
.cc-cal-day:hover { background: transparent; border: none; color: #ffffff; }
.cc-cal-day.dim { opacity: 0.25; }
.cc-cal-day.today { background: transparent; border: none; font-weight: 800; color: #ffffff; }

scrollbar, scrollbar trough, scrollbar slider { min-width: 0; min-height: 0; opacity: 0; background: transparent; border: none; }
scrolledwindow undershoot.top, scrolledwindow undershoot.bottom,
scrolledwindow undershoot.left, scrolledwindow undershoot.right,
scrolledwindow overshoot.top, scrolledwindow overshoot.bottom,
scrolledwindow overshoot.left, scrolledwindow overshoot.right { background: none; background-image: none; box-shadow: none; }
";

fn run_out(prog: &str, args: &[&str]) -> String {
    let path = format!("{}:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", std::env::var("PATH").unwrap_or_default());
    Command::new(prog).args(args).env("PATH", &path).env("LC_ALL", "C").stderr(Stdio::null()).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

fn spawn_bg(prog: &str, args: &[&str]) {
    let path = format!("{}:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", std::env::var("PATH").unwrap_or_default());
    let _ = Command::new(prog).args(args).env("PATH", &path).env("LC_ALL", "C").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn hex_to_rgba(hx: &str, a: f32) -> String {
    let h = hx.trim_start_matches('#');
    if h.len() >= 6 {
        let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(12);
        let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(14);
        let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(22);
        return format!("rgba({}, {}, {}, {})", r, g, b, a);
    }
    format!("rgba(12, 14, 22, {})", a)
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

fn live_colors() -> (String, String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut c = ("#050608".into(), "#0e0e10".into(), "#f0f0f2".into(), "#e4e4e7".into(), "#28282c".into());
    if let Ok(txt) = fs::read_to_string(format!("{}/.config/lizard-shell/colors.css", home)) {
        for line in txt.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                if let Some(idx) = line.find('#') {
                    let hex: String = line[idx..].chars().take(7).collect();
                    if hex.len() == 7 {
                        match p[1] {
                            "base" | "bg" => c.0 = hex,
                            "surface" | "surface-hi" => c.1 = hex,
                            "text" => c.2 = hex,
                            "mauve" | "blue" => c.3 = hex,
                            "border" => c.4 = hex,
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    c.0 = apply_hex_alpha(&c.0, "lizard-cc");
    c
}

fn wifi_qr_ascii(ssid: &str, pass: &str) -> String {
    let payload = if pass.is_empty() { format!("WIFI:T:nopass;S:{};;", ssid) } else { format!("WIFI:T:WPA;S:{};P:{};;", ssid, pass) };
    let Ok(code) = QrCode::new(payload.as_bytes()) else { return "QR unavailable".into(); };
    let w = code.width();
    let mut out = String::new();
    let mut y = -1isize;
    while y < w as isize + 1 {
        for x in -1..(w as isize + 1) {
            let top = x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < w && code[(x as usize, y as usize)] == QrColor::Dark;
            let bot = x >= 0 && (y + 1) >= 0 && (x as usize) < w && ((y + 1) as usize) < w && code[(x as usize, (y + 1) as usize)] == QrColor::Dark;
            out.push(match (top, bot) { (true, true) => '█', (true, false) => '▀', (false, true) => '▄', (false, false) => ' ' });
        }
        out.push('\n');
        y += 2;
    }
    out.trim_end().to_string()
}

fn read_wifi_details() -> (String, String, String, String, String, String) {
    let active = run_out("nmcli", &["-t", "-f", "NAME,TYPE,DEVICE", "con", "show", "--active"]);
    let mut picked: Option<(String, String, String)> = None;
    for l in active.lines() {
        let p: Vec<&str> = l.splitn(3, ':').collect();
        if p.len() == 3 && !p[2].is_empty() && p[2] != "lo" {
            let is_phys = p[1].contains("ethernet") || p[1].contains("wireless") || p[1].contains("gsm") || p[1].contains("bluetooth");
            if picked.is_none() || is_phys {
                picked = Some((p[0].to_string(), p[1].to_string(), p[2].to_string()));
                if is_phys { break; }
            }
        }
    }
    let Some((name, ctype, iface)) = picked else {
        return (String::new(), String::new(), "Not connected".into(), "-".into(), "-".into(), "-".into());
    };
    let is_wifi = ctype.contains("wireless");
    let pass = if is_wifi { run_out("nmcli", &["-s", "-g", "802-11-wireless-security.psk", "con", "show", &name]) } else { String::new() };
    let info = run_out("nmcli", &["-t", "-f", "IP4.ADDRESS,IP4.GATEWAY,IP4.DNS", "dev", "show", &iface]);
    let (mut ip, mut gw, mut dns) = ("-".into(), "-".into(), "-".into());
    for l in info.lines() {
        if let Some(v) = l.strip_prefix("IP4.ADDRESS[1]:") { ip = v.to_string(); }
        else if let Some(v) = l.strip_prefix("IP4.GATEWAY:") { gw = v.to_string(); }
        else if let Some(v) = l.strip_prefix("IP4.DNS[1]:") { dns = v.to_string(); }
    }
    let kind = if is_wifi { "Wi-Fi" } else if ctype.contains("ethernet") { "Ethernet" } else { &ctype };
    (if is_wifi { name.clone() } else { String::new() }, pass, format!("{} ({} • {})", name, iface, kind), ip, gw, dns)
}

fn read_battery() -> String {
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with("BAT") {
                let p = entry.path();
                let cap = fs::read_to_string(p.join("capacity")).unwrap_or_default().trim().to_string();
                let st = fs::read_to_string(p.join("status")).unwrap_or_default().trim().to_string();
                if !cap.is_empty() { return format!("{} {}%", if st == "Charging" { "" } else { "" }, cap); }
            }
        }
    }
    String::new()
}

fn read_brightness_fast() -> f64 {
    if let Ok(entries) = fs::read_dir("/sys/class/backlight") {
        if let Some(entry) = entries.flatten().next() {
            let p = entry.path();
            let cur = fs::read_to_string(p.join("brightness")).unwrap_or_default().trim().parse::<f64>().unwrap_or(0.0);
            let max = fs::read_to_string(p.join("max_brightness")).unwrap_or_default().trim().parse::<f64>().unwrap_or(0.0);
            if max > 0.0 { return (cur * 100.0 / max).clamp(5.0, 100.0); }
        }
    }
    let cur_b = run_out("brightnessctl", &["g"]).parse::<f64>().unwrap_or(80.0);
    let max_b = run_out("brightnessctl", &["m"]).parse::<f64>().unwrap_or(100.0).max(1.0);
    (cur_b * 100.0 / max_b).clamp(5.0, 100.0)
}

fn check_vpn() -> bool {
    !run_out("nmcli", &["-t", "-f", "TYPE,STATE", "con", "show", "--active"])
        .lines().filter(|l| l.contains("vpn:") || l.contains("wireguard:")).collect::<String>().is_empty()
        || !run_out("pgrep", &["-x", "Throne"]).is_empty()
        || !run_out("pgrep", &["-x", "nekoray"]).is_empty()
        || !run_out("pgrep", &["-x", "openvpn"]).is_empty()
}

fn check_rec() -> bool {
    !run_out("pgrep", &["-f", "gpu-screen-recorder"]).is_empty()
        || !run_out("pgrep", &["-x", "wf-recorder"]).is_empty()
        || !run_out("pgrep", &["-x", "wl-screenrec"]).is_empty()
        || !run_out("pgrep", &["-x", "obs"]).is_empty()
}

fn is_osd_noise(app: &str, sum: &str) -> bool {
    let a = app.to_lowercase(); let s = sum.to_lowercase();
    a == "volume" || a == "brightness" || a == "osd"
        || s.starts_with("volume:") || s.starts_with("brightness:") || s.starts_with("silent mode:")
}

fn read_any_media() -> (String, String, String) {
    let all_p = run_out("playerctl", &["-a", "metadata", "--format", "{{status}}|{{title}}|{{artist}}"]);
    let (mut p_stat, mut p_title, mut p_art) = (String::new(), String::new(), String::new());
    for line in all_p.lines() {
        let parts: Vec<&str> = line.splitn(3, '|').collect();
        if parts.len() == 3 && !parts[1].trim().is_empty() {
            if parts[0].trim() == "Playing" || p_title.is_empty() {
                p_stat = parts[0].trim().to_string();
                p_title = parts[1].trim().to_string();
                p_art = parts[2].trim().to_string();
                if p_stat == "Playing" {
                    return (p_stat, p_title, p_art);
                }
            }
        }
    }
    if !p_title.is_empty() {
        return (p_stat, p_title, p_art);
    }

    // Fallback: inspect active PipeWire / PulseAudio sink-inputs (catches mpv, ffplay, browsers, etc.)
    let si = run_out("pactl", &["list", "sink-inputs"]);
    let (mut app, mut media, mut corked) = (String::new(), String::new(), false);
    for line in si.lines() {
        let t = line.trim();
        if t.starts_with("Sink Input #") {
            if !corked && (!media.is_empty() || !app.is_empty()) {
                return ("Playing".into(), if media.is_empty() { app.clone() } else { media }, app);
            }
            app.clear(); media.clear(); corked = false;
        } else if let Some(v) = t.strip_prefix("Corked:") {
            corked = v.trim() == "yes";
        } else if let Some(v) = t.strip_prefix("media.name = ") {
            media = v.trim_matches('"').to_string();
        } else if let Some(v) = t.strip_prefix("application.name = ") {
            app = v.trim_matches('"').to_string();
        }
    }
    if !corked && (!media.is_empty() || !app.is_empty()) {
        return ("Playing".into(), if media.is_empty() { app.clone() } else { media }, app);
    }
    (String::new(), String::new(), String::new())
}

fn read_notifs() -> Vec<(u64, String, String, String, String)> {
    let home = std::env::var("HOME").unwrap_or_default();
    let txt = fs::read_to_string(format!("{}/.cache/lizard-notify-history.txt", home)).unwrap_or_default();
    let mut list = Vec::new();
    for line in txt.lines() {
        let parts: Vec<&str> = line.splitn(5, '|').collect();
        if parts.len() == 5 {
            let id = parts[0].trim().parse::<u64>().unwrap_or(0);
            let app = parts[1].trim().to_string();
            let ico = parts[2].trim().to_string();
            let sum = parts[3].trim().to_string();
            let body = parts[4].trim().to_string();
            if !sum.is_empty() && !is_osd_noise(&app, &sum) {
                list.push((id, app, ico, sum, body));
            }
        } else if let Some(rest) = line.strip_prefix("Notification ") {
            if let Some((id_s, msg)) = rest.split_once(':') {
                let id = id_s.trim().parse::<u64>().unwrap_or(0);
                let (sum, body) = msg.split_once(" — ").unwrap_or((msg, ""));
                if !sum.trim().is_empty() && !is_osd_noise("", sum.trim()) {
                    list.push((id, String::new(), String::new(), sum.trim().to_string(), body.trim().to_string()));
                }
            }
        }
        if list.len() >= 50 { break; }
    }
    list
}

fn make_top_btn(icon_name: &str, tooltip: &str, danger: bool) -> Button {
    let b = Button::new();
    b.add_css_class("cc-top-act");
    b.set_size_request(32, 32);
    b.set_valign(Align::Center);
    if danger { b.add_css_class("danger"); }
    b.set_tooltip_text(Some(tooltip));
    let ico = GtkImage::from_icon_name(icon_name);
    ico.set_pixel_size(14);
    b.set_child(Some(&ico));
    b
}

fn make_round_btn(icon_name: &str, tooltip: &str) -> Button {
    let b = Button::new();
    b.add_css_class("cc-round-btn");
    b.set_size_request(40, 40);
    b.set_halign(Align::Center);
    b.set_valign(Align::Center);
    b.set_tooltip_text(Some(tooltip));
    let ico = GtkImage::from_icon_name(icon_name);
    ico.set_pixel_size(16);
    b.set_child(Some(&ico));
    b
}

fn left_btn(label: &str, cls: &str) -> Button {
    let b = Button::new(); b.add_css_class(cls);
    let lb = Label::new(Some(label)); lb.set_xalign(0.5); lb.set_halign(Align::Center); lb.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    b.set_child(Some(&lb)); b
}


fn apply_live_css(display: &gtk4::gdk::Display) {
    let (bg, _surf, fg, acc, brd) = live_colors(); let _ = brd;
    let _card_bg = "rgba(255, 255, 255, 0.045)".to_string();
    let card_brd = brd.clone();
    let _tile_bg = "rgba(255, 255, 255, 0.065)".to_string();
    let _tile_hov = hex_to_rgba(&fg, 0.14);
    let css = format!(
        ".cc-card {{ background-color: transparent; background-image: none; color: {}; border: none; border-radius: 22px; box-shadow: none; }}
         .cc-top-bar {{ background-color: rgba(10, 12, 20, 0.34); border: 1px solid rgba(255, 255, 255, 0.14); border-radius: 999px; padding: 6px 10px; }}
         .cc-studio-card, .cc-slider-card, .cc-notif-card {{ background-color: transparent; background-image: none; border: none; border-radius: 20px; padding: 10px 12px; }}
         .cc-top-act {{ background-color: transparent; background-image: none; border: none; border-radius: 999px; }}
         .cc-round-btn {{ min-width: 40px; min-height: 40px; padding: 0; border-radius: 999px; background-color: transparent; background-image: none; border: none; outline: none; box-shadow: none; }}
         .cc-top-act:hover, .cc-round-btn:hover {{ background-color: rgba(255, 255, 255, 0.16); border-color: rgba(255, 255, 255, 0.32); }}
         .cc-dev-btn, .cc-mgr-btn, .cc-clear-btn, .cc-notif-item {{ background-color: transparent; background-image: none; border: none; border-radius: 11px; }}
         .cc-dev-btn, .cc-top-act, .cc-round-btn, .cc-pill, .cc-clear-btn, .cc-entry, .cc-mute-btn, .cc-prop-box {{ color: {}; }}
         .cc-top-act image, .cc-round-btn image {{ -gtk-icon-style: symbolic; color: {}; }}
         button.cc-round-btn, button.cc-round-btn.active, .cc-round-btn.active {{ background: transparent; background-color: transparent; background-image: none; color: #ffffff; border: none; border-radius: 999px; outline: none; box-shadow: none; }}
         .cc-round-btn.active image {{ -gtk-icon-style: symbolic; color: #ffffff; }}
         scale highlight {{ min-height: 22px; border-radius: 999px; background-color: rgba(255, 255, 255, 0.24); background-image: linear-gradient(180deg, rgba(255, 255, 255, 0.42) 0%, rgba(255, 255, 255, 0.14) 55%, rgba(255, 255, 255, 0.26) 100%); border: 1px solid rgba(255, 255, 255, 0.48); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.75); }}
         scale.cc-vslider trough {{ min-width: 10px; border-radius: 999px; }}
         scale.cc-vslider slider {{ min-width: 16px; min-height: 16px; border-radius: 999px; }}
         .cc-mgr-btn, .cc-dev-btn, button.cc-mgr-btn, button.cc-dev-btn {{ background: transparent; background-color: transparent; background-image: none; border: none; border-radius: 999px; color: {}; }}
         .cc-mgr-btn:hover, .cc-dev-btn:hover {{ background-color: rgba(255, 255, 255, 0.10); border-radius: 999px; }}
         tooltip, tooltip.background, tooltip.csd {{ background: transparent; border: none; box-shadow: none; padding: 0; }}
         tooltip > box {{ background-color: {}; background-clip: padding-box; color: {}; border: 1px solid {}; border-radius: 999px; padding: 3px 10px; box-shadow: none; }}
         tooltip label {{ color: {}; font-size: 7.8pt; font-weight: 500; padding: 0; }}",
        fg,
        fg, fg,
        acc,
        bg, fg, card_brd,
        fg
    );
    let p = CssProvider::new(); p.load_from_data(&css);
    gtk4::style_context_add_provider_for_display(display, &p, gtk4::STYLE_PROVIDER_PRIORITY_USER + 2);
}

fn attach_smooth_scroll(sc: &ScrolledWindow) {
    let vadj = sc.vadjustment();
    let target = Rc::new(std::cell::Cell::new(vadj.value()));
    let active = Rc::new(std::cell::Cell::new(false));
    let ctrl = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
    let (va_c, tg_c, ac_c) = (vadj.clone(), target.clone(), active.clone());
    ctrl.connect_scroll(move |_, _dx, dy| {
        let max_v = (va_c.upper() - va_c.page_size()).max(0.0);
        let base = if ac_c.get() { tg_c.get() } else { va_c.value() };
        tg_c.set((base + dy * 46.0).clamp(0.0, max_v));
        if !ac_c.get() {
            ac_c.set(true);
            let (va_t, tg_t, ac_t) = (va_c.clone(), tg_c.clone(), ac_c.clone());
            glib::timeout_add_local(Duration::from_millis(16), move || {
                let max_now = (va_t.upper() - va_t.page_size()).max(0.0);
                let tgt = tg_t.get().clamp(0.0, max_now);
                let cur = va_t.value();
                let diff = tgt - cur;
                if diff.abs() < 0.4 {
                    va_t.set_value(tgt);
                    ac_t.set(false);
                    glib::ControlFlow::Break
                } else {
                    va_t.set_value(cur + diff * 0.36);
                    glib::ControlFlow::Continue
                }
            });
        }
        glib::Propagation::Stop
    });
    sc.add_controller(ctrl);
}

fn animate_drop(win: &Window, rev: &Revealer, opening: bool, is_closing: Rc<RefCell<bool>>) {
    let (w, r) = (win.clone(), rev.clone());
    if opening {
        *is_closing.borrow_mut() = false;
        r.set_reveal_child(false);
        w.set_visible(true);
        w.present();
        glib::timeout_add_local_once(Duration::from_millis(12), move || { r.set_reveal_child(true); });
    } else {
        r.set_reveal_child(false);
        let ic = is_closing.clone();
        glib::timeout_add_local_once(Duration::from_millis(85), move || {
            w.set_visible(false);
            *ic.borrow_mut() = false;
            // Keep warm daemon resident for instantaneous subsequent opens
        });
    }
}

fn main() {

    let home = std::env::var("HOME").unwrap_or_default();
    let sock_path = format!("{}/.cache/cc.sock", home);
    if let Ok(mut s) = UnixStream::connect(&sock_path) {
        let _ = s.write_all(b"t");
        return;
    }

    let lock_p = format!("{}/.cache/lizard-cc.lock", home);
    let _lock_f = std::fs::OpenOptions::new().create(true).write(true).open(&lock_p).ok();
    if let Some(ref f) = _lock_f {
        use std::os::unix::io::AsRawFd;
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            std::thread::sleep(std::time::Duration::from_millis(80));
            if let Ok(mut s) = UnixStream::connect(&sock_path) {
                use std::io::Write;
                let _ = s.write_all(b"t");
            }
            return;
        }
    }

    let app = Application::builder()
        .application_id("local.niri.controlcenter")
        .flags(ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(move |app| {
        let display = gtk4::gdk::Display::default().unwrap();
        let p_st = CssProvider::new();
        p_st.load_from_data(STATIC_CSS);
        gtk4::style_context_add_provider_for_display(&display, &p_st, gtk4::STYLE_PROVIDER_PRIORITY_USER);
        apply_live_css(&display);

        let win = Window::builder().application(app).title("Control Center").build();
        win.set_decorated(false);
        win.add_css_class("cc-window");
        win.init_layer_shell();
        win.set_namespace("lizard-cc");
        win.set_layer(Layer::Top);
        win.set_namespace("lizard-cc");
        win.set_keyboard_mode(KeyboardMode::Exclusive);
        let home = std::env::var("HOME").unwrap_or_default();
        let mut cc_pos = 0u32;
        if let Ok(txt) = fs::read_to_string(format!("{}/.cache/layout-tuner.conf", home)) {
            for line in txt.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    if let Ok(n) = v.trim().parse::<i32>() {
                        match k.trim() {
                            "cc_side" => cc_pos = n as u32,
                            _ => {}
                        }
                    }
                }
            }
        }
        let (anc_t, anc_b, anc_r, anc_l) = match cc_pos {
            1 => (true, false, false, false),  // Top-Center
            2 => (false, true, false, false),  // Bottom-Center
            3 => (false, false, true, false),  // Right-Center
            4 => (false, false, false, true),  // Left-Center
            5 => (true, false, true, false),   // Top-Right
            6 => (true, false, false, true),   // Top-Left
            7 => (false, true, true, false),   // Bottom-Right
            8 => (false, true, false, true),   // Bottom-Left
            _ => (false, false, false, false), // Center
        };
        win.set_anchor(Edge::Top, true);
        win.set_anchor(Edge::Bottom, true);
        win.set_anchor(Edge::Right, true);
        win.set_anchor(Edge::Left, true);

        let last_hide = Rc::new(RefCell::new(Instant::now() - Duration::from_secs(5)));
        let is_closing = Rc::new(RefCell::new(false));
        let rev = Revealer::builder()
            .transition_type(RevealerTransitionType::Crossfade)
            .transition_duration(90)
            .reveal_child(false)
            .build();

        let hide_panel = {
            let (win_h, rev_h, lh, ic) = (win.clone(), rev.clone(), last_hide.clone(), is_closing.clone());
            move || {
                if !win_h.is_visible() || *ic.borrow() { return; }
                *ic.borrow_mut() = true;
                *lh.borrow_mut() = Instant::now();
                animate_drop(&win_h, &rev_h, false, ic.clone());
            }
        };

        // Kept open during scrolling/menus; close via Esc, Close button, or toggling lizard-cc
        let kc = EventControllerKey::new();
        let hp_k = hide_panel.clone();
        kc.connect_key_pressed(move |_, k, _, _| {
            if k == gtk4::gdk::Key::Escape { hp_k(); glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        win.add_controller(kc);
        let opened_at = Rc::new(RefCell::new(Instant::now()));

        let root = GtkBox::new(Orientation::Horizontal, 10);
        root.set_size_request(616, 508);
        root.add_css_class("cc-card");

        let top_card = GtkBox::new(Orientation::Vertical, 0); top_card.set_vexpand(false);
        top_card.add_css_class("cc-studio-card");
        top_card.add_css_class("cc-top-toggles");

        let flow = gtk4::FlowBox::new();
        flow.set_max_children_per_line(5);
        flow.set_min_children_per_line(5);
        flow.set_homogeneous(true);
        flow.set_column_spacing(8);
        flow.set_row_spacing(8); 
        flow.set_selection_mode(gtk4::SelectionMode::None);
        flow.set_valign(Align::Center);
        flow.set_vexpand(true);

        let top_sc = ScrolledWindow::builder()
            .min_content_height(100).max_content_height(100)
            .hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::External)
            .child(&flow).build();
        top_sc.set_kinetic_scrolling(true);
        top_sc.set_valign(Align::Center);
        let top_sc_ctrl = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
        let t_vadj = top_sc.vadjustment();
        top_sc_ctrl.connect_scroll(move |_, _dx, dy| {
            let max_v = (t_vadj.upper() - t_vadj.page_size()).max(0.0);
            t_vadj.set_value((t_vadj.value() + dy * 52.0).clamp(0.0, max_v));
            glib::Propagation::Stop
        });
        top_sc.add_controller(top_sc_ctrl);
        top_card.append(&top_sc);

        let mk_sq_tile = |ico_name: &str, tip: &str| -> Button {
            let b = make_round_btn(ico_name, tip);
            b.set_size_request(46, 46); b.set_halign(Align::Center); b.set_valign(Align::Center);
            b
        };

        let w_btn = mk_sq_tile("preferences-system-network-symbolic", "Network Menu");
        let b_btn = mk_sq_tile("bluetooth-active-symbolic", "Bluetooth Menu");
        let h_btn = mk_sq_tile("network-wireless-hotspot-symbolic", "Wi-Fi Hotspot");
        let a_btn = mk_sq_tile("airplane-mode-symbolic", "Airplane Mode");
        let d_btn = mk_sq_tile("notifications-disabled-symbolic", "Do Not Disturb");
        let n_btn = mk_sq_tile("weather-clear-night-symbolic", "Night Light");
        for btn in [&w_btn, &b_btn, &h_btn, &a_btn, &d_btn, &n_btn] { flow.insert(btn, -1); }

        for (ico, tip, prog, args) in [
            ("camera-photo-symbolic", "Screenshot", "bash", &["-c", "sleep 0.2 && ~/.local/bin/screenshot-edit"][..]),
            ("utilities-system-monitor-symbolic", "Boost RAM", "bash", &["-c", "~/.local/bin/lizard-memboost"][..]),
        ] {
            let b = mk_sq_tile(ico, tip);
            let hp = hide_panel.clone();
            b.connect_clicked(move |_| { spawn_bg(prog, args); hp(); });
            flow.insert(&b, -1);
        }
        let slp_btn = mk_sq_tile("system-suspend-symbolic", "Sleep");
        let lck_btn = mk_sq_tile("system-lock-screen-symbolic", "Lock Screen");
        let reb_btn = mk_sq_tile("system-reboot-symbolic", "Reboot");
        let pwr_btn = mk_sq_tile("system-shutdown-symbolic", "Power Off");
        pwr_btn.add_css_class("danger");
        let drawer = GtkBox::new(Orientation::Vertical, 5);
        drawer.add_css_class("cc-drawer"); drawer.set_visible(false);
        let drawer_sc = ScrolledWindow::builder().max_content_height(210).propagate_natural_height(true).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::External).child(&drawer).build();
        drawer_sc.set_kinetic_scrolling(false);
        attach_smooth_scroll(&drawer_sc);
        let drawer_rev = Revealer::builder().transition_type(RevealerTransitionType::SlideDown).transition_duration(180).reveal_child(false).child(&drawer_sc).build();
        drawer_rev.set_visible(false); drawer_rev.set_vexpand(false);
        {
            let drev = drawer_rev.clone();
            drawer.connect_visible_notify(move |d| {
                if !d.is_visible() {
                    if drev.reveals_child() { drev.set_reveal_child(false); }
                    let dr_h = drev.clone();
                    glib::timeout_add_local_once(Duration::from_millis(135), move || {
                        if !dr_h.reveals_child() { dr_h.set_visible(false); }
                    });
                }
            });
        }
        top_card.append(&drawer_rev);

        let add_form = GtkBox::new(Orientation::Vertical, 5); add_form.add_css_class("cc-drawer"); add_form.set_visible(false);
        let name_in = Entry::builder().placeholder_text("Label (e.g. Terminal)").build(); name_in.add_css_class("cc-entry");
        let cmd_in = Entry::builder().placeholder_text("Command (e.g. foot)").build(); cmd_in.add_css_class("cc-entry");
        let icon_in = Entry::builder().placeholder_text("Icon (default: utilities-terminal-symbolic)").build(); icon_in.add_css_class("cc-entry");
        let form_btns = GtkBox::new(Orientation::Horizontal, 6);
        let save_b = left_btn("Add", "cc-mgr-btn"); save_b.set_hexpand(true);
        let canc_b = left_btn("Cancel", "cc-dev-btn");
        form_btns.append(&save_b); form_btns.append(&canc_b);
        add_form.append(&name_in); add_form.append(&cmd_in); add_form.append(&icon_in); add_form.append(&form_btns);
        let add_rev = Revealer::builder().transition_type(RevealerTransitionType::SlideDown).transition_duration(140).reveal_child(false).child(&add_form).build();
        add_rev.set_visible(false);
        {
            let arev = add_rev.clone();
            add_form.connect_visible_notify(move |f| {
                if f.is_visible() {
                    arev.set_visible(true);
                    let ar_o = arev.clone();
                    glib::timeout_add_local_once(Duration::from_millis(8), move || { ar_o.set_reveal_child(true); });
                } else {
                    arev.set_reveal_child(false);
                    let ar_h = arev.clone();
                    glib::timeout_add_local_once(Duration::from_millis(145), move || {
                        if !ar_h.reveals_child() { ar_h.set_visible(false); }
                    });
                }
            });
        }
        top_card.append(&add_rev);

        let d_mode: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
        let pop = {
            let (drawer, drawer_sc, drawer_rev, af_hide, d_mode, hp_m, win_p) = (drawer.clone(), drawer_sc.clone(), drawer_rev.clone(), add_form.clone(), d_mode.clone(), hide_panel.clone(), win.clone());
            let (wb_p, bb_p, hb_p, ab_p, db_p, nb_p) = (w_btn.clone(), b_btn.clone(), h_btn.clone(), a_btn.clone(), d_btn.clone(), n_btn.clone());
            move |mode: &str| {
                if drawer_rev.reveals_child() && drawer.is_visible() && *d_mode.borrow() == mode {
                    drawer_rev.set_reveal_child(false);
                    let dc = drawer.clone();
                    glib::timeout_add_local_once(Duration::from_millis(225), move || { dc.set_visible(false); });
                    return;
                }
                let was_open = drawer_rev.reveals_child();
                *d_mode.borrow_mut() = mode.into();
                af_hide.set_visible(false);
                while let Some(c) = drawer.first_child() { drawer.remove(&c); }
                drawer.set_visible(true);
                drawer_rev.set_visible(true);
                drawer_rev.set_transition_type(RevealerTransitionType::SlideDown);
                if !was_open {
                    let drev_open = drawer_rev.clone();
                    glib::timeout_add_local_once(Duration::from_millis(8), move || { drev_open.set_reveal_child(true); });
                }
                match mode {
                    "wifi" => {
                        let is_on = wb_p.has_css_class("active");
                        let tog = left_btn(if is_on { "⏻  Turn Wi-Fi Off" } else { "⏻  Turn Wi-Fi On" }, "cc-mgr-btn");
                        let (dr_t, wb_t) = (drawer.clone(), wb_p.clone());
                        tog.connect_clicked(move |_| {
                            let next = !is_on;
                            spawn_bg("nmcli", &["radio", "wifi", if next { "on" } else { "off" }]);
                            if next { wb_t.add_css_class("active"); } else { wb_t.remove_css_class("active"); }
                            dr_t.set_visible(false);
                            
                        });
                        drawer.append(&tog);

                        let loading = Label::new(Some("Scanning networks..."));
                        loading.set_xalign(0.5);
                        drawer.append(&loading);

                        let (tx_d, rx_d) = mpsc::channel();
                        thread::spawn(move || {
                            let devs = run_out("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "dev"]);
                            let saved = run_out("nmcli", &["-t", "-f", "NAME", "con", "show"]);
                            let wifi = run_out("nmcli", &["-t", "-f", "ACTIVE,SIGNAL,SECURITY,SSID", "dev", "wifi", "list"]);
                            let _ = tx_d.send((devs, saved, wifi));
                        });
                        let (dr_async, win_a) = (drawer.clone(), win_p.clone());
                        glib::timeout_add_local(Duration::from_millis(15), move || {
                            let Ok((d0, d1, d2)) = rx_d.try_recv() else { return glib::ControlFlow::Continue; };
                            if !dr_async.is_visible() { return glib::ControlFlow::Break; }
                            if loading.parent().is_some() { dr_async.remove(&loading); }
                            let mut kids = Vec::new();
                            let mut ch = dr_async.first_child();
                            while let Some(w) = ch { ch = w.next_sibling(); kids.push(w); }
                            for w in kids.into_iter().skip(1) { dr_async.remove(&w); }
                            for dl in d0.lines() {
                                let dp: Vec<&str> = dl.splitn(4, ':').collect();
                                if dp.len() >= 3 && (dp[1] == "ethernet" || dp[1] == "gsm" || dp[1] == "bt") && dp[2] != "unavailable" {
                                    let conn = dp[2] == "connected";
                                    let dev = dp[0].to_string();
                                    let lbl = format!("{}{} ({} • {})", if conn { "✓    " } else { "   " }, if dp.get(3).unwrap_or(&"").is_empty() { &dev } else { dp[3] }, dev, dp[1]);
                                    let eb = left_btn(&lbl, "cc-dev-btn");
                                    let (dr, wc) = (dr_async.clone(), win_a.clone());
                                    eb.connect_clicked(move |_| {
                                        spawn_bg("nmcli", &["dev", if conn { "disconnect" } else { "connect" }, &dev]);
                                        dr.set_visible(false); wc.set_default_size(450, 700);
                                    });
                                    dr_async.append(&eb);
                                }
                            }
                            let saved_list: Vec<&str> = d1.lines().collect();
                            let mut seen = Vec::new();
                            for line in d2.lines() {
                                let p: Vec<&str> = line.splitn(4, ':').collect();
                                if p.len() == 4 && !p[3].is_empty() && !seen.contains(&p[3].to_string()) && seen.len() < 4 {
                                    seen.push(p[3].to_string());
                                    let active = p[0] == "yes";
                                    let ssid = p[3].to_string();
                                    let known = active || saved_list.contains(&ssid.as_str()) || p[2].is_empty();
                                    let b = left_btn(&format!("{}{} ({}%)", if active { "✓ " } else { "" }, ssid, p[1]), "cc-dev-btn");
                                    let (dr, w_c) = (dr_async.clone(), win_a.clone());
                                    b.connect_clicked(move |_| {
                                        if known {
                                            spawn_bg("nmcli", &["dev", "wifi", "connect", &ssid]);
                                            dr.set_visible(false); w_c.set_default_size(450, 700);
                                        } else {
                                            while let Some(c) = dr.first_child() { dr.remove(&c); }
                                            let hdr = Label::new(Some(&format!("Password for {}", ssid))); hdr.set_xalign(0.5);
                                            let pw = PasswordEntry::new(); pw.set_show_peek_icon(true); pw.add_css_class("cc-entry");
                                            let row = GtkBox::new(Orientation::Horizontal, 6);
                                            let ok = left_btn("Connect", "cc-mgr-btn"); ok.set_hexpand(true);
                                            let cancel = left_btn("Cancel", "cc-dev-btn");
                                            let (s1, p1, d1, w1) = (ssid.clone(), pw.clone(), dr.clone(), w_c.clone());
                                            ok.connect_clicked(move |_| { spawn_bg("nmcli", &["dev", "wifi", "connect", &s1, "password", &p1.text()]); d1.set_visible(false); w1.set_default_size(616, 508); });
                                            let (d2, w2) = (dr.clone(), w_c.clone());
                                            cancel.connect_clicked(move |_| { d2.set_visible(false); w2.set_default_size(440, 640); });
                                            row.append(&ok); row.append(&cancel); dr.append(&hdr); dr.append(&pw); dr.append(&row); pw.grab_focus();
                                        }
                                    });
                                    dr_async.append(&b);
                                }
                            }
                            let add_btn = left_btn("  Network Info & QR", "cc-dev-btn");
                            let dr_q_outer = dr_async.clone();
                            add_btn.connect_clicked(move |_| {
                                while let Some(c) = dr_q_outer.first_child() { dr_q_outer.remove(&c); }
                                let (ssid, pass, iface, ip, gw, dns) = read_wifi_details();
                                let box_p = GtkBox::new(Orientation::Vertical, 3); box_p.add_css_class("cc-prop-box");
                                for line in [format!("Net: {}", if ssid.is_empty() { "Offline" } else { &ssid }), format!("Dev: {} | IP: {}", iface, ip), format!("GW: {} | DNS: {}", gw, dns)] {
                                    let l = Label::new(Some(&line)); l.set_xalign(0.0); box_p.append(&l);
                                }
                                dr_q_outer.append(&box_p);
                                if !ssid.is_empty() {
                                    let qr_btn = left_btn("  Show Wi-Fi QR Code", "cc-dev-btn");
                                    let (dr_q, s_q, p_q) = (dr_q_outer.clone(), ssid.clone(), pass.clone());
                                    qr_btn.connect_clicked(move |b| {
                                        b.set_visible(false);
                                        let qr = Label::new(Some(&wifi_qr_ascii(&s_q, &p_q)));
                                        qr.add_css_class("cc-qr"); qr.set_halign(Align::Center);
                                        dr_q.append(&qr);
                                        if let Some(w) = dr_q.root().and_downcast::<Window>() { w.set_default_size(450, 760); }
                                    });
                                    dr_q_outer.append(&qr_btn);
                                }
                            });
                            dr_async.append(&add_btn);
                            glib::ControlFlow::Break
                        });
                    }
                    "bt" => {
                        let is_on = bb_p.has_css_class("active");
                        let tog = left_btn(if is_on { "⏻  Turn Bluetooth Off" } else { "⏻  Turn Bluetooth On" }, "cc-mgr-btn");
                        let (dr_t, bb_t) = (drawer.clone(), bb_p.clone());
                        tog.connect_clicked(move |_| {
                            let next = !is_on;
                            spawn_bg("bluetoothctl", &["power", if next { "on" } else { "off" }]);
                            if next { bb_t.add_css_class("active"); } else { bb_t.remove_css_class("active"); }
                            dr_t.set_visible(false);
                            
                        });
                        drawer.append(&tog);

                        let (tx_d, rx_d) = mpsc::channel();
                        thread::spawn(move || {
                            let devs = run_out("bluetoothctl", &["devices"]);
                            let mut infos = String::new();
                            for l in devs.lines().take(4) {
                                let parts: Vec<&str> = l.splitn(3, ' ').collect();
                                if parts.len() == 3 {
                                    let info = run_out("bluetoothctl", &["info", parts[1]]);
                                    let conn = info.contains("Connected: yes");
                                    let bat = info.lines().find(|x| x.contains("Battery Percentage:"))
                                        .and_then(|x| x.split('(').nth(1)).and_then(|s| s.split(')').next())
                                        .map(|pct| format!(" ({}%)", pct)).unwrap_or_default();
                                    infos.push_str(&format!("{}|{}|{}|{}\n", parts[1], parts[2], if conn { "1" } else { "0" }, bat));
                                }
                            }
                            let _ = tx_d.send(infos);
                        });
                        let (dr_async, hp_async, win_a) = (drawer.clone(), hp_m.clone(), win_p.clone());
                        glib::timeout_add_local(Duration::from_millis(15), move || {
                            let Ok(d2) = rx_d.try_recv() else { return glib::ControlFlow::Continue; };
                            for line in d2.lines() {
                                let p: Vec<&str> = line.splitn(4, '|').collect();
                                if p.len() == 4 {
                                    let mac = p[0].to_string();
                                    let conn = p[2] == "1";
                                    let b = left_btn(&format!("{}{}{}", if conn { "✓ " } else { "" }, p[1], p[3]), "cc-dev-btn");
                                    let (dr, w_c) = (dr_async.clone(), win_a.clone());
                                    b.connect_clicked(move |_| {
                                        spawn_bg("bluetoothctl", &[if conn { "disconnect" } else { "connect" }, &mac]);
                                        dr.set_visible(false); w_c.set_default_size(450, 700);
                                    });
                                    dr_async.append(&b);
                                }
                            }
                            let scan = left_btn("  Scan Devices (5s)", "cc-dev-btn");
                            let (dr_s, w_s) = (dr_async.clone(), win_a.clone());
                            scan.connect_clicked(move |_| { spawn_bg("bluetoothctl", &["--timeout", "5", "scan", "on"]); dr_s.set_visible(false); w_s.set_default_size(616, 508); });
                            dr_async.append(&scan);

                            let mgr = left_btn("Bluetooth Manager ↗", "cc-dev-btn");
                            let h2 = hp_async.clone();
                            mgr.connect_clicked(move |_| { spawn_bg("blueman-manager", &[]); h2(); });
                            dr_async.append(&mgr);
                            glib::ControlFlow::Break
                        });
                    }
                    "hotspot" => {
                        let is_on = hb_p.has_css_class("active");
                        let info = Label::new(Some(if is_on { "Hotspot is active" } else { "Share Wi-Fi via Hotspot" }));
                        info.set_xalign(0.5);
                        drawer.append(&info);
                        let tog = left_btn(if is_on { "⏻  Stop Hotspot" } else { "  Start Hotspot" }, "cc-mgr-btn");
                        let (dr_t, hb_t) = (drawer.clone(), hb_p.clone());
                        tog.connect_clicked(move |_| {
                            if is_on { spawn_bg("nmcli", &["con", "down", "Hotspot"]); hb_t.remove_css_class("active"); }
                            else { spawn_bg("nmcli", &["dev", "wifi", "hotspot", "con-name", "Hotspot", "ssid", "Niri-Mocha", "password", "12345678"]); hb_t.add_css_class("active"); }
                            dr_t.set_visible(false); 
                        });
                        drawer.append(&tog);
                    }
                    "airplane" => {
                        let is_on = ab_p.has_css_class("active");
                        let tog = left_btn(if is_on { "  Disable Airplane Mode" } else { "  Enable Airplane Mode" }, "cc-mgr-btn");
                        let (dr_t, ab_t) = (drawer.clone(), ab_p.clone());
                        tog.connect_clicked(move |_| {
                            let next = !is_on;
                            spawn_bg("rfkill", &[if next { "block" } else { "unblock" }, "all"]);
                            if next { ab_t.add_css_class("active"); } else { ab_t.remove_css_class("active"); }
                            dr_t.set_visible(false); 
                        });
                        drawer.append(&tog);
                    }
                    "dnd" => {
                        let is_on = db_p.has_css_class("active");
                        let tog = left_btn(if is_on { "  Turn DND Off" } else { "  Turn DND On" }, "cc-mgr-btn");
                        let (dr_t, db_t) = (drawer.clone(), db_p.clone());
                        tog.connect_clicked(move |_| {
                            let next = !is_on;
                            let dnd_p = format!("{}/.cache/lizard-notify-dnd", std::env::var("HOME").unwrap_or_default());
                            if next { db_t.add_css_class("active"); let _ = fs::write(&dnd_p, "1"); }
                            else { db_t.remove_css_class("active"); let _ = fs::remove_file(&dnd_p); }
                            dr_t.set_visible(false); 
                        });
                        drawer.append(&tog);
                    }
                    "nl" => {
                        let off_b = left_btn("⏻  Night Light Off", "cc-dev-btn");
                        let warm_b = left_btn("  Warm (4500K)", "cc-dev-btn");
                        let deep_b = left_btn("  Extra Warm (3500K)", "cc-dev-btn");
                        let (dr1, nb1, w1) = (drawer.clone(), nb_p.clone(), win_p.clone());
                        off_b.connect_clicked(move |_| { spawn_bg("pkill", &["-x", "gammastep"]); nb1.remove_css_class("active"); dr1.set_visible(false); w1.set_default_size(616, 508); });
                        let (dr2, nb2, w2) = (drawer.clone(), nb_p.clone(), win_p.clone());
                        warm_b.connect_clicked(move |_| { spawn_bg("pkill", &["-x", "gammastep"]); glib::timeout_add_local_once(Duration::from_millis(120), || spawn_bg("gammastep", &["-P", "-O", "4500"])); nb2.add_css_class("active"); dr2.set_visible(false); w2.set_default_size(440, 640); });
                        let (dr3, nb3, w3) = (drawer.clone(), nb_p.clone(), win_p.clone());
                        deep_b.connect_clicked(move |_| { spawn_bg("pkill", &["-x", "gammastep"]); glib::timeout_add_local_once(Duration::from_millis(120), || spawn_bg("gammastep", &["-P", "-O", "3500"])); nb3.add_css_class("active"); dr3.set_visible(false); w3.set_default_size(616, 508); });
                        drawer.append(&off_b); drawer.append(&warm_b); drawer.append(&deep_b);
                    }
                    "confirm_sleep" | "confirm_lock" | "confirm_reboot" | "confirm_poweroff" => {
                        let (label, prog, arg): (&str, &'static str, &'static str) = match mode {
                            "confirm_sleep" => ("  Confirm Sleep", "lizard-power", "suspend"),
                            "confirm_lock" => ("  Confirm Lock Screen", "swaylock", ""),
                            "confirm_reboot" => ("  Confirm Reboot", "lizard-power", "reboot"),
                            _ => ("⏻  Confirm Power Off", "lizard-power", "poweroff"),
                        };
                        let row = GtkBox::new(Orientation::Horizontal, 6);
                        let ok_b = left_btn(label, "cc-mgr-btn");
                        ok_b.set_hexpand(true);
                        let no_b = left_btn("Cancel", "cc-dev-btn");
                        let (dr1, dsc1, hp1) = (drawer.clone(), drawer_sc.clone(), hp_m.clone());
                        ok_b.connect_clicked(move |_| {
                            dr1.set_visible(false); dsc1.set_visible(false);
                            hp1();
                            if arg.is_empty() { spawn_bg(prog, &[]); } else { spawn_bg(prog, &[arg]); }
                        });
                        let (dr2, dsc2) = (drawer.clone(), drawer_sc.clone());
                        no_b.connect_clicked(move |_| { dr2.set_visible(false); dsc2.set_visible(false); });
                        row.append(&ok_b); row.append(&no_b);
                        drawer.append(&row);
                    }
                    _ => {}
                }
            }
        };

        { let p = pop.clone(); w_btn.connect_clicked(move |_| p("wifi")); }
        { let p = pop.clone(); b_btn.connect_clicked(move |_| p("bt")); }
        { let p = pop.clone(); h_btn.connect_clicked(move |_| p("hotspot")); }
        { let p = pop.clone(); a_btn.connect_clicked(move |_| p("airplane")); }
        { let p = pop.clone(); d_btn.connect_clicked(move |_| p("dnd")); }
        { let p = pop.clone(); n_btn.connect_clicked(move |_| p("nl")); }
        { let p = pop.clone(); slp_btn.connect_clicked(move |_| p("confirm_sleep")); }
        { let p = pop.clone(); lck_btn.connect_clicked(move |_| p("confirm_lock")); }
        { let p = pop.clone(); reb_btn.connect_clicked(move |_| p("confirm_reboot")); }
        { let p = pop.clone(); pwr_btn.connect_clicked(move |_| p("confirm_poweroff")); }

        let viz_card = GtkBox::new(Orientation::Vertical, 0);
        viz_card.add_css_class("cc-studio-card");
        let viz_area = gtk4::DrawingArea::new();
        viz_area.set_content_height(38); viz_area.set_hexpand(true);
        let viz_phase = Rc::new(RefCell::new(0.0f64));
        let viz_active = Rc::new(RefCell::new(false));
        let (vp_d, va_d) = (viz_phase.clone(), viz_active.clone());
        viz_area.set_draw_func(move |_, cr, w, h| {
            let (_, _, fg, acc, _) = live_colors();
            let parse_rgb = |hx: &str| -> (f64, f64, f64) {
                let s = hx.trim_start_matches('#');
                if s.len() >= 6 { (u8::from_str_radix(&s[0..2], 16).unwrap_or(180) as f64 / 255.0, u8::from_str_radix(&s[2..4], 16).unwrap_or(196) as f64 / 255.0, u8::from_str_radix(&s[4..6], 16).unwrap_or(255) as f64 / 255.0) } else { (0.71, 0.77, 1.0) }
            };
            let (ar, ag, ab) = parse_rgb(&acc); let (fr, fg_c, fb) = parse_rgb(&fg);
            let (bars, gap, ph, active) = (32, 3.0, *vp_d.borrow(), *va_d.borrow());
            let bw = ((w as f64 - gap * (bars - 1) as f64) / bars as f64).max(2.0);
            for i in 0..bars {
                let x = i as f64 * (bw + gap);
                let amp = if active { (0.14 + ((i as f64 * 0.42 + ph).sin() + 1.0) * 0.35 + ((i as f64 * 0.78 - ph * 1.4).cos() + 1.0) * 0.25).clamp(0.12, 0.96) } else { 0.12 + ((i as f64 * 0.3 + ph * 0.25).sin().abs() * 0.08) };
                let bh = (h as f64 * amp).max(3.0); let y = (h as f64 - bh) * 0.5;
                if active { cr.set_source_rgba(ar, ag, ab, 0.35 + amp * 0.65); } else { cr.set_source_rgba(fr, fg_c, fb, 0.22); }
                let r = (bw * 0.5).min(bh * 0.5); cr.new_sub_path(); cr.arc(x + bw - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0); cr.arc(x + bw - r, y + bh - r, r, 0.0, std::f64::consts::FRAC_PI_2); cr.arc(x + r, y + bh - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI); cr.arc(x + r, y + r, r, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2); cr.close_path(); let _ = cr.fill();
            }
        });
        let (vp_t, va_t) = (viz_phase.clone(), viz_area.clone());
        glib::timeout_add_local(Duration::from_millis(45), move || { if va_t.is_visible() { *vp_t.borrow_mut() += 0.22; va_t.queue_draw(); } glib::ControlFlow::Continue });
        viz_card.append(&viz_area);

        let fixed_count = 8i32;
        let render_dock: Rc<RefCell<Option<Box<dyn Fn()>>>> = Rc::new(RefCell::new(None));
        let rd_clone = render_dock.clone();
        let (fl_c, af_c, dr_sc_c, hp_d) = (flow.clone(), add_form.clone(), drawer_rev.clone(), hide_panel.clone());
        *render_dock.borrow_mut() = Some(Box::new(move || {
            while let Some(child) = fl_c.child_at_index(fixed_count) { fl_c.remove(&child); }
            for (ico, tip, cmd) in [("preferences-system-symbolic", "Settings", "~/.local/bin/lizard-settings"), ("preferences-desktop-wallpaper-symbolic", "Wallpaper Picker", "~/.local/bin/wallpaper-picker"), ("preferences-color-symbolic", "Color Picker", "~/.local/bin/color-picker")] {
                let b = make_round_btn(ico, tip); b.set_size_request(46, 46);
                let (hp, c_str) = (hp_d.clone(), cmd.to_string());
                b.connect_clicked(move |_| { spawn_bg("bash", &["-c", &c_str]); hp(); }); fl_c.insert(&b, -1);
            }
            let cfg_p = format!("{}/.config/lizard-cc/shortcuts.txt", std::env::var("HOME").unwrap_or_default());
            if let Ok(content) = fs::read_to_string(&cfg_p) {
                for (idx, line) in content.lines().enumerate() {
                    let parts: Vec<&str> = line.splitn(3, '|').collect();
                    if parts.len() == 3 && !parts[2].trim().is_empty() {
                        let tip = format!("{} (Right-click to remove)", parts[0].trim());
                        let ico = if parts[1].trim().is_empty() { "utilities-terminal-symbolic" } else { parts[1].trim() };
                        let (cmd, hp) = (parts[2].trim().to_string(), hp_d.clone());
                        let b = make_round_btn(ico, &tip); b.set_size_request(46, 46);
                        b.connect_clicked(move |_| { spawn_bg("bash", &["-c", &cmd]); hp(); });
                        let rc_click = GestureClick::builder().button(3).build();
                        let (cfg_rm, rd_rm) = (cfg_p.clone(), rd_clone.clone());
                        rc_click.connect_pressed(move |_, _, _, _| {
                            if let Ok(cur) = fs::read_to_string(&cfg_rm) {
                                let kept: Vec<&str> = cur.lines().enumerate().filter(|(i, _)| *i != idx).map(|(_, l)| l).collect();
                                let _ = fs::write(&cfg_rm, kept.join("\n") + if kept.is_empty() { "" } else { "\n" });
                            }
                            if let Some(ref f) = *rd_rm.borrow() { f(); }
                        });
                        b.add_controller(rc_click); fl_c.insert(&b, -1);
                    }
                }
            }
            let plus_b = make_round_btn("list-add-symbolic", "Add Custom Shortcut"); plus_b.set_size_request(46, 46);
            let (af_t, dr_t) = (af_c.clone(), dr_sc_c.clone());
            plus_b.connect_clicked(move |_| { let nv = !af_t.is_visible(); if nv { dr_t.set_visible(false); } af_t.set_visible(nv); if !nv {  } });
            fl_c.insert(&plus_b, -1);
        }));
        if let Some(ref f) = *render_dock.borrow() { f(); }
        let (ni, ci, ii, af_s, rd_s) = (name_in.clone(), cmd_in.clone(), icon_in.clone(), add_form.clone(), render_dock.clone());
        save_b.connect_clicked(move |_| {
            let cmd_val = ci.text().trim().to_string();
            if !cmd_val.is_empty() {
                let name_val = if ni.text().trim().is_empty() { cmd_val.clone() } else { ni.text().trim().to_string() };
                let ico_val = if ii.text().trim().is_empty() { "utilities-terminal-symbolic".into() } else { ii.text().trim().to_string() };
                let dir = format!("{}/.config/lizard-cc", std::env::var("HOME").unwrap_or_default());
                let _ = fs::create_dir_all(&dir);
                let cfg_p = format!("{}/shortcuts.txt", dir);
                let mut cur = fs::read_to_string(&cfg_p).unwrap_or_default();
                if !cur.is_empty() && !cur.ends_with('\n') { cur.push('\n'); }
                cur.push_str(&format!("{}|{}|{}\n", name_val, ico_val, cmd_val));
                let _ = fs::write(&cfg_p, cur); ni.set_text(""); ci.set_text(""); ii.set_text("");
            }
            af_s.set_visible(false); 
            if let Some(ref f) = *rd_s.borrow() { f(); }
        });
        let af_cancel = add_form.clone();
        canc_b.connect_clicked(move |_| { af_cancel.set_visible(false);  });
        let left_bento = GtkBox::new(Orientation::Vertical, 10);
        left_bento.set_hexpand(true);
        left_bento.set_vexpand(true);
        left_bento.append(&top_card);
        left_bento.append(&viz_card);
        let bottom_split = GtkBox::new(Orientation::Vertical, 10); bottom_split.set_vexpand(true);
        let status_row = GtkBox::new(Orientation::Horizontal, 8);
        status_row.set_hexpand(true);
        status_row.set_vexpand(false);
        status_row.set_homogeneous(true);

        let mk_stat_pill = |ico_name: &str, k_txt: &str, v_init: &str| -> (Button, Label) {
            let b = Button::new();
            b.add_css_class("cc-studio-card");
            b.add_css_class("cc-stat-pill");
            b.set_hexpand(true);
            b.set_size_request(-1, 50);
            let hb = GtkBox::new(Orientation::Horizontal, 8);
            hb.set_halign(Align::Fill);
            hb.set_valign(Align::Center);
            let ico_wrap = GtkBox::new(Orientation::Horizontal, 0);
            ico_wrap.add_css_class("cc-top-act");
            ico_wrap.set_size_request(34, 34);
            ico_wrap.set_hexpand(false);
            ico_wrap.set_halign(Align::Start);
            ico_wrap.set_valign(Align::Center);
            let ico = GtkImage::from_icon_name(ico_name);
            ico.set_pixel_size(15);
            ico.set_halign(Align::Center);
            ico.set_valign(Align::Center);
            ico.set_hexpand(true);
            ico_wrap.append(&ico);
            let vb = GtkBox::new(Orientation::Vertical, 1);
            vb.set_valign(Align::Center);
            vb.set_hexpand(true);
            let kl = Label::new(Some(k_txt));
            kl.add_css_class("cc-stat-k");
            kl.set_xalign(0.0);
            kl.set_halign(Align::Start);
            let vl = Label::new(Some(v_init));
            vl.add_css_class("cc-stat-v");
            vl.set_xalign(0.0);
            vl.set_halign(Align::Start);
            vl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            vl.set_max_width_chars(9);
            vb.append(&kl);
            vb.append(&vl);
            hb.append(&ico_wrap);
            hb.append(&vb);
            b.set_child(Some(&hb));
            (b, vl)
        };

        let (wifi_pill, wifi_val) = mk_stat_pill("network-wireless-signal-excellent-symbolic", "NETWORK", "Online");
        let (bt_pill, bt_val) = mk_stat_pill("bluetooth-active-symbolic", "BLUETOOTH", "Ready");
        let (perf_pill, perf_val) = mk_stat_pill("power-profile-balanced-symbolic", "PROFILE", "Balanced");

        { let p = pop.clone(); wifi_pill.connect_clicked(move |_| p("wifi")); }
        { let p = pop.clone(); bt_pill.connect_clicked(move |_| p("bt")); }
        {
            let pv = perf_val.clone();
            perf_pill.connect_clicked(move |_| {
                let cur = run_out("powerprofilesctl", &["get"]);
                let next = match cur.trim() {
                    "power-saver" => "balanced",
                    "balanced" => "performance",
                    _ => "power-saver",
                };
                spawn_bg("powerprofilesctl", &["set", next]);
                let nice = match next {
                    "performance" => "Turbo",
                    "power-saver" => "Saver",
                    _ => "Balanced",
                };
                pv.set_text(nice);
            });
        }

        status_row.append(&wifi_pill);
        status_row.append(&bt_pill);
        status_row.append(&perf_pill);
        bottom_split.append(&status_row);

        {
            let w_st = win.clone();
            let (wv, bv, pv) = (wifi_val.clone(), bt_val.clone(), perf_val.clone());
            let sync_pills = move || {
                let (tx, rx) = mpsc::channel();
                thread::spawn(move || {
                    let ssid = run_out("sh", &["-c", r#"nmcli -t -f active,ssid dev wifi 2>/dev/null | awk -F: '$1=="yes"{print $2; exit}'"#]);
                    let w_txt = if !ssid.is_empty() {
                        ssid
                    } else {
                        let eth = run_out("sh", &["-c", "nmcli -t -f type,state dev 2>/dev/null | grep ':connected' | head -n1 | cut -d: -f1"]);
                        if eth.is_empty() { "Offline".into() } else { "Wired".into() }
                    };
                    let btd = run_out("sh", &["-c", "bluetoothctl devices Connected 2>/dev/null | head -n1 | cut -d' ' -f3-"]);
                    let b_txt = if !btd.is_empty() {
                        btd
                    } else {
                        let bpwr = run_out("sh", &["-c", "bluetoothctl show 2>/dev/null | awk '/Powered:/{print $2; exit}'"]);
                        if bpwr == "yes" { "Ready".into() } else { "Off".into() }
                    };
                    let prof = run_out("powerprofilesctl", &["get"]);
                    let p_txt = match prof.trim() {
                        "performance" => "Turbo".into(),
                        "power-saver" => "Saver".into(),
                        "balanced" => "Balanced".into(),
                        _ => {
                            let mut out_s = "Balanced".into();
                            if let Ok(mem) = fs::read_to_string("/proc/meminfo") {
                                let (mut tot, mut avail) = (0u64, 0u64);
                                for l in mem.lines() {
                                    if l.starts_with("MemTotal:") { tot = l.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0); }
                                    else if l.starts_with("MemAvailable:") { avail = l.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0); }
                                }
                                if tot > 0 {
                                    out_s = format!("{:.1}G RAM", tot.saturating_sub(avail) as f64 / 1048576.0);
                                }
                            }
                            out_s
                        }
                    };
                    let _ = tx.send((w_txt, b_txt, p_txt));
                });
                let (wv2, bv2, pv2) = (wv.clone(), bv.clone(), pv.clone());
                glib::timeout_add_local(Duration::from_millis(25), move || {
                    if let Ok((wt, bt, pt)) = rx.try_recv() {
                        wv2.set_text(&wt);
                        bv2.set_text(&bt);
                        pv2.set_text(&pt);
                        glib::ControlFlow::Break
                    } else {
                        glib::ControlFlow::Continue
                    }
                });
            };
            sync_pills();
            glib::timeout_add_local(Duration::from_millis(2200), move || {
                if w_st.is_visible() {
                    sync_pills();
                }
                glib::ControlFlow::Continue
            });
        }

        let sliders_card = GtkBox::new(Orientation::Vertical, 10);
        sliders_card.add_css_class("cc-studio-card");
        sliders_card.set_hexpand(true);
        sliders_card.set_vexpand(false);

        let (v_s, m_s, b_s) = (
            Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 2.0),
            Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 2.0),
            Scale::with_range(Orientation::Horizontal, 5.0, 100.0, 2.0),
        );
        let mk_h_row = |sc: &Scale, ico_name: &str, tip: &str, prog: &'static str, arg_prefix: &'static str, allow_mute: bool| -> (Button, GtkImage) {
            let row = GtkBox::new(Orientation::Horizontal, 10);
            row.set_hexpand(true);
            row.set_vexpand(false);
            row.set_valign(Align::Center);
            sc.set_hexpand(true);
            sc.set_valign(Align::Center);
            let btn = make_round_btn(ico_name, tip);
            btn.add_css_class("cc-top-act");
            btn.set_size_request(34, 34);
            btn.set_valign(Align::Center);
            let img = btn.child().and_downcast::<GtkImage>().unwrap();

            let last_t = Rc::new(RefCell::new(Instant::now() - Duration::from_secs(1)));
            sc.connect_value_changed(move |s| {
                if last_t.borrow().elapsed() >= Duration::from_millis(35) {
                    *last_t.borrow_mut() = Instant::now();
                    let val = s.value() as i32;
                    if prog == "wpctl" { spawn_bg("wpctl", &["set-volume", arg_prefix, &format!("{}%", val)]); }
                    else { spawn_bg("brightnessctl", &["s", &format!("{}%", val)]); }
                }
            });

            if allow_mute {
                let (bc, ic) = (btn.clone(), img.clone());
                let (ui, mi) = if arg_prefix.contains("SINK") {
                    ("audio-volume-high-symbolic", "audio-volume-muted-symbolic")
                } else {
                    ("audio-input-microphone-symbolic", "microphone-sensitivity-muted-symbolic")
                };
                btn.connect_clicked(move |_| {
                    spawn_bg("wpctl", &["set-mute", arg_prefix, "toggle"]);
                    let m = !bc.has_css_class("muted");
                    if m { bc.add_css_class("muted"); ic.set_icon_name(Some(mi)); }
                    else { bc.remove_css_class("muted"); ic.set_icon_name(Some(ui)); }
                });
            }
            row.append(&btn);
            row.append(sc);
            sliders_card.append(&row);
            (btn, img)
        };
        let (v_mute, v_m_lbl) = mk_h_row(&v_s, "audio-volume-high-symbolic", "Volume (Click to Mute)", "wpctl", "@DEFAULT_AUDIO_SINK@", true);
        let (m_mute, m_m_lbl) = mk_h_row(&m_s, "audio-input-microphone-symbolic", "Microphone (Click to Mute)", "wpctl", "@DEFAULT_AUDIO_SOURCE@", true);
        let (_b_btn_s, _b_img_s) = mk_h_row(&b_s, "display-brightness-symbolic", "Brightness", "brightnessctl", "", false);
        bottom_split.append(&sliders_card);

        let n_card = GtkBox::new(Orientation::Vertical, 6); n_card.add_css_class("cc-notif-card"); n_card.set_size_request(-1, 148); n_card.set_hexpand(true); n_card.set_vexpand(true);
        let n_top = GtkBox::new(Orientation::Horizontal, 6);
        let n_hdr_wrap = GtkBox::new(Orientation::Horizontal, 0); n_hdr_wrap.set_hexpand(true);
        let n_hdr = make_top_btn("preferences-system-notifications-symbolic", "Notifications", false); n_hdr.set_size_request(24, 24); n_hdr.set_can_target(false);
        if let Some(img) = n_hdr.child().and_downcast::<GtkImage>() { img.set_pixel_size(12); }
        n_hdr_wrap.append(&n_hdr);
        let rec_lbl = Label::new(Some("●")); rec_lbl.add_css_class("cc-pill"); rec_lbl.add_css_class("rec"); rec_lbl.set_tooltip_text(Some("Screen Recording Active")); rec_lbl.set_valign(Align::Center); rec_lbl.set_visible(false);
        let vpn_lbl = Label::new(Some("●")); vpn_lbl.add_css_class("cc-pill"); vpn_lbl.add_css_class("vpn"); vpn_lbl.set_tooltip_text(Some("VPN Connected")); vpn_lbl.set_valign(Align::Center); vpn_lbl.set_visible(false);
        let bat_lbl = Label::new(None); bat_lbl.set_visible(false);
        let clr_btn = make_top_btn("user-trash-symbolic", "Clear All Notifications", false); clr_btn.set_size_request(24, 24); if let Some(img) = clr_btn.child().and_downcast::<GtkImage>() { img.set_pixel_size(12); }
        n_top.append(&n_hdr_wrap); n_top.append(&rec_lbl); n_top.append(&vpn_lbl); n_top.append(&clr_btn); n_card.append(&n_top);
        let n_list = GtkBox::new(Orientation::Vertical, 5); n_list.set_vexpand(true); 
        let n_sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::External).child(&n_list).build();
        n_sc.set_kinetic_scrolling(false); attach_smooth_scroll(&n_sc); n_card.append(&n_sc);
        let nl_c = n_list.clone();
        clr_btn.connect_clicked(move |_| { let _ = fs::remove_file(format!("{}/.cache/lizard-notify-history.txt", std::env::var("HOME").unwrap_or_default())); spawn_bg("lizard-notify", &["dismiss", "-a"]); while let Some(c) = nl_c.first_child() { nl_c.remove(&c); } let empty = Label::new(Some("¯\\_(-_-)_/¯")); empty.set_halign(Align::Center); empty.set_valign(Align::Center); empty.set_vexpand(true); empty.set_hexpand(true); empty.set_opacity(0.45); nl_c.append(&empty); });
        let (m_title, m_artist, play_b) = (Label::new(None), Label::new(None), Button::new());
        left_bento.append(&bottom_split);

        let power_bar = GtkBox::new(Orientation::Horizontal, 0);
        power_bar.add_css_class("cc-studio-card");
        power_bar.add_css_class("cc-power-bar");
        power_bar.set_hexpand(true);
        power_bar.set_vexpand(false);
        let pwr_list = [&slp_btn, &lck_btn, &reb_btn, &pwr_btn];
        for (i, b) in pwr_list.iter().enumerate() {
            b.add_css_class("cc-top-act");
            b.set_size_request(36, 36);
            power_bar.append(*b);
            if i + 1 < pwr_list.len() {
                let sp = GtkBox::new(Orientation::Horizontal, 0);
                sp.set_hexpand(true);
                power_bar.append(&sp);
            }
        }
        bottom_split.append(&power_bar);

        let cal_card = GtkBox::new(Orientation::Vertical, 8);
        cal_card.add_css_class("cc-studio-card");
        cal_card.set_hexpand(true);
        cal_card.set_vexpand(true);

        let cal_top = GtkBox::new(Orientation::Horizontal, 6);
        let cal_prev = make_top_btn("go-previous-symbolic", "Previous Month", false);
        cal_prev.set_size_request(24, 24);
        let cal_title_btn = Button::new();
        cal_title_btn.set_has_frame(false);
        cal_title_btn.add_css_class("cc-cal-title-pill");
        cal_title_btn.set_hexpand(true);
        cal_title_btn.set_tooltip_text(Some("Jump to Current Month"));
        let cal_title = Label::new(Some("December 2026"));
        cal_title.add_css_class("cc-cal-hdr");
        cal_title.set_halign(Align::Center);
        cal_title_btn.set_child(Some(&cal_title));
        let cal_next = make_top_btn("go-next-symbolic", "Next Month", false);
        cal_next.set_size_request(24, 24);

        cal_top.append(&cal_prev);
        cal_top.append(&cal_title_btn);
        cal_top.append(&cal_next);
        cal_card.append(&cal_top);

        let wk_row = GtkBox::new(Orientation::Horizontal, 2);
        wk_row.add_css_class("cc-cal-wk-bar");
        wk_row.set_homogeneous(true);
        for d in ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] {
            let l = Label::new(Some(d));
            l.add_css_class("cc-cal-wk");
            l.set_halign(Align::Center);
            wk_row.append(&l);
        }
        cal_card.append(&wk_row);

        let cal_grid = gtk4::Grid::new();
        cal_grid.set_column_homogeneous(true);
        cal_grid.set_row_homogeneous(true);
        cal_grid.set_column_spacing(6);
        cal_grid.set_row_spacing(6);
        cal_grid.set_vexpand(true);
        cal_grid.set_hexpand(true);
        cal_card.append(&cal_grid);

        let cal_offset = Rc::new(Cell::new(0i32));
        let render_cal: Rc<dyn Fn()> = {
            let (cg, ct, co) = (cal_grid.clone(), cal_title.clone(), cal_offset.clone());
            Rc::new(move || {
                while let Some(ch) = cg.first_child() {
                    cg.remove(&ch);
                }
                let now = glib::DateTime::now_local().unwrap_or_else(|_| glib::DateTime::from_unix_utc(0).unwrap());
                let cur_y = now.year();
                let cur_m = now.month();
                let cur_d = now.day_of_month();

                let total_m = (cur_y * 12 + (cur_m - 1)) + co.get();
                let y = total_m.div_euclid(12);
                let m = total_m.rem_euclid(12) + 1;

                let month_names = [
                    "January", "February", "March", "April", "May", "June",
                    "July", "August", "September", "October", "November", "December",
                ];
                ct.set_text(&format!("{} {}", month_names[(m - 1) as usize], y));

                let is_leap = (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0);
                let days_in_month = match m {
                    1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                    4 | 6 | 9 | 11 => 30,
                    2 => if is_leap { 29 } else { 28 },
                    _ => 30,
                };
                // Sakamoto's algorithm: 0 = Sunday .. 6 = Saturday
                let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
                let yy = if m < 3 { y - 1 } else { y };
                let first_wd = (yy + yy / 4 - yy / 100 + yy / 400 + t[(m - 1) as usize] + 1).rem_euclid(7);

                let total_cells = ((first_wd + days_in_month + 6) / 7) * 7;
                for cell in 0..total_cells {
                    let row = cell / 7;
                    let col = cell % 7;
                    let day_num = cell - first_wd + 1;
                    let txt = if day_num >= 1 && day_num <= days_in_month {
                        format!("{}", day_num)
                    } else {
                        String::new()
                    };
                    let lbl = Label::new(Some(&txt));
                    lbl.add_css_class("cc-cal-day"); lbl.set_can_target(true);
                    lbl.set_halign(Align::Center);
                    lbl.set_valign(Align::Center);
                    if day_num < 1 || day_num > days_in_month {
                        lbl.add_css_class("dim");
                    } else if y == cur_y && m == cur_m && day_num == cur_d {
                        lbl.add_css_class("today");
                    }
                    cg.attach(&lbl, col, row, 1, 1);
                }
            })
        };
        render_cal();
        {
            let (co, rc) = (cal_offset.clone(), render_cal.clone());
            cal_prev.connect_clicked(move |_| { co.set(co.get() - 1); rc(); });
        }
        {
            let (co, rc) = (cal_offset.clone(), render_cal.clone());
            cal_next.connect_clicked(move |_| { co.set(co.get() + 1); rc(); });
        }
        {
            let (co, rc) = (cal_offset.clone(), render_cal.clone());
            cal_title_btn.connect_clicked(move |_| { co.set(0); rc(); });
        }
        {
            let (w_c, rc) = (win.clone(), render_cal.clone());
            glib::timeout_add_local(Duration::from_secs(30), move || {
                if w_c.is_visible() { rc(); }
                glib::ControlFlow::Continue
            });
        }

        bottom_split.append(&cal_card);
        {
            let (cc_d, drev_c, arev_c) = (cal_card.clone(), drawer_rev.clone(), add_rev.clone());
            drawer_rev.connect_reveal_child_notify(move |r| {
                let open = r.reveals_child() || arev_c.reveals_child();
                cc_d.set_visible(!open);
            });
            let (cc_a, drev_a) = (cal_card.clone(), drev_c);
            add_rev.connect_reveal_child_notify(move |r| {
                let open = r.reveals_child() || drev_a.reveals_child();
                cc_a.set_visible(!open);
            });
        }

        n_card.set_size_request(236, -1);
        n_card.set_hexpand(false);
        n_card.set_vexpand(true);

        root.append(&left_bento);
        root.append(&n_card);
        let overlay = gtk4::Overlay::new();
        let backdrop = gtk4::DrawingArea::new();
        backdrop.set_hexpand(true);
        backdrop.set_vexpand(true);
        backdrop.set_can_target(false);

        type CardCacheEntry = (i32, i32, i32, i32, String, gtk4::cairo::ImageSurface);
        let cc_cache: Rc<RefCell<Vec<CardCacheEntry>>> = Rc::new(RefCell::new(Vec::new()));
        {
            let cache_c = cc_cache.clone();
            let root_ref = root.clone();
            backdrop.set_draw_func(move |area, cr, w, h| {
                if w <= 4 || h <= 4 { return; }
                let _rad = 20.0_f64;
                cr.set_antialias(gtk4::cairo::Antialias::Best);

                let mut sw = w;
                let mut sh = h;
                if let Some(d) = gtk4::gdk::Display::default() {
                    if let Some(mon) = d.monitors().item(0).and_downcast::<gtk4::gdk::Monitor>() {
                        let g = mon.geometry();
                        if g.width() > 0 && g.height() > 0 { sw = g.width(); sh = g.height(); }
                    }
                }
                let off_x = ((sw - w) / 2).max(0);
                let off_y = ((sh - h) / 2).max(0);
                let wstamp = glass::cc_wall_stamp();

                // Collect the 4 main cards, the two ScrolledWindow viewports, and inner items
                let mut main_cards: Vec<(f64, f64, f64, f64)> = Vec::new();
                let mut top_vp: Option<(f64, f64, f64, f64)> = None;
                let mut drawer_vp: Option<(f64, f64, f64, f64)> = None;
                let mut notif_vp: Option<(f64, f64, f64, f64)> = None;
                let mut round_btns: Vec<(f64, f64, f64, f64, bool)> = Vec::new();
                let mut drawer_btns: Vec<(f64, f64, f64, f64)> = Vec::new();
                let mut top_acts: Vec<(f64, f64, f64, f64)> = Vec::new();
                let mut glass_scales: Vec<(f64, f64, f64, f64)> = Vec::new();
                let mut notif_items: Vec<(f64, f64, f64, f64)> = Vec::new();

                let mut stack: Vec<gtk4::Widget> = vec![root_ref.clone().upcast()];
                while let Some(node) = stack.pop() {
                    let mut ch = node.first_child();
                    while let Some(child) = ch {
                        if child.is_visible() {
                            if child.has_css_class("cc-studio-card")
                                || child.has_css_class("cc-slider-card")
                                || child.has_css_class("cc-notif-card")
                            {
                                if let Some(b) = child.compute_bounds(area) {
                                    if b.width() >= 20.0 && b.height() >= 20.0 {
                                        main_cards.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64));
                                    }
                                }
                                stack.push(child.clone());
                            } else if child.is::<gtk4::ScrolledWindow>() {
                                if let Some(b) = child.compute_bounds(area) {
                                    let r = (b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64);
                                    if r.3 > 6.0 {
                                        let in_notif = child.parent().map(|p| p.has_css_class("cc-notif-card")).unwrap_or(false);
                                        let in_drawer = child.parent().and_then(|p| p.parent()).map(|gp| gp.has_css_class("cc-studio-card")).unwrap_or(false);
                                        if in_notif {
                                            notif_vp = Some(r);
                                        } else if in_drawer && top_vp.is_some() {
                                            drawer_vp = Some(r);
                                        } else if top_vp.is_none() {
                                            top_vp = Some(r);
                                        }
                                    }
                                }
                                stack.push(child.clone());
                            } else if child.is::<gtk4::Scale>() {
                                if let Some(b) = child.compute_bounds(area) {
                                    if b.width() >= 20.0 && b.height() >= 10.0 {
                                        glass_scales.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64));
                                    }
                                }
                            } else if child.has_css_class("cc-cal-title-pill") || (child.has_css_class("cc-cal-day") && (child.has_css_class("today") || child.state_flags().contains(gtk4::StateFlags::PRELIGHT))) {
                                if let Some(b) = child.compute_bounds(area) {
                                    if b.width() >= 16.0 && b.height() >= 16.0 {
                                        top_acts.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64));
                                    }
                                }
                            } else if child.has_css_class("cc-top-act") || child.has_css_class("cc-mute-btn") {
                                if let Some(b) = child.compute_bounds(area) {
                                    if b.width() >= 16.0 && b.height() >= 16.0 {
                                        top_acts.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64));
                                    }
                                }
                            } else if child.has_css_class("cc-dev-btn") || child.has_css_class("cc-mgr-btn") {
                                if let Some(b) = child.compute_bounds(area) {
                                    if b.width() >= 20.0 && b.height() >= 20.0 {
                                        drawer_btns.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64));
                                    }
                                }
                            } else if child.has_css_class("cc-round-btn") {
                                if let Some(b) = child.compute_bounds(area) {
                                    if b.width() >= 20.0 && b.height() >= 20.0 {
                                        round_btns.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64, child.has_css_class("active")));
                                    }
                                }
                            } else if child.has_css_class("cc-notif-item") {
                                if let Some(b) = child.compute_bounds(area) {
                                    if b.width() >= 20.0 && b.height() >= 20.0 {
                                        notif_items.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64));
                                    }
                                }
                            } else {
                                stack.push(child.clone());
                            }
                        }
                        ch = child.next_sibling();
                    }
                }

                let pi = std::f64::consts::PI;
                let draw_rrect = |cr: &gtk4::cairo::Context, x: f64, y: f64, rw: f64, rh: f64, rr: f64| {
                    let r = rr.min(rw * 0.5).min(rh * 0.5).max(0.0);
                    cr.new_sub_path();
                    cr.arc(x + rw - r, y + r, r, -0.5 * pi, 0.0);
                    cr.arc(x + rw - r, y + rh - r, r, 0.0, 0.5 * pi);
                    cr.arc(x + r, y + rh - r, r, 0.5 * pi, pi);
                    cr.arc(x + r, y + r, r, pi, 1.5 * pi);
                    cr.close_path();
                };

                let wall_opt = glass::cc_get_wallpaper(sw, sh);
                let mut next_cache: Vec<CardCacheEntry> = Vec::with_capacity(main_cards.len());

                // 1. Render & cache the 4 main Control Center Liquid Glass cards (fast cached surfaces)
                for &(bx, by, bw, bh) in &main_cards {
                    let cx = off_x + bx.round() as i32;
                    let cy = off_y + by.round() as i32;
                    let cw = bw.round() as i32;
                    let ch = bh.round() as i32;

                    let surf = if let Some((_, _, _, _, _, s)) = cache_c
                        .borrow()
                        .iter()
                        .find(|(ox, oy, ow, oh, ws, _)| *ox == cx && *oy == cy && *ow == cw && *oh == ch && ws == &wstamp)
                    {
                        s.clone()
                    } else if let Some(s) = glass::render_cc_liquid_glass(wall_opt.as_deref().map(|v| v.as_slice()), sw, sh, cx, cy, cw, ch, 20.0) {
                        s
                    } else {
                        continue;
                    };



                    cr.save().ok();
                    draw_rrect(cr, bx, by, bw, bh, 20.0);
                    cr.clip();
                    let _ = cr.set_source_surface(&surf, bx, by);
                    let _ = cr.paint();
                    cr.restore().ok();

                    cr.save().ok();
                    draw_rrect(cr, bx + 0.5, by + 0.5, bw - 1.0, bh - 1.0, 19.5);
                    let rim = gtk4::cairo::LinearGradient::new(bx, by, bx + bw, by + bh);
                    rim.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.88);
                    rim.add_color_stop_rgba(0.24, 1.0, 1.0, 1.0, 0.36);
                    rim.add_color_stop_rgba(0.52, 1.0, 1.0, 1.0, 0.04);
                    rim.add_color_stop_rgba(0.78, 0.85, 0.94, 1.0, 0.14);
                    rim.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.42);
                    let _ = cr.set_source(&rim);
                    cr.set_line_width(1.0);
                    let _ = cr.stroke();
                    cr.restore().ok();

                    next_cache.push((cx, cy, cw, ch, wstamp.clone(), surf));
                }

                // Helper: render true per-droplet (cx, cy) Optical Liquid Glass with 4px spatial quantization for 60 FPS scroll
                let mut render_droplet = |cr: &gtk4::cairo::Context, ix: f64, iy: f64, iw: f64, ih: f64, ir: f64| {
                    let cx = off_x + ix.round() as i32;
                    let cy = off_y + iy.round() as i32;
                    let cw = iw.round() as i32;
                    let ch = ih.round() as i32;
                    let qx = cx & !3;
                    let qy = cy & !3;

                    let dsurf = if let Some((_, _, _, _, _, s)) = cache_c
                        .borrow()
                        .iter()
                        .find(|(ox, oy, ow, oh, ws, _)| *ox == qx && *oy == qy && *ow == cw && *oh == ch && ws == &wstamp)
                    {
                        s.clone()
                    } else if let Some(s) = glass::render_cc_droplet_glass(wall_opt.as_deref().map(|v| v.as_slice()), sw, sh, qx, qy, cw, ch, ir) {
                        s
                    } else {
                        return;
                    };

                    cr.save().ok();
                    draw_rrect(cr, ix, iy, iw, ih, ir);
                    cr.clip();
                    let _ = cr.set_source_surface(&dsurf, ix, iy);
                    let _ = cr.paint();
                    cr.restore().ok();

                    next_cache.push((qx, qy, cw, ch, wstamp.clone(), dsurf));
                };

                // 2. Clip top toggle buttons strictly inside top_sc viewport (never bleeds onto Visualizer!)
                if let Some((vx, vy, vw, vh)) = top_vp {
                    cr.save().ok();
                    draw_rrect(cr, vx - 2.0, vy - 2.0, vw + 4.0, vh + 4.0, 16.0);
                    cr.clip();
                    for &(ix, iy, iw, ih, is_act) in &round_btns {
                        if iy + ih > vy && iy < vy + vh {
                            let rad = ih * 0.5;
                            render_droplet(cr, ix, iy, iw, ih, rad);
                            if is_act {
                                cr.save().ok();
                                let cx_g = ix + iw * 0.5;
                                let cy_g = iy + ih * 0.5;
                                draw_rrect(cr, ix + 0.5, iy + 0.5, iw - 1.0, ih - 1.0, (rad - 0.5).max(0.0));
                                // Crystal-clear radial meniscus sheen (0% fog in center, subtle optical rim refraction at edge)
                                let dome = gtk4::cairo::RadialGradient::new(cx_g - iw * 0.14, cy_g - ih * 0.14, rad * 0.15, cx_g, cy_g, rad);
                                dome.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.00);
                                dome.add_color_stop_rgba(0.68, 1.0, 1.0, 1.0, 0.03);
                                dome.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.22);
                                let _ = cr.set_source(&dome);
                                let _ = cr.fill_preserve();
                                // Razor-thin 0.95px optical specular catchlight rim
                                let glow = gtk4::cairo::LinearGradient::new(ix, iy, ix + iw, iy + ih);
                                glow.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 1.00);
                                glow.add_color_stop_rgba(0.28, 1.0, 1.0, 1.0, 0.62);
                                glow.add_color_stop_rgba(0.55, 1.0, 1.0, 1.0, 0.16);
                                glow.add_color_stop_rgba(0.82, 0.85, 0.95, 1.0, 0.45);
                                glow.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.88);
                                let _ = cr.set_source(&glow);
                                cr.set_line_width(0.95);
                                let _ = cr.stroke();
                                cr.restore().ok();
                            }
                        }
                    }
                    cr.restore().ok();
                }

                // 2b. Clip drawer buttons inside padded drawer_sc viewport so pill specular rims never clip
                if let Some((vx, vy, vw, vh)) = drawer_vp {
                    cr.save().ok();
                    cr.rectangle(vx - 2.0, vy - 2.0, vw + 4.0, vh + 4.0);
                    cr.clip();
                    for &(raw_x, iy, raw_w, ih) in &drawer_btns {
                        if iy + ih > vy && iy < vy + vh {
                            let ix = raw_x + 1.5;
                            let iw = (raw_w - 3.0).max(12.0);
                            let prad = ih * 0.5;
                            render_droplet(cr, ix, iy, iw, ih, prad);
                            cr.save().ok();
                            draw_rrect(cr, ix + 0.5, iy + 0.5, iw - 1.0, ih - 1.0, (prad - 0.5).max(0.0));
                            let rim = gtk4::cairo::LinearGradient::new(ix, iy, ix + iw, iy + ih);
                            rim.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.86);
                            rim.add_color_stop_rgba(0.30, 1.0, 1.0, 1.0, 0.32);
                            rim.add_color_stop_rgba(0.62, 1.0, 1.0, 1.0, 0.08);
                            rim.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.56);
                            let _ = cr.set_source(&rim);
                            cr.set_line_width(0.95);
                            let _ = cr.stroke();
                            cr.restore().ok();
                        }
                    }
                    cr.restore().ok();
                }

                // 3. Render top notification header circular glass droplets + clipped notification droplets
                for &(sx, sy, sw_s, sh_s) in &glass_scales {
                    let th = 22.0_f64.min(sh_s);
                    let ty = sy + (sh_s - th) * 0.5;
                    render_droplet(cr, sx, ty, sw_s, th, th * 0.5);
                }
                for &(ix, iy, iw, ih) in &top_acts {
                    let dr = ih * 0.5;
                    render_droplet(cr, ix, iy, iw, ih, dr);
                }
                if let Some((vx, vy, vw, vh)) = notif_vp {
                    cr.save().ok();
                    draw_rrect(cr, vx, vy, vw, vh, 12.0);
                    cr.clip();
                    for &(ix, iy, iw, ih) in &notif_items {
                        if iy + ih > vy && iy < vy + vh {
                            render_droplet(cr, ix, iy, iw, ih, 12.0);
                        }
                    }
                    cr.restore().ok();
                }

                *cache_c.borrow_mut() = next_cache;
            });
        }

        overlay.set_child(Some(&backdrop));
        {
            let bd_tick = backdrop.clone();
            let root_tick = root.clone();
            let win_tick = win.clone();
            let last_cc_sig = Rc::new(RefCell::new(String::new()));
            let wall_ctr = Rc::new(Cell::new(0u32));
            let cached_ws = Rc::new(RefCell::new(glass::cc_wall_stamp()));
            backdrop.add_tick_callback(move |area, _| {
                if !win_tick.is_visible() {
                    return gtk4::glib::ControlFlow::Continue;
                }
                let wt = wall_ctr.get().wrapping_add(1);
                wall_ctr.set(wt);
                if wt % 45 == 0 {
                    *cached_ws.borrow_mut() = glass::cc_wall_stamp();
                }
                let mut sig = cached_ws.borrow().clone();
                let mut st: Vec<gtk4::Widget> = vec![root_tick.clone().upcast()];
                while let Some(nd) = st.pop() {
                    let mut ch = nd.first_child();
                    while let Some(c) = ch {
                        if c.is_visible() {
                            if c.has_css_class("cc-studio-card")
                                || c.has_css_class("cc-slider-card")
                                || c.has_css_class("cc-notif-card")
                                || c.has_css_class("cc-round-btn") || c.has_css_class("cc-mute-btn")
                                || c.has_css_class("cc-notif-item") || c.has_css_class("cc-dev-btn") || c.has_css_class("cc-mgr-btn") || c.has_css_class("cc-top-act") || c.has_css_class("cc-cal-title-pill") || c.has_css_class("today") || (c.has_css_class("cc-cal-day") && c.state_flags().contains(gtk4::StateFlags::PRELIGHT)) || c.is::<gtk4::Scale>()
                            {
                                if let Some(b) = c.compute_bounds(area) {
                                    sig.push_str(&format!("|{}:{:.1},{:.1},{:.1}x{:.1}", if c.has_css_class("active") { 1 } else { 0 }, b.x(), b.y(), b.width(), b.height()));
                                }
                            }
                            st.push(c.clone());
                        }
                        ch = c.next_sibling();
                    }
                }
                if *last_cc_sig.borrow() != sig {
                    *last_cc_sig.borrow_mut() = sig;
                    bd_tick.queue_draw();
                }
                gtk4::glib::ControlFlow::Continue
            });
        }

        root.set_size_request(440, 640);
        let default_br = !anc_t && !anc_b && !anc_l && !anc_r;
        root.set_halign(if anc_l { Align::Start } else if anc_r || default_br { Align::End } else { Align::Center });
        root.set_valign(if anc_t { Align::Start } else if anc_b || default_br { Align::End } else { Align::Center });
        root.set_margin_top(14); root.set_margin_bottom(14); root.set_margin_start(14); root.set_margin_end(14);
        overlay.add_overlay(&root);

        let bg_click = GestureClick::new();
        let (hp_bg, root_c, win_c) = (hide_panel.clone(), root.clone(), win.clone());
        bg_click.connect_pressed(move |g, _, x, y| {
            if g.current_button() != 1 { return; }
            if let Some(picked) = win_c.pick(x, y, gtk4::PickFlags::DEFAULT) {
                if picked == root_c || picked.is_ancestor(&root_c) {
                    return;
                }
            }
            hp_bg();
        });
        overlay.add_controller(bg_click);
        rev.set_child(Some(&overlay)); win.set_child(Some(&rev));
        let is_daemon = std::env::var("CC_DAEMON").as_deref() == Ok("1");
        if is_daemon {
            rev.set_reveal_child(false);
            win.set_visible(false);
        } else {
            animate_drop(&win, &rev, true, is_closing.clone());
            { let bd1 = backdrop.clone(); glib::timeout_add_local_once(Duration::from_millis(10), move || bd1.queue_draw()); }
            { let bd2 = backdrop.clone(); glib::timeout_add_local_once(Duration::from_millis(90), move || bd2.queue_draw()); }
        }

        let refresh = {
            let va_c = viz_active.clone();
            let (va_c, wb, bb, hb, ab, db, nb, vs, vm, vml, ms, mm, mml, bs, bat_l, vpn_l, rec_l, n_l, mt_l, ma_l, pb_btn) = (
                va_c.clone(), w_btn.clone(), b_btn.clone(), h_btn.clone(), a_btn.clone(), d_btn.clone(), n_btn.clone(),
                v_s.clone(), v_mute.clone(), v_m_lbl.clone(), m_s.clone(), m_mute.clone(), m_m_lbl.clone(), b_s.clone(),
                bat_lbl.clone(), vpn_lbl.clone(), rec_lbl.clone(), n_list.clone(), m_title.clone(), m_artist.clone(), play_b.clone()
            );
            move || {
                let (tx, rx) = mpsc::channel();
                thread::spawn(move || {
                    let h_wifi = thread::spawn(|| {
                        let act = run_out("nmcli", &["-t", "-f", "TYPE,STATE", "dev"]);
                        let mut kind = 0u8;
                        for l in act.lines() {
                            if l.contains("ethernet:connected") { kind = 2; break; }
                            if (l.contains("gsm:connected") || l.contains("bt:connected")) && kind < 2 { kind = 3; }
                            if l.contains("wifi:connected") && kind == 0 { kind = 1; }
                        }
                        if kind == 0 && run_out("nmcli", &["radio", "wifi"]).eq_ignore_ascii_case("enabled") { kind = 1; }
if kind == 0 && run_out("rfkill", &["list", "wifi"]).contains("Soft blocked: no") { kind = 1; }
kind
});
let h_bt = thread::spawn(|| {
let bt = run_out("bluetoothctl", &["show"]).to_uppercase();
if bt.contains("POWERED: YES") || bt.contains("POWERSTATE: ON") { return true; }
if bt.is_empty() {
let rf = run_out("rfkill", &["list", "bluetooth"]);
return !rf.is_empty() && rf.contains("Soft blocked: no");
}
false
});
let h_hs = thread::spawn(|| run_out("nmcli", &["-t", "-f", "NAME", "con", "show", "--active"]).lines().any(|l| l == "Hotspot"));
let h_ap = thread::spawn(|| run_out("rfkill", &["list", "wifi"]).contains("Soft blocked: yes") && run_out("rfkill", &["list", "bluetooth"]).contains("Soft blocked: yes"));
let h_dnd = thread::spawn(|| std::path::Path::new(&format!("{}/.cache/lizard-notify-dnd", std::env::var("HOME").unwrap_or_default())).exists());
let h_nl = thread::spawn(|| !run_out("pgrep", &["-x", "gammastep"]).is_empty());
let h_audio = thread::spawn(|| {
let v_out = run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]);
let (vol, v_muted) = if !v_out.is_empty() {
let m = v_out.contains("[MUTED]");
let v = v_out.split_whitespace().nth(1).and_then(|s| s.parse().ok()).map(|v: f64| v * 100.0).unwrap_or(50.0);
(v, m)
} else {
let pv = run_out("pactl", &["get-sink-volume", "@DEFAULT_SINK@"]);
let pm = run_out("pactl", &["get-sink-mute", "@DEFAULT_SINK@"]).contains("yes");
let v = pv.split('%').next().and_then(|s| s.split_whitespace().last()).and_then(|n| n.parse::<f64>().ok()).unwrap_or(50.0);
(v, pm)
};
let m_out = run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SOURCE@"]);
let (mic, m_muted) = if !m_out.is_empty() {
let m = m_out.contains("[MUTED]");
let v = m_out.split_whitespace().nth(1).and_then(|s| s.parse().ok()).map(|v: f64| v * 100.0).unwrap_or(65.0);
(v, m)
} else {
let pv = run_out("pactl", &["get-source-volume", "@DEFAULT_SOURCE@"]);
let pm = run_out("pactl", &["get-source-mute", "@DEFAULT_SOURCE@"]).contains("yes");
let v = pv.split('%').next().and_then(|s| s.split_whitespace().last()).and_then(|n| n.parse::<f64>().ok()).unwrap_or(65.0);
(v, pm)
};
(vol, v_muted, mic, m_muted)
});
let h_notifs = thread::spawn(read_notifs);
                    let br = read_brightness_fast();
                    let bat = read_battery();
                    let vpn = check_vpn();
                    let rec = check_rec();
                    let net_kind = h_wifi.join().unwrap_or(0); let wifi_on = net_kind > 0;
                    let bt_on = h_bt.join().unwrap_or(false);
                    let hs_on = h_hs.join().unwrap_or(false);
                    let ap_on = h_ap.join().unwrap_or(false);
                    let dnd_on = h_dnd.join().unwrap_or(false);
                    let nl_on = h_nl.join().unwrap_or(false);
                    let (vol, v_muted, mic, m_muted) = h_audio.join().unwrap_or((50.0, false, 65.0, false));
                    let notifs = h_notifs.join().unwrap_or_default();
                    let (p_stat, p_title, p_art) = read_any_media();
                    let _ = tx.send((net_kind, wifi_on, bt_on, hs_on, ap_on, dnd_on, nl_on, vol, v_muted, mic, m_muted, br, bat, vpn, rec, notifs, p_stat, p_title, p_art));
                });

                let (va_c, wb, bb, hb, ab, db, nb, vs, vm, vml, ms, mm, mml, bs, bat_l, vpn_l, rec_l, n_l, mt_l, ma_l, pb_btn) = (
                    va_c.clone(), wb.clone(), bb.clone(), hb.clone(), ab.clone(), db.clone(), nb.clone(),
                    vs.clone(), vm.clone(), vml.clone(), ms.clone(), mm.clone(), mml.clone(), bs.clone(), bat_l.clone(), vpn_l.clone(), rec_l.clone(), n_l.clone(), mt_l.clone(), ma_l.clone(), pb_btn.clone()
                );
                glib::timeout_add_local(Duration::from_millis(15), move || {
                    if let Ok((net_kind, wifi_on, bt_on, hs_on, ap_on, dnd_on, nl_on, vol, v_muted, mic, m_muted, br, bat, vpn, rec, notifs, p_stat, p_title, p_art)) = rx.try_recv() {
                        let n_tip = match net_kind {
                            2 => "Network Menu • Ethernet Connected",
                            3 => "Network Menu • Tether Connected",
                            1 => "Network Menu • Wi-Fi",
                            _ => "Network Menu • Offline",
                        };
                        if let Some(img) = wb.child().and_downcast::<GtkImage>() { img.set_icon_name(Some(if net_kind == 0 { "network-offline-symbolic" } else { "preferences-system-network-symbolic" })); } wb.set_tooltip_text(Some(n_tip));
                        for (btn, st) in [(&wb, wifi_on), (&bb, bt_on), (&hb, hs_on), (&ab, ap_on), (&db, dnd_on), (&nb, nl_on)] {
                            if st { btn.add_css_class("active"); } else { btn.remove_css_class("active"); }
                        }
                        *va_c.borrow_mut() = p_stat == "Playing"; if p_stat.is_empty() || p_title.is_empty() {
                            mt_l.set_text("Nothing playing");
                            ma_l.set_text("No active media player");
                        } else {
                            mt_l.set_text(p_title.trim_end_matches(" - mpv"));
                            ma_l.set_text(if p_art.is_empty() { &p_stat } else { &p_art });
                        }
                        if let Some(img) = pb_btn.child().and_then(|w| w.downcast::<GtkImage>().ok()) {
                            img.set_icon_name(Some(if p_stat == "Playing" { "media-playback-pause-symbolic" } else { "media-playback-start-symbolic" }));
                        }
                        vs.set_value(vol);
                        if v_muted { vm.add_css_class("muted"); vml.set_icon_name(Some("audio-volume-muted-symbolic")); } else { vm.remove_css_class("muted"); vml.set_icon_name(Some("audio-volume-high-symbolic")); }
                        ms.set_value(mic);
                        if m_muted { mm.add_css_class("muted"); mml.set_icon_name(Some("microphone-sensitivity-muted-symbolic")); } else { mm.remove_css_class("muted"); mml.set_icon_name(Some("audio-input-microphone-symbolic")); }
                        bs.set_value(br);
                        rec_l.set_visible(rec); vpn_l.set_visible(vpn);
                        if bat.is_empty() { bat_l.set_visible(false); } else { bat_l.set_text(&bat); bat_l.set_visible(true); }
                        while let Some(c) = n_l.first_child() { n_l.remove(&c); }
                        if notifs.is_empty() {
                            let empty = Label::new(Some("¯\\_(-_-)_/¯")); empty.set_halign(Align::Center); empty.set_valign(Align::Center); empty.set_vexpand(true); empty.set_hexpand(true); empty.set_opacity(0.45); n_l.append(&empty);
                        } else {
                            for (_id, app_n, _ico_n, sum, body) in notifs {
                                let card = GtkBox::new(Orientation::Vertical, 3);
                                card.add_css_class("cc-notif-item");

                                let app_title = if app_n.is_empty() { "Notification".to_string() } else { app_n };
                                let l_app = Label::new(Some(&app_title));
                                l_app.add_css_class("cc-notif-app");
                                l_app.set_xalign(0.5);
                                l_app.set_halign(Align::Center);
                                card.append(&l_app);

                                let l_sum = Label::new(Some(&sum));
                                l_sum.add_css_class("cc-notif-title");
                                l_sum.set_xalign(0.5);
                                l_sum.set_halign(Align::Center);
                                l_sum.set_justify(gtk4::Justification::Center);
                                l_sum.set_wrap(true);
                                l_sum.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
                                l_sum.set_lines(2);
                                l_sum.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                                card.append(&l_sum);

                                if !body.is_empty() {
                                    let l_body = Label::new(Some(&body));
                                    l_body.add_css_class("cc-notif-body");
                                    l_body.set_xalign(0.5);
                                    l_body.set_halign(Align::Center);
                                    l_body.set_justify(gtk4::Justification::Center);
                                    l_body.set_wrap(true);
                                    l_body.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
                                    l_body.set_lines(2);
                                    l_body.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                                    card.append(&l_body);
                                }

                                n_l.append(&card);
                            }
                        }
                        glib::ControlFlow::Break
                    } else { glib::ControlFlow::Continue }
                });
            }
        };
        refresh();

        let sp = format!("{}/.cache/cc.sock", std::env::var("HOME").unwrap_or_default());
        let _ = fs::remove_file(&sp);
        if let Ok(listener) = UnixListener::bind(&sp) {
            let (tx_s, rx_s) = mpsc::channel::<()>();
            thread::spawn(move || { for stream in listener.incoming().flatten() { drop(stream); let _ = tx_s.send(()); } });
            let ic_sock = is_closing.clone();
            glib::timeout_add_local(Duration::from_millis(20), move || {
                while rx_s.try_recv().is_ok() {
                    if win.is_visible() { hide_panel(); }
                    else if last_hide.borrow().elapsed() > Duration::from_millis(85) {
                        *opened_at.borrow_mut() = Instant::now(); animate_drop(&win, &rev, true, ic_sock.clone());
                                    { let bd1 = backdrop.clone(); glib::timeout_add_local_once(Duration::from_millis(10), move || bd1.queue_draw()); }
            { let bd2 = backdrop.clone(); glib::timeout_add_local_once(Duration::from_millis(90), move || bd2.queue_draw()); } refresh();
                    }
                }
                glib::ControlFlow::Continue
            });
        }
    });
    app.run();
}
