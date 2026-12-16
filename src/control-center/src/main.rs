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
    cell::RefCell,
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
.cc-card { margin: 0px; padding: 14px 16px; border-radius: 20px; box-shadow: none; }
.cc-header { font-weight: 600; font-size: 10.5pt; letter-spacing: 0.1px; opacity: 0.95; }
.cc-subhdr { font-weight: 500; font-size: 8.6pt; opacity: 0.85; letter-spacing: 0.1px; }
.cc-pill { background-color: alpha({1}, 0.12); border-radius: 8px; padding: 3px 8px; font-size: 8pt; font-weight: bold; }
.cc-pill.rec { background-color: rgba(243, 139, 168, 0.25); color: #f38ba8; }
.cc-pill.vpn { background-color: rgba(166, 227, 161, 0.22); color: #a6e3a1; }
.cc-drawer { background-color: rgba(0, 0, 0, 0.20); border-radius: 11px; padding: 8px; }
.cc-dev-btn { background-color: rgba(255, 255, 255, 0.08); border-radius: 8px; padding: 6px 10px; margin: 2px 0; border: none; font-size: 9pt; }
.cc-dev-btn:hover { background-color: rgba(255, 255, 255, 0.15); }
.cc-mgr-btn { background-color: rgba(255, 255, 255, 0.12); border: none; border-radius: 8px; padding: 6px 10px; margin-top: 2px; font-weight: bold; font-size: 9pt; }
.cc-entry { background-color: rgba(0, 0, 0, 0.25); border: 1px solid rgba(255, 255, 255, 0.20); border-radius: 8px; padding: 5px 8px; }
.cc-prop-box { background-color: rgba(0, 0, 0, 0.22); border-radius: 8px; padding: 7px 9px; font-size: 8.5pt; }
.cc-qr { font-family: monospace; font-size: 5pt; line-height: 0.9; background-color: #ffffff; color: #000000; border-radius: 8px; padding: 6px; }
.cc-mute-btn, .cc-mute-btn:disabled { min-width: 30px; min-height: 30px; padding: 0; margin: 0; border-radius: 999px; background-color: rgba(255, 255, 255, 0.10); border: none; opacity: 1.0; }
.cc-mute-btn:focus { outline: none; box-shadow: none; }
.cc-mute-btn image { -gtk-icon-style: symbolic; color: currentColor; opacity: 1.0; }
.cc-mute-btn.muted { background-color: rgba(243, 139, 168, 0.32); }
scale trough { min-height: 14px; border-radius: 7px; background-color: rgba(255, 255, 255, 0.15); border: none; }
scale highlight { min-height: 14px; border-radius: 7px; border: none; }
scale slider { min-width: 0px; min-height: 0px; margin: 0; padding: 0; background: transparent; border: none; box-shadow: none; }
.cc-notif-item { background-color: rgba(255, 255, 255, 0.07); border-radius: 10px; padding: 8px 12px; }
.cc-notif-app { font-size: 7.6pt; opacity: 0.65; font-weight: 500; }
.cc-notif-title { font-size: 8.8pt; font-weight: 400; opacity: 0.94; }
.cc-notif-body { font-size: 8.0pt; font-weight: 300; opacity: 0.78; }
.cc-clear-btn { background-color: rgba(255, 255, 255, 0.11); border-radius: 7px; padding: 3px 8px; font-size: 8pt; border: none; }
.cc-top-act { min-width: 32px; min-height: 32px; padding: 0; font-size: 8.2pt; font-weight: 600; }
.cc-top-act.danger:hover { background-color: rgba(243, 139, 168, 0.28); color: #f38ba8; }
scrollbar, scrollbar trough, scrollbar slider { min-width: 0; min-height: 0; opacity: 0; background: transparent; border: none; }
scrolledwindow undershoot.top, scrolledwindow undershoot.bottom,
scrolledwindow undershoot.left, scrolledwindow undershoot.right,
scrolledwindow overshoot.top, scrolledwindow overshoot.bottom,
scrolledwindow overshoot.left, scrolledwindow overshoot.right { background: none; background-image: none; box-shadow: none; }
";

fn run_out(prog: &str, args: &[&str]) -> String {
    Command::new(prog).args(args).stderr(Stdio::null()).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

fn spawn_bg(prog: &str, args: &[&str]) {
    let _ = Command::new(prog).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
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

fn live_colors() -> (String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut c = ("#0c0e16".into(), "#e1e1ee".into(), "#b5c4ff".into(), "#424655".into());
    if let Ok(txt) = fs::read_to_string(format!("{}/.config/waybar/colors.css", home)) {
        for line in txt.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                if let Some(idx) = line.find('#') {
                    let hex: String = line[idx..].chars().take(7).collect();
                    if hex.len() == 7 {
                        match p[1] {
                            "base" | "bg" => c.0 = hex,
                            "text" => c.1 = hex,
                            "blue" => c.2 = hex,
                            "border" => c.3 = hex,
                            _ => {}
                        }
                    }
                }
            }
        }
    }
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
    let ssid = run_out("nmcli", &["-t", "-f", "ACTIVE,SSID", "dev", "wifi"])
        .lines().find_map(|l| l.strip_prefix("yes:")).unwrap_or("").to_string();
    if ssid.is_empty() {
        return (String::new(), String::new(), "Not connected".into(), "-".into(), "-".into(), "-".into());
    }
    let pass = run_out("nmcli", &["-s", "-g", "802-11-wireless-security.psk", "con", "show", &ssid]);
    let dev = run_out("nmcli", &["-t", "-f", "GENERAL.DEVICE,GENERAL.CONNECTION", "dev", "show"]);
    let mut iface = "wlan0".to_string();
    let mut cur_dev = String::new();
    for l in dev.lines() {
        if let Some(d) = l.strip_prefix("GENERAL.DEVICE:") { cur_dev = d.to_string(); }
        else if let Some(c) = l.strip_prefix("GENERAL.CONNECTION:") {
            if c == ssid && !cur_dev.is_empty() { iface = cur_dev.clone(); }
        }
    }
    let info = run_out("nmcli", &["-t", "-f", "IP4.ADDRESS,IP4.GATEWAY,IP4.DNS", "dev", "show", &iface]);
    let (mut ip, mut gw, mut dns) = ("-".into(), "-".into(), "-".into());
    for l in info.lines() {
        if let Some(v) = l.strip_prefix("IP4.ADDRESS[1]:") { ip = v.to_string(); }
        else if let Some(v) = l.strip_prefix("IP4.GATEWAY:") { gw = v.to_string(); }
        else if let Some(v) = l.strip_prefix("IP4.DNS[1]:") { dns = v.to_string(); }
    }
    (ssid, pass, iface, ip, gw, dns)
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

fn media_action(cmd: &str) {
    // 1. Find currently Playing MPRIS player first, otherwise first available MPRIS player
    let list = run_out("playerctl", &["-l"]);
    let mut target = String::new();
    for p in list.lines() {
        let p = p.trim();
        if p.is_empty() { continue; }
        if target.is_empty() { target = p.to_string(); }
        if run_out("playerctl", &["-p", p, "status"]) == "Playing" {
            target = p.to_string();
            break;
        }
    }
    if !target.is_empty() {
        spawn_bg("playerctl", &["-p", &target, cmd]);
        return;
    }
    // 2. Fallback: send global XF86Audio media key via wtype if no MPRIS player is registered
    let key = match cmd {
        "previous" => "XF86AudioPrev",
        "next" => "XF86AudioNext",
        _ => "XF86AudioPlay",
    };
    spawn_bg("wtype", &["-k", key]);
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
    let txt = fs::read_to_string(format!("{}/.cache/niri-notify-history.txt", home)).unwrap_or_default();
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
        if list.len() >= 10 { break; }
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
    b.set_size_request(38, 38);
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
    let (bg, fg, acc, brd) = live_colors();
    let card_bg = hex_to_rgba(&fg, 0.06);
    let card_brd = hex_to_rgba(&brd, 0.55);
    let tile_bg = hex_to_rgba(&fg, 0.09);
    let tile_hov = hex_to_rgba(&fg, 0.16);
    let css = format!(
        ".cc-card {{ background-color: {}; background-clip: padding-box; color: {}; border: 2px solid {}; border-radius: 20px; box-shadow: none; }}
         .cc-top-bar {{ background-color: {}; border: 1px solid {}; border-radius: 13px; padding: 6px 10px; }}
         .cc-studio-card, .cc-slider-card, .cc-notif-card {{ background-color: {}; border: 1px solid {}; border-radius: 14px; padding: 10px 12px; }}
         .cc-top-act {{ background-color: {}; border: 1px solid {}; border-radius: 999px; }}
         .cc-round-btn {{ min-width: 38px; min-height: 38px; padding: 0; border-radius: 999px; background-color: {}; border: 1px solid {}; }}
         .cc-top-act:hover, .cc-round-btn:hover {{ background-color: {}; }}
         .cc-dev-btn, .cc-top-act, .cc-round-btn, .cc-pill, .cc-clear-btn, .cc-entry, .cc-mute-btn, .cc-prop-box {{ color: {}; }}
         .cc-top-act image, .cc-round-btn image {{ -gtk-icon-style: symbolic; color: {}; }}
         .cc-round-btn.active {{ background-color: {}; color: {}; border-color: {}; }}
         .cc-round-btn.active image {{ -gtk-icon-style: symbolic; color: {}; font-weight: bold; }}
         scale highlight {{ background-color: {}; }}
         .cc-mgr-btn {{ color: {}; }}
         tooltip, tooltip.background, tooltip.csd {{ background: transparent; border: none; box-shadow: none; padding: 0; }}
         tooltip > box {{ background-color: {}; background-clip: padding-box; color: {}; border: 1px solid {}; border-radius: 999px; padding: 3px 10px; box-shadow: none; }}
         tooltip label {{ color: {}; font-size: 7.8pt; font-weight: 500; padding: 0; }}",
        hex_to_rgba(&bg, 0.98), fg, brd,
        card_bg, card_brd,
        card_bg, card_brd,
        tile_bg, card_brd,
        tile_bg, card_brd,
        tile_hov,
        fg, fg,
        acc, bg, acc,
        bg,
        acc, acc,
        hex_to_rgba(&bg, 0.96), fg, card_brd,
        fg
    );
    let p = CssProvider::new(); p.load_from_data(&css);
    gtk4::style_context_add_provider_for_display(display, &p, gtk4::STYLE_PROVIDER_PRIORITY_USER + 2);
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
        glib::timeout_add_local_once(Duration::from_millis(160), move || {
            w.set_visible(false);
            *ic.borrow_mut() = false;
            if std::env::var("CC_DAEMON").is_err() {
                std::process::exit(0);
            }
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

        let win = Window::builder().application(app).title("Control Center").default_width(585).build();
        win.set_decorated(false);
        win.add_css_class("cc-window");
        win.init_layer_shell();
        win.set_namespace("control-center");
        win.set_layer(Layer::Top);
        win.set_namespace("control-center");
        win.set_keyboard_mode(KeyboardMode::Exclusive);
        let home = std::env::var("HOME").unwrap_or_default();
        let (mut cc_pos, mut bar_pos, mut bar_h, mut bar_mv) = (0u32, 0u32, 41i32, 5i32);
        if let Ok(txt) = fs::read_to_string(format!("{}/.cache/layout-tuner.conf", home)) {
            for line in txt.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    if let Ok(n) = v.trim().parse::<i32>() {
                        match k.trim() {
                            "cc_side" => cc_pos = n as u32,
                            "bar_pos" => bar_pos = n as u32,
                            "bar_h" => bar_h = n,
                            "bar_margin_v" => bar_mv = n,
                            _ => {}
                        }
                    }
                }
            }
        }
        let bar_clearance = if bar_pos != 2 { bar_h + bar_mv + 5 } else { 14 };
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
        win.set_anchor(Edge::Top, anc_t);
        win.set_anchor(Edge::Bottom, anc_b);
        win.set_anchor(Edge::Right, anc_r);
        win.set_anchor(Edge::Left, anc_l);
        if anc_t { win.set_margin(Edge::Top, 14); }
        if anc_b { win.set_margin(Edge::Bottom, 14); }
        if anc_r { win.set_margin(Edge::Right, 14); }
        if anc_l { win.set_margin(Edge::Left, 14); }

        let last_hide = Rc::new(RefCell::new(Instant::now() - Duration::from_secs(5)));
        let is_closing = Rc::new(RefCell::new(false));
        let rev = Revealer::builder()
            .transition_type(RevealerTransitionType::Crossfade)
            .transition_duration(150)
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

        // Kept open during scrolling/menus; close via Esc, Close button, or toggling control-center
        let kc = EventControllerKey::new();
        let hp_k = hide_panel.clone();
        kc.connect_key_pressed(move |_, k, _, _| {
            if k == gtk4::gdk::Key::Escape { hp_k(); glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        win.add_controller(kc);

        let root = GtkBox::new(Orientation::Vertical, 10);
        root.add_css_class("cc-card");

        let top = GtkBox::new(Orientation::Horizontal, 6);
        top.add_css_class("cc-top-bar");
        let title = Label::new(Some("Control Center"));
        title.add_css_class("cc-header"); title.set_xalign(0.0); title.set_hexpand(true);

        let rec_lbl = Label::new(Some("● REC")); rec_lbl.add_css_class("cc-pill"); rec_lbl.add_css_class("rec"); rec_lbl.set_visible(false);
        let vpn_lbl = Label::new(Some(" VPN")); vpn_lbl.add_css_class("cc-pill"); vpn_lbl.add_css_class("vpn"); vpn_lbl.set_visible(false);
        let bat_lbl = Label::new(None); bat_lbl.add_css_class("cc-pill"); bat_lbl.set_visible(false);

        top.append(&title); top.append(&rec_lbl); top.append(&vpn_lbl); top.append(&bat_lbl);

        let top_actions: [(&str, &str, bool, &str, &[&str]); 5] = [
            ("camera-photo-symbolic", "Screenshot", false, "bash", &["-c", "sleep 0.2 && ~/.local/bin/screenshot-edit"]),
            ("utilities-system-monitor-symbolic", "Boost RAM", false, "bash", &["-c", "~/.local/bin/niri-memboost"]),
            ("system-lock-screen-symbolic", "Lock Screen", false, "swaylock", &[]),
            ("system-reboot-symbolic", "Reboot", true, "loginctl", &["reboot"]),
            ("system-shutdown-symbolic", "Power Off", true, "loginctl", &["poweroff"]),
        ];
        for (ico, tip, danger, prog, args) in top_actions {
            let b = make_top_btn(ico, tip, danger);
            let hp = hide_panel.clone();
            b.connect_clicked(move |_| { spawn_bg(prog, args); hp(); });
            top.append(&b);
        }
        let close_b = make_top_btn("window-close-symbolic", "Close (Esc)", false);
        let hp_x = hide_panel.clone();
        close_b.connect_clicked(move |_| hp_x());
        top.append(&close_b);
        root.append(&top);

        let split = GtkBox::new(Orientation::Horizontal, 12);
        split.set_homogeneous(true);
        let left_col = GtkBox::new(Orientation::Vertical, 8);

        let toggles_card = GtkBox::new(Orientation::Vertical, 8);
        toggles_card.add_css_class("cc-studio-card");

        let t_row = GtkBox::new(Orientation::Horizontal, 8);
        t_row.set_margin_start(3);
        t_row.set_margin_end(3);
        t_row.set_halign(Align::Start);
        t_row.set_valign(Align::Center);

        let w_btn = make_round_btn("network-wireless-signal-excellent-symbolic", "Wi-Fi Menu");
        let b_btn = make_round_btn("bluetooth-active-symbolic", "Bluetooth Menu");
        let h_btn = make_round_btn("network-wireless-hotspot-symbolic", "Wi-Fi Hotspot");
        let a_btn = make_round_btn("airplane-mode-symbolic", "Airplane Mode");
        let d_btn = make_round_btn("notifications-disabled-symbolic", "Do Not Disturb");
        let n_btn = make_round_btn("weather-clear-night-symbolic", "Night Light");

        for btn in [&w_btn, &b_btn, &h_btn, &a_btn, &d_btn, &n_btn] {
            t_row.append(btn);
        }

        let t_sc = ScrolledWindow::builder()
            .min_content_width(188)
            .max_content_width(188)
            .min_content_height(44)
            .hscrollbar_policy(PolicyType::Automatic)
            .vscrollbar_policy(PolicyType::Never)
            .halign(Align::Center)
            .valign(Align::Center)
            .child(&t_row)
            .build();

        t_sc.set_kinetic_scrolling(true);
        let t_sc_ctrl = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL | EventControllerScrollFlags::HORIZONTAL);
        let t_hadj = t_sc.hadjustment();
        t_sc_ctrl.connect_scroll(move |_, dx, dy| {
            let delta = if dx.abs() > dy.abs() { dx } else { dy };
            let max_v = (t_hadj.upper() - t_hadj.page_size()).max(0.0);
            t_hadj.set_value((t_hadj.value() + delta * 44.0).clamp(0.0, max_v));
            glib::Propagation::Stop
        });
        t_sc.add_controller(t_sc_ctrl);
        toggles_card.append(&t_sc);

        let drawer = GtkBox::new(Orientation::Vertical, 5);
        drawer.add_css_class("cc-drawer");
        drawer.set_visible(false);
        toggles_card.append(&drawer);
        left_col.append(&toggles_card);

        let d_mode: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
        let pop = {
            let (drawer, d_mode, hp_m, win_p) = (drawer.clone(), d_mode.clone(), hide_panel.clone(), win.clone());
            let (wb_p, bb_p, hb_p, ab_p, db_p, nb_p) = (w_btn.clone(), b_btn.clone(), h_btn.clone(), a_btn.clone(), d_btn.clone(), n_btn.clone());
            move |mode: &str| {
                if drawer.is_visible() && *d_mode.borrow() == mode {
                    drawer.set_visible(false);
                    win_p.set_default_size(585, -1);
                    return;
                }
                *d_mode.borrow_mut() = mode.into();
                while let Some(c) = drawer.first_child() { drawer.remove(&c); }
                drawer.set_visible(true);

                match mode {
                    "wifi" => {
                        let is_on = wb_p.has_css_class("active");
                        let tog = left_btn(if is_on { "⏻  Turn Wi-Fi Off" } else { "⏻  Turn Wi-Fi On" }, "cc-mgr-btn");
                        let (dr_t, wb_t, win_t) = (drawer.clone(), wb_p.clone(), win_p.clone());
                        tog.connect_clicked(move |_| {
                            let next = !is_on;
                            spawn_bg("nmcli", &["radio", "wifi", if next { "on" } else { "off" }]);
                            if next { wb_t.add_css_class("active"); } else { wb_t.remove_css_class("active"); }
                            dr_t.set_visible(false);
                            win_t.set_default_size(585, -1);
                        });
                        drawer.append(&tog);

                        let loading = Label::new(Some("Scanning networks..."));
                        loading.set_xalign(0.5);
                        drawer.append(&loading);

                        let (tx_d, rx_d) = mpsc::channel();
                        thread::spawn(move || {
                            let saved = run_out("nmcli", &["-t", "-f", "NAME", "con", "show"]);
                            let wifi = run_out("nmcli", &["-t", "-f", "ACTIVE,SIGNAL,SECURITY,SSID", "dev", "wifi", "list"]);
                            let _ = tx_d.send((saved, wifi));
                        });
                        let (dr_async, win_a) = (drawer.clone(), win_p.clone());
                        glib::timeout_add_local(Duration::from_millis(15), move || {
                            let Ok((d1, d2)) = rx_d.try_recv() else { return glib::ControlFlow::Continue; };
                            if loading.parent().is_some() { dr_async.remove(&loading); }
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
                                            dr.set_visible(false);
                                            w_c.set_default_size(585, -1);
                                        } else {
                                            while let Some(c) = dr.first_child() { dr.remove(&c); }
                                            let hdr = Label::new(Some(&format!("Password for {}", ssid))); hdr.set_xalign(0.5);
                                            let pw = PasswordEntry::new(); pw.set_show_peek_icon(true); pw.add_css_class("cc-entry");
                                            let row = GtkBox::new(Orientation::Horizontal, 6);
                                            let ok = left_btn("Connect", "cc-mgr-btn"); ok.set_hexpand(true);
                                            let cancel = left_btn("Cancel", "cc-dev-btn");
                                            let (s1, p1, d1, w1) = (ssid.clone(), pw.clone(), dr.clone(), w_c.clone());
                                            ok.connect_clicked(move |_| { spawn_bg("nmcli", &["dev", "wifi", "connect", &s1, "password", &p1.text()]); d1.set_visible(false); w1.set_default_size(585, -1); });
                                            let (d2, w2) = (dr.clone(), w_c.clone());
                                            cancel.connect_clicked(move |_| { d2.set_visible(false); w2.set_default_size(585, -1); });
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
                        let (dr_t, bb_t, win_t) = (drawer.clone(), bb_p.clone(), win_p.clone());
                        tog.connect_clicked(move |_| {
                            let next = !is_on;
                            spawn_bg("bluetoothctl", &["power", if next { "on" } else { "off" }]);
                            if next { bb_t.add_css_class("active"); } else { bb_t.remove_css_class("active"); }
                            dr_t.set_visible(false);
                            win_t.set_default_size(585, -1);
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
                                        dr.set_visible(false); w_c.set_default_size(585, -1);
                                    });
                                    dr_async.append(&b);
                                }
                            }
                            let scan = left_btn("  Scan Devices (5s)", "cc-dev-btn");
                            let (dr_s, w_s) = (dr_async.clone(), win_a.clone());
                            scan.connect_clicked(move |_| { spawn_bg("bluetoothctl", &["--timeout", "5", "scan", "on"]); dr_s.set_visible(false); w_s.set_default_size(585, -1); });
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
                        let (dr_t, hb_t, win_t) = (drawer.clone(), hb_p.clone(), win_p.clone());
                        tog.connect_clicked(move |_| {
                            if is_on { spawn_bg("nmcli", &["con", "down", "Hotspot"]); hb_t.remove_css_class("active"); }
                            else { spawn_bg("nmcli", &["dev", "wifi", "hotspot", "con-name", "Hotspot", "ssid", "Niri-Mocha", "password", "12345678"]); hb_t.add_css_class("active"); }
                            dr_t.set_visible(false); win_t.set_default_size(585, -1);
                        });
                        drawer.append(&tog);
                    }
                    "airplane" => {
                        let is_on = ab_p.has_css_class("active");
                        let tog = left_btn(if is_on { "  Disable Airplane Mode" } else { "  Enable Airplane Mode" }, "cc-mgr-btn");
                        let (dr_t, ab_t, win_t) = (drawer.clone(), ab_p.clone(), win_p.clone());
                        tog.connect_clicked(move |_| {
                            let next = !is_on;
                            spawn_bg("rfkill", &[if next { "block" } else { "unblock" }, "all"]);
                            if next { ab_t.add_css_class("active"); } else { ab_t.remove_css_class("active"); }
                            dr_t.set_visible(false); win_t.set_default_size(585, -1);
                        });
                        drawer.append(&tog);
                    }
                    "dnd" => {
                        let is_on = db_p.has_css_class("active");
                        let tog = left_btn(if is_on { "  Turn DND Off" } else { "  Turn DND On" }, "cc-mgr-btn");
                        let (dr_t, db_t, win_t) = (drawer.clone(), db_p.clone(), win_p.clone());
                        tog.connect_clicked(move |_| {
                            let next = !is_on;
                            let dnd_p = format!("{}/.cache/niri-notify-dnd", std::env::var("HOME").unwrap_or_default());
                            if next { db_t.add_css_class("active"); let _ = fs::write(&dnd_p, "1"); }
                            else { db_t.remove_css_class("active"); let _ = fs::remove_file(&dnd_p); }
                            dr_t.set_visible(false); win_t.set_default_size(585, -1);
                        });
                        drawer.append(&tog);
                    }
                    "nl" => {
                        let off_b = left_btn("⏻  Night Light Off", "cc-dev-btn");
                        let warm_b = left_btn("  Warm (4500K)", "cc-dev-btn");
                        let deep_b = left_btn("  Extra Warm (3500K)", "cc-dev-btn");
                        let (dr1, nb1, w1) = (drawer.clone(), nb_p.clone(), win_p.clone());
                        off_b.connect_clicked(move |_| { spawn_bg("pkill", &["-x", "gammastep"]); nb1.remove_css_class("active"); dr1.set_visible(false); w1.set_default_size(585, -1); });
                        let (dr2, nb2, w2) = (drawer.clone(), nb_p.clone(), win_p.clone());
                        warm_b.connect_clicked(move |_| { spawn_bg("pkill", &["-x", "gammastep"]); glib::timeout_add_local_once(Duration::from_millis(120), || spawn_bg("gammastep", &["-P", "-O", "4500"])); nb2.add_css_class("active"); dr2.set_visible(false); w2.set_default_size(585, -1); });
                        let (dr3, nb3, w3) = (drawer.clone(), nb_p.clone(), win_p.clone());
                        deep_b.connect_clicked(move |_| { spawn_bg("pkill", &["-x", "gammastep"]); glib::timeout_add_local_once(Duration::from_millis(120), || spawn_bg("gammastep", &["-P", "-O", "3500"])); nb3.add_css_class("active"); dr3.set_visible(false); w3.set_default_size(585, -1); });
                        drawer.append(&off_b); drawer.append(&warm_b); drawer.append(&deep_b);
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

        let media_card = GtkBox::new(Orientation::Vertical, 8);
        media_card.add_css_class("cc-studio-card");
        media_card.set_vexpand(false);

        let m_hdr_row = GtkBox::new(Orientation::Horizontal, 6);
        m_hdr_row.set_halign(Align::Center);
        let m_ico = GtkImage::from_icon_name("audio-x-generic-symbolic");
        m_ico.set_pixel_size(15);
        let m_title = Label::new(Some("Nothing playing"));
        m_title.set_xalign(0.5);
        m_title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        m_title.add_css_class("cc-subhdr");
        m_hdr_row.append(&m_ico);
        m_hdr_row.append(&m_title);

        let m_artist = Label::new(Some("No active media player"));
        m_artist.set_xalign(0.5);
        m_artist.set_halign(Align::Center);
        m_artist.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        m_artist.add_css_class("cc-notif-body");

        let m_ctrls = GtkBox::new(Orientation::Horizontal, 6);
        m_ctrls.set_homogeneous(true);
        let prev_b = make_top_btn("media-skip-backward-symbolic", "Previous", false);
        let play_b = make_top_btn("media-playback-start-symbolic", "Play / Pause", false);
        let next_b = make_top_btn("media-skip-forward-symbolic", "Next", false);
        prev_b.connect_clicked(|_| media_action("previous"));
        play_b.connect_clicked(|btn| {
            media_action("play-pause");
            if let Some(img) = btn.child().and_then(|w| w.downcast::<GtkImage>().ok()) {
                let next = if img.icon_name().as_deref() == Some("media-playback-pause-symbolic") {
                    "media-playback-start-symbolic"
                } else {
                    "media-playback-pause-symbolic"
                };
                img.set_icon_name(Some(next));
            }
        });
        next_b.connect_clicked(|_| media_action("next"));
        m_ctrls.append(&prev_b);
        m_ctrls.append(&play_b);
        m_ctrls.append(&next_b);

        media_card.append(&m_hdr_row);
        media_card.append(&m_artist);
        media_card.append(&m_ctrls);
        left_col.append(&media_card);

        let dock_card = GtkBox::new(Orientation::Vertical, 7);
        dock_card.add_css_class("cc-studio-card");
        dock_card.set_vexpand(false);

        let dock_row = GtkBox::new(Orientation::Horizontal, 8);
        dock_row.set_margin_start(3);
        dock_row.set_margin_end(3);
        dock_row.set_halign(Align::Start);
        dock_row.set_valign(Align::Center);

        let dock_sc = ScrolledWindow::builder()
            .min_content_width(188)
            .max_content_width(188)
            .min_content_height(44)
            .hscrollbar_policy(PolicyType::Automatic)
            .vscrollbar_policy(PolicyType::Never)
            .halign(Align::Center)
            .valign(Align::Center)
            .vexpand(false)
            .child(&dock_row)
            .build();

        dock_sc.set_kinetic_scrolling(true);
        let sc_ctrl = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL | EventControllerScrollFlags::HORIZONTAL);
        let hadj = dock_sc.hadjustment();
        sc_ctrl.connect_scroll(move |_, dx, dy| {
            let delta = if dx.abs() > dy.abs() { dx } else { dy };
            let max_v = (hadj.upper() - hadj.page_size()).max(0.0);
            hadj.set_value((hadj.value() + delta * 44.0).clamp(0.0, max_v));
            glib::Propagation::Stop
        });
        dock_sc.add_controller(sc_ctrl);

        let add_form = GtkBox::new(Orientation::Vertical, 5);
        add_form.set_visible(false);

        let name_in = Entry::builder().placeholder_text("Label (e.g. Terminal)").build();
        name_in.add_css_class("cc-entry");
        let cmd_in = Entry::builder().placeholder_text("Command (e.g. foot)").build();
        cmd_in.add_css_class("cc-entry");
        let icon_in = Entry::builder().placeholder_text("Icon (default: utilities-terminal-symbolic)").build();
        icon_in.add_css_class("cc-entry");

        let form_btns = GtkBox::new(Orientation::Horizontal, 6);
        let save_b = left_btn("Add", "cc-mgr-btn");
        save_b.set_hexpand(true);
        let canc_b = left_btn("Cancel", "cc-dev-btn");
        form_btns.append(&save_b);
        form_btns.append(&canc_b);
        add_form.append(&name_in);
        add_form.append(&cmd_in);
        add_form.append(&icon_in);
        add_form.append(&form_btns);

        let render_dock: Rc<RefCell<Option<Box<dyn Fn()>>>> = Rc::new(RefCell::new(None));
        let rd_clone = render_dock.clone();
        let (dr_c, af_c, hp_d, win_d) = (dock_row.clone(), add_form.clone(), hide_panel.clone(), win.clone());

        *render_dock.borrow_mut() = Some(Box::new(move || {
            while let Some(c) = dr_c.first_child() { dr_c.remove(&c); }
            let presets = [
                ("applications-graphics-symbolic", "Theme Studio", "~/.local/bin/theme-studio"),
                ("preferences-system-symbolic", "Layout Tuner", "~/.local/bin/layout-tuner"),
                ("preferences-desktop-wallpaper-symbolic", "Wallpaper Picker", "~/.local/bin/wallpaper-picker"),
                ("preferences-color-symbolic", "Color Picker", "~/.local/bin/color-picker"),
            ];
            for (ico, tip, cmd) in presets {
                let b = make_round_btn(ico, tip);
                let hp = hp_d.clone();
                let c_str = cmd.to_string();
                b.connect_clicked(move |_| { spawn_bg("bash", &["-c", &c_str]); hp(); });
                dr_c.append(&b);
            }

            let home = std::env::var("HOME").unwrap_or_default();
            let cfg_p = format!("{}/.config/control-center/shortcuts.txt", home);
            if let Ok(content) = fs::read_to_string(&cfg_p) {
                for (idx, line) in content.lines().enumerate() {
                    let parts: Vec<&str> = line.splitn(3, '|').collect();
                    if parts.len() == 3 && !parts[2].trim().is_empty() {
                        let tip = format!("{} (Right-click to remove)", parts[0].trim());
                        let ico = if parts[1].trim().is_empty() { "utilities-terminal-symbolic" } else { parts[1].trim() };
                        let cmd = parts[2].trim().to_string();
                        let b = make_round_btn(ico, &tip);
                        let hp = hp_d.clone();
                        b.connect_clicked(move |_| { spawn_bg("bash", &["-c", &cmd]); hp(); });

                        let rc_click = GestureClick::builder().button(3).build();
                        let cfg_rm = cfg_p.clone();
                        let rd_rm = rd_clone.clone();
                        rc_click.connect_pressed(move |_, _, _, _| {
                            if let Ok(cur) = fs::read_to_string(&cfg_rm) {
                                let kept: Vec<&str> = cur.lines().enumerate().filter(|(i, _)| *i != idx).map(|(_, l)| l).collect();
                                let _ = fs::write(&cfg_rm, kept.join("\n") + if kept.is_empty() { "" } else { "\n" });
                            }
                            if let Some(ref f) = *rd_rm.borrow() { f(); }
                        });
                        b.add_controller(rc_click);
                        dr_c.append(&b);
                    }
                }
            }

            let plus_b = make_round_btn("list-add-symbolic", "Add Custom Shortcut");
            let (af_toggle, win_tog) = (af_c.clone(), win_d.clone());
            plus_b.connect_clicked(move |_| {
                let next_vis = !af_toggle.is_visible();
                af_toggle.set_visible(next_vis);
                if !next_vis { win_tog.set_default_size(585, -1); }
            });
            dr_c.append(&plus_b);
        }));

        if let Some(ref f) = *render_dock.borrow() { f(); }

        let (ni, ci, ii, af_s, rd_s, win_s) = (name_in.clone(), cmd_in.clone(), icon_in.clone(), add_form.clone(), render_dock.clone(), win.clone());
        save_b.connect_clicked(move |_| {
            let cmd_val = ci.text().trim().to_string();
            if !cmd_val.is_empty() {
                let name_val = if ni.text().trim().is_empty() { cmd_val.clone() } else { ni.text().trim().to_string() };
                let ico_val = if ii.text().trim().is_empty() { "utilities-terminal-symbolic".into() } else { ii.text().trim().to_string() };
                let home = std::env::var("HOME").unwrap_or_default();
                let dir = format!("{}/.config/control-center", home);
                let _ = fs::create_dir_all(&dir);
                let cfg_p = format!("{}/shortcuts.txt", dir);
                let mut cur = fs::read_to_string(&cfg_p).unwrap_or_default();
                if !cur.is_empty() && !cur.ends_with('\n') { cur.push('\n'); }
                cur.push_str(&format!("{}|{}|{}\n", name_val, ico_val, cmd_val));
                let _ = fs::write(&cfg_p, cur);
                ni.set_text(""); ci.set_text(""); ii.set_text("");
            }
            af_s.set_visible(false);
            win_s.set_default_size(585, -1);
            if let Some(ref f) = *rd_s.borrow() { f(); }
        });

        let (af_cancel, win_c) = (add_form.clone(), win.clone());
        canc_b.connect_clicked(move |_| { af_cancel.set_visible(false); win_c.set_default_size(585, -1); });

        dock_card.append(&dock_sc);
        dock_card.append(&add_form);
        left_col.append(&dock_card);

        let right_col = GtkBox::new(Orientation::Vertical, 8);
        let sliders = GtkBox::new(Orientation::Vertical, 8);
        sliders.add_css_class("cc-slider-card");
        let make_sq_btn = |icon_name: &str| -> (Button, GtkImage) {
            let b = Button::new(); b.set_has_frame(false); b.add_css_class("cc-mute-btn");
            b.set_size_request(30, 30); b.set_valign(Align::Center); b.set_halign(Align::Center);
            let img = GtkImage::from_icon_name(icon_name);
            img.set_pixel_size(15); img.set_halign(Align::Center); img.set_valign(Align::Center);
            b.set_child(Some(&img)); (b, img)
        };

        let last_vol_t = Rc::new(RefCell::new(Instant::now() - Duration::from_secs(1)));
        let v_row = GtkBox::new(Orientation::Horizontal, 8);
        let (v_mute, v_m_lbl) = make_sq_btn("audio-volume-high-symbolic");
        let v_s = Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 2.0); v_s.set_hexpand(true);
        let lvt = last_vol_t.clone();
        v_s.connect_value_changed(move |s| {
            if lvt.borrow().elapsed() >= Duration::from_millis(40) {
                *lvt.borrow_mut() = Instant::now();
                spawn_bg("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{}%", s.value() as i32)]);
            }
        });
        let (vm_c, vm_l) = (v_mute.clone(), v_m_lbl.clone());
        v_mute.connect_clicked(move |_| {
            spawn_bg("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]);
            let m = !vm_c.has_css_class("muted");
            if m { vm_c.add_css_class("muted"); vm_l.set_icon_name(Some("audio-volume-muted-symbolic")); }
            else { vm_c.remove_css_class("muted"); vm_l.set_icon_name(Some("audio-volume-high-symbolic")); }
        });
        v_row.append(&v_mute); v_row.append(&v_s); sliders.append(&v_row);

        let last_mic_t = Rc::new(RefCell::new(Instant::now() - Duration::from_secs(1)));
        let m_row = GtkBox::new(Orientation::Horizontal, 8);
        let (m_mute, m_m_lbl) = make_sq_btn("audio-input-microphone-symbolic");
        let m_s = Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 2.0); m_s.set_hexpand(true);
        let lmt = last_mic_t.clone();
        m_s.connect_value_changed(move |s| {
            if lmt.borrow().elapsed() >= Duration::from_millis(40) {
                *lmt.borrow_mut() = Instant::now();
                spawn_bg("wpctl", &["set-volume", "@DEFAULT_AUDIO_SOURCE@", &format!("{}%", s.value() as i32)]);
            }
        });
        let (mm_c, mm_l) = (m_mute.clone(), m_m_lbl.clone());
        m_mute.connect_clicked(move |_| {
            spawn_bg("wpctl", &["set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"]);
            let m = !mm_c.has_css_class("muted");
            if m { mm_c.add_css_class("muted"); mm_l.set_icon_name(Some("microphone-sensitivity-muted-symbolic")); }
            else { mm_c.remove_css_class("muted"); mm_l.set_icon_name(Some("audio-input-microphone-symbolic")); }
        });
        m_row.append(&m_mute); m_row.append(&m_s); sliders.append(&m_row);

        let last_br_t = Rc::new(RefCell::new(Instant::now() - Duration::from_secs(1)));
        let b_row = GtkBox::new(Orientation::Horizontal, 8);
        let b_ico = Button::new(); b_ico.set_has_frame(false); b_ico.add_css_class("cc-mute-btn");
        b_ico.set_size_request(30, 30); b_ico.set_valign(Align::Center); b_ico.set_halign(Align::Center); b_ico.set_can_target(false);
        let b_img = GtkImage::from_icon_name("display-brightness-symbolic"); b_img.set_pixel_size(15);
        b_ico.set_child(Some(&b_img));
        let b_s = Scale::with_range(Orientation::Horizontal, 5.0, 100.0, 2.0); b_s.set_hexpand(true);
        let lbt = last_br_t.clone();
        b_s.connect_value_changed(move |s| {
            if lbt.borrow().elapsed() >= Duration::from_millis(40) {
                *lbt.borrow_mut() = Instant::now();
                spawn_bg("brightnessctl", &["s", &format!("{}%", s.value() as i32)]);
            }
        });
        b_row.append(&b_ico); b_row.append(&b_s); sliders.append(&b_row);
        right_col.append(&sliders);

        let n_card = GtkBox::new(Orientation::Vertical, 6);
        n_card.add_css_class("cc-notif-card"); n_card.set_vexpand(true);
        let n_top = GtkBox::new(Orientation::Horizontal, 6);
        let n_hdr = Label::new(Some("Notifications")); n_hdr.add_css_class("cc-subhdr"); n_hdr.set_xalign(0.0); n_hdr.set_hexpand(true);
        let clr_btn = Button::with_label("Clear"); clr_btn.add_css_class("cc-clear-btn");
        n_top.append(&n_hdr); n_top.append(&clr_btn); n_card.append(&n_top);

        let n_list = GtkBox::new(Orientation::Vertical, 5); n_list.set_vexpand(true);
        let n_sc = ScrolledWindow::builder().min_content_height(56).vexpand(true).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::Automatic).child(&n_list).build();
        n_card.append(&n_sc); right_col.append(&n_card);

        let nl_c = n_list.clone();
        clr_btn.connect_clicked(move |_| {
            let home = std::env::var("HOME").unwrap_or_default();
            let _ = fs::remove_file(format!("{}/.cache/niri-notify-history.txt", home));
            spawn_bg("niri-notify", &["dismiss", "-a"]);
            while let Some(c) = nl_c.first_child() { nl_c.remove(&c); }
            let empty = Label::new(Some("¯\\_(-_-)_/¯")); empty.set_halign(Align::Center); empty.set_valign(Align::Center); empty.set_vexpand(true); empty.set_hexpand(true); empty.set_opacity(0.45); nl_c.append(&empty);
        });

        split.append(&left_col); split.append(&right_col); root.append(&split);
        rev.set_child(Some(&root)); win.set_child(Some(&rev));
        let is_daemon = std::env::var("CC_DAEMON").as_deref() == Ok("1");
        if is_daemon {
            rev.set_reveal_child(false);
            win.set_visible(false);
        } else {
            animate_drop(&win, &rev, true, is_closing.clone());
        }

        let refresh = {
            let (wb, bb, hb, ab, db, nb, vs, vm, vml, ms, mm, mml, bs, bat_l, vpn_l, rec_l, n_l, mt_l, ma_l, pb_btn) = (
                w_btn.clone(), b_btn.clone(), h_btn.clone(), a_btn.clone(), d_btn.clone(), n_btn.clone(),
                v_s.clone(), v_mute.clone(), v_m_lbl.clone(), m_s.clone(), m_mute.clone(), m_m_lbl.clone(), b_s.clone(),
                bat_lbl.clone(), vpn_lbl.clone(), rec_lbl.clone(), n_list.clone(), m_title.clone(), m_artist.clone(), play_b.clone()
            );
            move || {
                let (tx, rx) = mpsc::channel();
                thread::spawn(move || {
                    let h_wifi = thread::spawn(|| run_out("nmcli", &["radio", "wifi"]) == "enabled");
                    let h_bt = thread::spawn(|| run_out("bluetoothctl", &["show"]).to_uppercase().contains("POWERED: YES"));
                    let h_hs = thread::spawn(|| run_out("nmcli", &["-t", "-f", "NAME", "con", "show", "--active"]).lines().any(|l| l == "Hotspot"));
                    let h_ap = thread::spawn(|| run_out("rfkill", &["list", "wifi"]).contains("Soft blocked: yes") && run_out("rfkill", &["list", "bluetooth"]).contains("Soft blocked: yes"));
                    let h_dnd = thread::spawn(|| std::path::Path::new(&format!("{}/.cache/niri-notify-dnd", std::env::var("HOME").unwrap_or_default())).exists());
                    let h_nl = thread::spawn(|| !run_out("pgrep", &["-x", "gammastep"]).is_empty());
                    let h_audio = thread::spawn(|| {
                        let v_out = run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]);
                        let v_muted = v_out.contains("[MUTED]");
                        let vol = v_out.split_whitespace().nth(1).and_then(|s| s.parse::<f64>().ok()).map(|v| v * 100.0).unwrap_or(50.0);
                        let m_out = run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SOURCE@"]);
                        let m_muted = m_out.contains("[MUTED]");
                        let mic = m_out.split_whitespace().nth(1).and_then(|s| s.parse::<f64>().ok()).map(|v| v * 100.0).unwrap_or(65.0);
                        (vol, v_muted, mic, m_muted)
                    });
                    let h_notifs = thread::spawn(read_notifs);
                    let br = read_brightness_fast();
                    let bat = read_battery();
                    let vpn = check_vpn();
                    let rec = check_rec();
                    let wifi_on = h_wifi.join().unwrap_or(false);
                    let bt_on = h_bt.join().unwrap_or(false);
                    let hs_on = h_hs.join().unwrap_or(false);
                    let ap_on = h_ap.join().unwrap_or(false);
                    let dnd_on = h_dnd.join().unwrap_or(false);
                    let nl_on = h_nl.join().unwrap_or(false);
                    let (vol, v_muted, mic, m_muted) = h_audio.join().unwrap_or((50.0, false, 65.0, false));
                    let notifs = h_notifs.join().unwrap_or_default();
                    let (p_stat, p_title, p_art) = read_any_media();
                    let _ = tx.send((wifi_on, bt_on, hs_on, ap_on, dnd_on, nl_on, vol, v_muted, mic, m_muted, br, bat, vpn, rec, notifs, p_stat, p_title, p_art));
                });

                let (wb, bb, hb, ab, db, nb, vs, vm, vml, ms, mm, mml, bs, bat_l, vpn_l, rec_l, n_l, mt_l, ma_l, pb_btn) = (
                    wb.clone(), bb.clone(), hb.clone(), ab.clone(), db.clone(), nb.clone(),
                    vs.clone(), vm.clone(), vml.clone(), ms.clone(), mm.clone(), mml.clone(), bs.clone(), bat_l.clone(), vpn_l.clone(), rec_l.clone(), n_l.clone(), mt_l.clone(), ma_l.clone(), pb_btn.clone()
                );
                glib::timeout_add_local(Duration::from_millis(15), move || {
                    if let Ok((wifi_on, bt_on, hs_on, ap_on, dnd_on, nl_on, vol, v_muted, mic, m_muted, br, bat, vpn, rec, notifs, p_stat, p_title, p_art)) = rx.try_recv() {
                        for (btn, st) in [(&wb, wifi_on), (&bb, bt_on), (&hb, hs_on), (&ab, ap_on), (&db, dnd_on), (&nb, nl_on)] {
                            if st { btn.add_css_class("active"); } else { btn.remove_css_class("active"); }
                        }
                        if p_stat.is_empty() || p_title.is_empty() {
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
                    else if last_hide.borrow().elapsed() > Duration::from_millis(180) {
                        apply_live_css(&display); animate_drop(&win, &rev, true, ic_sock.clone()); refresh();
                    }
                }
                glib::ControlFlow::Continue
            });
        }
    });
    app.run();
}
