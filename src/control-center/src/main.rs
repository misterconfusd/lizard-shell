use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CssProvider, EventControllerKey, Grid,
    Image as GtkImage, Label, Orientation, PasswordEntry, PolicyType, Scale, ScrolledWindow,
    Window,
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
window.cc-window, window.cc-window.background { background: transparent; border: none; box-shadow: none; }
.cc-card { padding: 16px; border-radius: 16px; }
.cc-header { font-weight: 800; font-size: 11.5pt; letter-spacing: 0.2px; }
.cc-pill { background-color: alpha({1}, 0.12); border-radius: 8px; padding: 3px 8px; font-size: 8.5pt; font-weight: bold; }
.cc-pill.rec { background-color: rgba(243, 139, 168, 0.25); color: #f38ba8; }
.cc-pill.vpn { background-color: rgba(166, 227, 161, 0.22); color: #a6e3a1; }
.cc-tile { min-height: 46px; background-color: alpha({1}, 0.11); border-radius: 12px; padding: 4px 6px 4px 12px; border: 1px solid alpha({1}, 0.12); }
.cc-tile:hover { background-color: alpha({1}, 0.18); }
.cc-tile button, .cc-tile button:focus { background: transparent; border: none; box-shadow: none; outline: none; padding: 0; }
.cc-arrow { min-width: 34px; min-height: 34px; padding: 0; margin-right: 4px; border-radius: 9px; border: none; }
.cc-arrow:hover { background-color: rgba(0, 0, 0, 0.16); }
.cc-drawer { background-color: alpha({1}, 0.08); border: 1px solid alpha({1}, 0.18); border-radius: 12px; padding: 10px; }
.cc-dev-btn { background-color: alpha({1}, 0.11); border-radius: 8px; padding: 7px 12px; margin: 2px 0; border: none; }
.cc-dev-btn:hover { background-color: alpha({1}, 0.20); }
.cc-mgr-btn { background-color: alpha({1}, 0.15); border: none; border-radius: 8px; padding: 7px 12px; margin-top: 4px; font-weight: bold; }
.cc-entry { background-color: rgba(0, 0, 0, 0.25); border: 1px solid alpha({1}, 0.25); border-radius: 8px; padding: 6px 10px; }
.cc-prop-box { background-color: rgba(0, 0, 0, 0.22); border-radius: 8px; padding: 8px 10px; font-size: 8.8pt; }
.cc-qr { font-family: monospace; font-size: 5.5pt; line-height: 0.9; background-color: {1}; color: #000000; border-radius: 8px; padding: 8px; }
.cc-slider-card { background-color: alpha({1}, 0.08); border: 1px solid alpha({1}, 0.12); border-radius: 12px; padding: 12px 14px; }
.cc-mute-btn, .cc-mute-btn:disabled { min-width: 32px; min-height: 32px; padding: 0; margin: 0; border-radius: 8px; background-color: alpha({1}, 0.12); border: none; opacity: 1.0; }
.cc-mute-btn:focus { outline: none; box-shadow: none; }
.cc-mute-btn image { -gtk-icon-style: symbolic; color: currentColor; opacity: 1.0; }
.cc-mute-btn.muted { background-color: rgba(243, 139, 168, 0.32); }
scale trough { min-height: 16px; border-radius: 8px; background-color: alpha({1}, 0.18); border: none; }
scale highlight { min-height: 16px; border-radius: 8px; border: none; }
scale slider { min-width: 0px; min-height: 0px; margin: 0; padding: 0; background: transparent; border: none; box-shadow: none; }
.cc-notif-card { background-color: alpha({1}, 0.08); border: 1px solid alpha({1}, 0.12); border-radius: 12px; padding: 12px; }
.cc-notif-item { background-color: alpha({1}, 0.09); border-radius: 10px; padding: 8px 10px; }
.cc-notif-app { font-size: 8pt; opacity: 0.72; font-weight: bold; }
.cc-clear-btn { background-color: alpha({1}, 0.13); border-radius: 8px; padding: 4px 10px; font-size: 8.5pt; border: none; }
scrollbar, scrollbar trough, scrollbar slider { min-width: 0; min-height: 0; opacity: 0; background: transparent; border: none; }
scrolledwindow undershoot.top, scrolledwindow undershoot.bottom,
scrolledwindow overshoot.top, scrolledwindow overshoot.bottom { background: none; background-image: none; box-shadow: none; }
.cc-power-btn { background-color: alpha({1}, 0.12); border: 1px solid alpha({1}, 0.12); border-radius: 10px; padding: 9px 10px; font-weight: 600; }
.cc-power-btn:hover { background-color: alpha({1}, 0.22); }
.cc-power-btn image { -gtk-icon-style: symbolic; color: currentColor; }
";
fn run_out(prog: &str, args: &[&str]) -> String {
    Command::new(prog)
        .args(args)
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn spawn_bg(prog: &str, args: &[&str]) {
    let _ = Command::new(prog)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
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
    let mut c = (
        "#0c0e16".into(),
        "#e1e1ee".into(),
        "#b5c4ff".into(),
        "#424655".into(),
    );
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
    let payload = if pass.is_empty() {
        format!("WIFI:T:nopass;S:{};;", ssid)
    } else {
        format!("WIFI:T:WPA;S:{};P:{};;", ssid, pass)
    };
    let Ok(code) = QrCode::new(payload.as_bytes()) else {
        return "QR unavailable".into();
    };
    let w = code.width();
    let mut out = String::new();
    let quiet = 1isize;
    let mut y = -quiet;
    while y < w as isize + quiet {
        for x in -quiet..(w as isize + quiet) {
            let top = x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < w
                && code[(x as usize, y as usize)] == QrColor::Dark;
            let bot = x >= 0 && (y + 1) >= 0 && (x as usize) < w && ((y + 1) as usize) < w
                && code[(x as usize, (y + 1) as usize)] == QrColor::Dark;
            out.push(match (top, bot) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            });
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
fn read_bt_adapter() -> (String, String, bool, bool) {
    let out = run_out("bluetoothctl", &["show"]);
    let (mut name, mut mac, mut disc, mut pair) = ("Controller".into(), "-".into(), false, false);
    for l in out.lines() {
        let t = l.trim();
        if let Some(rest) = t.strip_prefix("Controller ") { mac = rest.split_whitespace().next().unwrap_or("-").into(); }
        else if let Some(v) = t.strip_prefix("Alias:") { name = v.trim().into(); }
        else if let Some(v) = t.strip_prefix("Discoverable:") { disc = v.trim() == "yes"; }
        else if let Some(v) = t.strip_prefix("Pairable:") { pair = v.trim() == "yes"; }
    }
    (name, mac, disc, pair)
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

fn check_vpn() -> bool {
    !run_out("nmcli", &["-t", "-f", "TYPE,STATE", "con", "show", "--active"])
        .lines().filter(|l| l.contains("vpn:") || l.contains("wireguard:")).collect::<String>().is_empty()
        || !run_out("pgrep", &["-x", "Throne"]).is_empty()
        || !run_out("pgrep", &["-x", "nekoray"]).is_empty()
        || !run_out("pgrep", &["-x", "openvpn"]).is_empty()
}

fn check_rec() -> bool {
    !run_out("pgrep", &["-x", "wf-recorder"]).is_empty()
        || !run_out("pgrep", &["-x", "wl-screenrec"]).is_empty()
        || !run_out("pgrep", &["-x", "obs"]).is_empty()
}

fn is_osd_noise(app: &str, sum: &str) -> bool {
    let a = app.to_lowercase(); let s = sum.to_lowercase();
    a == "volume" || a == "brightness" || a == "osd"
        || s.starts_with("volume:") || s.starts_with("brightness:") || s.starts_with("silent mode:")
}

fn read_notifs() -> Vec<(u64, String, String, String)> {
    let home = std::env::var("HOME").unwrap_or_default();
    let min_id: u64 = fs::read_to_string(format!("{}/.cache/cc.notif_min_id", home))
        .unwrap_or_default().trim().parse().unwrap_or(0);
    let out = run_out("makoctl", &["history"]);
    let mut list = Vec::new();
    let (mut id, mut sum, mut app, mut body) = (0u64, String::new(), String::new(), String::new());
    for line in out.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Notification ") {
            if id > min_id && !sum.is_empty() && !is_osd_noise(&app, &sum) {
                list.push((id, app.clone(), sum.clone(), body.clone()));
            }
            sum.clear(); app.clear(); body.clear();
            if let Some((id_s, s)) = rest.split_once(':') {
                id = id_s.trim().parse().unwrap_or(0);
                sum = s.trim().to_string();
            }
        } else if let Some(a) = t.strip_prefix("App name:") { app = a.trim().to_string(); }
        else if let Some(b) = t.strip_prefix("Body:") { body = b.trim().to_string(); }
    }
    if id > min_id && !sum.is_empty() && !is_osd_noise(&app, &sum) {
        list.push((id, app, sum, body));
    }
    list.into_iter().take(12).collect()
}

fn max_notif_id() -> u64 {
    run_out("makoctl", &["history"]).lines()
        .filter_map(|l| l.trim().strip_prefix("Notification "))
        .filter_map(|r| r.split_once(':'))
        .filter_map(|(id_s, _)| id_s.trim().parse::<u64>().ok())
        .max().unwrap_or(0)
}
fn make_tile(icon_name: &str, text: &str, active: bool, arrow: bool) -> (GtkBox, Button, Label, Option<Button>) {
    let outer = GtkBox::new(Orientation::Horizontal, 2);
    outer.add_css_class("cc-tile");
    if active { outer.add_css_class("active"); }
    let btn = Button::new(); btn.set_has_frame(false); btn.set_hexpand(true);
    let inner = GtkBox::new(Orientation::Horizontal, 9);
    let ico = GtkImage::from_icon_name(icon_name); ico.set_pixel_size(16);
    let lb = Label::new(Some(text)); lb.set_xalign(0.0); lb.set_ellipsize(gtk4::pango::EllipsizeMode::End); lb.set_hexpand(true);
    inner.append(&ico); inner.append(&lb);
    btn.set_child(Some(&inner)); outer.append(&btn);
    let arr_opt = if arrow {
        let arr = Button::new(); arr.set_has_frame(false); arr.add_css_class("cc-arrow");
        let a_ico = GtkImage::from_icon_name("pan-down-symbolic"); a_ico.set_pixel_size(14);
        arr.set_child(Some(&a_ico)); outer.append(&arr); Some(arr)
    } else { None };
    (outer, btn, lb, arr_opt)
}

fn make_action_btn(icon_name: &str, text: &str) -> Button {
    let b = Button::new(); b.add_css_class("cc-power-btn");
    let row = GtkBox::new(Orientation::Horizontal, 6);
    row.set_halign(Align::Center); row.set_valign(Align::Center);
    let ico = GtkImage::from_icon_name(icon_name); ico.set_pixel_size(15);
    let lbl = Label::new(Some(text));
    row.append(&ico); row.append(&lbl);
    b.set_child(Some(&row)); b
}

fn set_tile(tile: &GtkBox, lbl: &Label, state: bool, text: &str) {
    if state { tile.add_css_class("active"); } else { tile.remove_css_class("active"); }
    lbl.set_text(text);
}

fn left_btn(label: &str, cls: &str) -> Button {
    let b = Button::new(); b.add_css_class(cls);
    let lb = Label::new(Some(label)); lb.set_xalign(0.0); lb.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    b.set_child(Some(&lb)); b
}

fn apply_live_css(display: &gtk4::gdk::Display) {
    let (bg, fg, acc, brd) = live_colors();
    let css = format!(
        ".cc-card {{ background-color: {}; color: {}; border: 2px solid {}; border-radius: 16px; }}
         .cc-tile, .cc-dev-btn, .cc-power-btn, .cc-pill, .cc-clear-btn, .cc-entry, .cc-mute-btn, .cc-prop-box {{ color: {}; }}
         .cc-tile image, .cc-power-btn image {{ -gtk-icon-style: symbolic; color: {}; }}
         .cc-tile.active {{ background-color: {}; color: {}; }}
         .cc-tile.active label, .cc-tile.active image {{ -gtk-icon-style: symbolic; color: {}; font-weight: bold; }}
         scale highlight {{ background-color: {}; }}
         .cc-mgr-btn {{ color: {}; }}",
        hex_to_rgba(&bg, 1.0), fg, brd, fg, fg, acc, bg, bg, acc, acc
    );
    let p = CssProvider::new(); p.load_from_data(&css);
    gtk4::style_context_add_provider_for_display(display, &p, gtk4::STYLE_PROVIDER_PRIORITY_USER + 2);
}

fn animate_slide(win: &Window, opening: bool) {
    let home = std::env::var("HOME").unwrap_or_default();
    let is_left = fs::read_to_string(format!("{}/.cache/cc.side", home)).unwrap_or_default().trim() == "left";
    let edge = if is_left { Edge::Left } else { Edge::Right };
    win.set_anchor(Edge::Left, is_left); win.set_anchor(Edge::Right, !is_left);
    let start_m = if opening { -370 } else { 5 };
    let end_m = if opening { 5 } else { -370 };
    let t0 = Instant::now();
    let w = win.clone();
    if opening { w.set_margin(edge, start_m); w.set_visible(true); w.present(); }
    glib::timeout_add_local(Duration::from_millis(8), move || {
        let p = (t0.elapsed().as_secs_f64() * 1000.0 / 160.0).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - p).powi(3);
        w.set_margin(edge, (start_m as f64 + (end_m - start_m) as f64 * ease).round() as i32);
        if p >= 1.0 {
            if !opening { let _ = fs::remove_file(format!("{}/.cache/cc.sock", std::env::var("HOME").unwrap_or_default())); std::process::exit(0); }
            glib::ControlFlow::Break
        } else { glib::ControlFlow::Continue }
    });
}
fn main() {
    let home = std::env::var("HOME").unwrap_or_default();
    let sock_path = format!("{}/.cache/cc.sock", home);
    if let Ok(mut s) = UnixStream::connect(&sock_path) { let _ = s.write_all(b"t"); return; }

    let app = Application::builder().application_id("local.niri.controlcenter").flags(ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(move |app| {
        let display = gtk4::gdk::Display::default().unwrap();
        let p_st = CssProvider::new(); p_st.load_from_data(STATIC_CSS);
        gtk4::style_context_add_provider_for_display(&display, &p_st, gtk4::STYLE_PROVIDER_PRIORITY_USER);
        apply_live_css(&display);

        let win = Window::builder().application(app).title("Control Center").default_width(360).build();
        win.add_css_class("cc-window"); win.init_layer_shell(); win.set_layer(Layer::Top);
        win.set_namespace("control-center"); win.set_keyboard_mode(KeyboardMode::OnDemand);
        win.set_anchor(Edge::Top, true); win.set_anchor(Edge::Bottom, true); win.set_anchor(Edge::Right, true);
        win.set_margin(Edge::Top, 5); win.set_margin(Edge::Bottom, 5); win.set_margin(Edge::Right, 5);

        let last_hide = Rc::new(RefCell::new(Instant::now() - Duration::from_secs(5)));
        let is_closing = Rc::new(RefCell::new(false));
        let hide_panel = {
            let (win_h, lh, ic) = (win.clone(), last_hide.clone(), is_closing.clone());
            move || {
                if !win_h.is_visible() || *ic.borrow() { return; }
                *ic.borrow_mut() = true;
                *lh.borrow_mut() = Instant::now();
                animate_slide(&win_h, false);
            }
        };

        let hp_f = hide_panel.clone();
        win.connect_is_active_notify(move |w| if !w.is_active() && w.is_visible() { hp_f(); });
        let kc = EventControllerKey::new(); let hp_k = hide_panel.clone();
        kc.connect_key_pressed(move |_, k, _, _| {
            if k == gtk4::gdk::Key::Escape { hp_k(); glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        win.add_controller(kc);

        let root = GtkBox::new(Orientation::Vertical, 10); root.add_css_class("cc-card"); root.set_vexpand(true);
        let top = GtkBox::new(Orientation::Horizontal, 6);
        let title = Label::new(Some("Quick Settings")); title.add_css_class("cc-header"); title.set_xalign(0.0); title.set_hexpand(true);
        let rec_lbl = Label::new(Some("● REC")); rec_lbl.add_css_class("cc-pill"); rec_lbl.add_css_class("rec"); rec_lbl.set_visible(false);
        let vpn_lbl = Label::new(Some(" VPN")); vpn_lbl.add_css_class("cc-pill"); vpn_lbl.add_css_class("vpn"); vpn_lbl.set_visible(false);
        let bat_lbl = Label::new(None); bat_lbl.add_css_class("cc-pill"); bat_lbl.set_visible(false);
        top.append(&title); top.append(&rec_lbl); top.append(&vpn_lbl); top.append(&bat_lbl);
        root.append(&top);

        let body = GtkBox::new(Orientation::Vertical, 10);
        let body_sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::Automatic).kinetic_scrolling(false).child(&body).build();
        root.append(&body_sc);

        let grid = Grid::builder().row_spacing(8).column_spacing(8).column_homogeneous(true).build();
        let (w_box, w_btn, w_lbl, w_arr) = make_tile("network-wireless-signal-excellent-symbolic", "Wi-Fi", false, true);
        let (wb, wl) = (w_box.clone(), w_lbl.clone());
        w_btn.connect_clicked(move |_| {
            let on = !wb.has_css_class("active");
            spawn_bg("nmcli", &["radio", "wifi", if on { "on" } else { "off" }]);
            set_tile(&wb, &wl, on, if on { "Wi-Fi On" } else { "Wi-Fi Off" });
        });
        grid.attach(&w_box, 0, 0, 1, 1);

        let (b_box, b_btn, b_lbl, b_arr) = make_tile("bluetooth-active-symbolic", "Bluetooth", false, true);
        let (bb, bl) = (b_box.clone(), b_lbl.clone());
        b_btn.connect_clicked(move |_| {
            let on = !bb.has_css_class("active");
            spawn_bg("bluetoothctl", &["power", if on { "on" } else { "off" }]);
            set_tile(&bb, &bl, on, if on { "Bluetooth" } else { "BT Off" });
        });
        grid.attach(&b_box, 1, 0, 1, 1);
        let (d_box, d_btn, d_lbl, _) = make_tile("notifications-disabled-symbolic", "DND Off", false, false);
        let (db, dl) = (d_box.clone(), d_lbl.clone());
        d_btn.connect_clicked(move |_| {
            let on = !db.has_css_class("active");
            set_tile(&db, &dl, on, if on { "DND On" } else { "DND Off" });
            if on {
                spawn_bg("notify-send", &["-u", "low", "-h", "string:x-canonical-private-synchronous:dnd", "Silent Mode: ON", "Popups muted"]);
                glib::timeout_add_local_once(Duration::from_millis(1600), || spawn_bg("makoctl", &["mode", "-a", "do-not-disturb"]));
            } else {
                spawn_bg("makoctl", &["mode", "-r", "do-not-disturb"]);
                spawn_bg("notify-send", &["-u", "low", "-h", "string:x-canonical-private-synchronous:dnd", "Silent Mode: OFF", "Notifications active"]);
            }
        });
        grid.attach(&d_box, 0, 1, 1, 1);

        let (n_box, n_btn, n_lbl, _) = make_tile("weather-clear-night-symbolic", "Night Light", false, false);
        let (nb, nl) = (n_box.clone(), n_lbl.clone());
        n_btn.connect_clicked(move |_| {
            let on = !nb.has_css_class("active");
            set_tile(&nb, &nl, on, if on { "Night Light On" } else { "Night Light" });
            if on {
                spawn_bg("pkill", &["-x", "gammastep"]);
                glib::timeout_add_local_once(Duration::from_millis(150), || spawn_bg("gammastep", &["-P", "-O", "4500"]));
            } else { spawn_bg("pkill", &["-x", "gammastep"]); }
        });
        grid.attach(&n_box, 1, 1, 1, 1);

        let (c_box, c_btn, _, _) = make_tile("preferences-color-symbolic", "Theme Color", false, false);
        let hp_c = hide_panel.clone();
        c_btn.connect_clicked(move |_| { spawn_bg("bash", &["-c", "~/.local/bin/color-picker"]); hp_c(); });
        grid.attach(&c_box, 0, 2, 1, 1);

        let (p_box, p_btn, _, _) = make_tile("preferences-desktop-wallpaper-symbolic", "Wallpaper", false, false);
        let hp_p = hide_panel.clone();
        p_btn.connect_clicked(move |_| { spawn_bg("bash", &["-c", "~/.local/bin/wallpaper-picker"]); hp_p(); });
        grid.attach(&p_box, 1, 2, 1, 1);
        body.append(&grid);

        let drawer = GtkBox::new(Orientation::Vertical, 6);
        drawer.add_css_class("cc-drawer"); drawer.set_visible(false);
        body.append(&drawer);

        let d_mode: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
        let pop = {
            let (drawer, d_mode, hp_m) = (drawer.clone(), d_mode.clone(), hide_panel.clone());
            move |mode: &str| {
                if drawer.is_visible() && *d_mode.borrow() == mode { drawer.set_visible(false); return; }
                *d_mode.borrow_mut() = mode.into();
                while let Some(c) = drawer.first_child() { drawer.remove(&c); }
                let loading = Label::new(Some(if mode == "wifi" { "Scanning networks..." } else { "Loading devices..." }));
                loading.set_xalign(0.0); drawer.append(&loading); drawer.set_visible(true);
                let (tx_d, rx_d) = mpsc::channel();
                let m_str = mode.to_string();
                thread::spawn(move || {
                    if m_str == "wifi" {
                        let saved = run_out("nmcli", &["-t", "-f", "NAME", "con", "show"]);
                        let wifi = run_out("nmcli", &["-t", "-f", "ACTIVE,SIGNAL,SECURITY,SSID", "dev", "wifi", "list"]);
                        let _ = tx_d.send((saved, wifi));
                    } else {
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
                        let _ = tx_d.send((devs, infos));
                    }
                });
                let (dr_async, hp_async, mode_c) = (drawer.clone(), hp_m.clone(), mode.to_string());
                glib::timeout_add_local(Duration::from_millis(15), move || {
                    let Ok((d1, d2)) = rx_d.try_recv() else { return glib::ControlFlow::Continue; };
                    while let Some(c) = dr_async.first_child() { dr_async.remove(&c); }
                    let (drawer, hp_m) = (dr_async.clone(), hp_async.clone());
                    if mode_c == "wifi" {
                        let saved_list: Vec<&str> = d1.lines().collect();
                        let mut seen = Vec::new();
                        for line in d2.lines() {
                            let p: Vec<&str> = line.splitn(4, ':').collect();
                            if p.len() == 4 && !p[3].is_empty() && !seen.contains(&p[3].to_string()) && seen.len() < 4 {
                                seen.push(p[3].to_string());
                                let active = p[0] == "yes";
                                let ssid = p[3].to_string();
                                let known = active || saved_list.contains(&ssid.as_str()) || p[2].is_empty();
                                let b = left_btn(&format!("{} ({}%)", ssid, p[1]), "cc-dev-btn");
                                let dr = drawer.clone();
                                b.connect_clicked(move |_| {
                                    if known {
                                        spawn_bg("nmcli", &["dev", "wifi", "connect", &ssid]);
                                        dr.set_visible(false);
                                    } else {
                                        while let Some(c) = dr.first_child() { dr.remove(&c); }
                                        let hdr = Label::new(Some(&format!("Password for {}", ssid))); hdr.set_xalign(0.0);
                                        let pw = PasswordEntry::new(); pw.set_show_peek_icon(true); pw.add_css_class("cc-entry");
                                        let row = GtkBox::new(Orientation::Horizontal, 6);
                                        let ok = left_btn("Connect", "cc-mgr-btn"); ok.set_hexpand(true);
                                        let cancel = left_btn("Cancel", "cc-dev-btn");
                                        let (s1, p1, d1) = (ssid.clone(), pw.clone(), dr.clone());
                                        ok.connect_clicked(move |_| { spawn_bg("nmcli", &["dev", "wifi", "connect", &s1, "password", &p1.text()]); d1.set_visible(false); });
                                        let d2 = dr.clone(); cancel.connect_clicked(move |_| d2.set_visible(false));
                                        row.append(&ok); row.append(&cancel); dr.append(&hdr); dr.append(&pw); dr.append(&row); pw.grab_focus();
                                    }
                                });
                                drawer.append(&b);
                            }
                        }
                        let scan = left_btn("  Rescan Networks", "cc-dev-btn");
                        let dr_s = drawer.clone();
                        scan.connect_clicked(move |_| { spawn_bg("nmcli", &["dev", "wifi", "rescan"]); dr_s.set_visible(false); });
                        drawer.append(&scan);
                        let add_btn = left_btn("  Additional Settings (QR & Info)", "cc-mgr-btn");
                        let dr_a = drawer.clone();
                        add_btn.connect_clicked(move |_| {
                            while let Some(c) = dr_a.first_child() { dr_a.remove(&c); }
                            let (ssid, pass, iface, ip, gw, dns) = read_wifi_details();
                            let box_p = GtkBox::new(Orientation::Vertical, 4); box_p.add_css_class("cc-prop-box");
                            for line in [format!("Network: {}", if ssid.is_empty() { "Offline" } else { &ssid }), format!("Device: {}", iface), format!("IPv4: {}", ip), format!("Gateway: {}", gw), format!("DNS: {}", dns)] {
                                let l = Label::new(Some(&line)); l.set_xalign(0.0); box_p.append(&l);
                            }
                            dr_a.append(&box_p);
                            if !ssid.is_empty() {
                                let p_row = GtkBox::new(Orientation::Horizontal, 6);
                                let p_lbl = Label::new(Some(if pass.is_empty() { "Open Network (No Password)" } else { "Password: ••••••••" }));
                                p_lbl.set_xalign(0.0); p_lbl.set_hexpand(true); p_row.append(&p_lbl);
                                if !pass.is_empty() {
                                    let rev_b = left_btn(" Reveal", "cc-dev-btn");
                                    let shown = Rc::new(RefCell::new(false));
                                    let (pl, ps, sh) = (p_lbl.clone(), pass.clone(), shown.clone());
                                    rev_b.connect_clicked(move |btn| {
                                        let mut s = sh.borrow_mut(); *s = !*s;
                                        pl.set_text(&if *s { format!("Password: {}", ps) } else { "Password: ••••••••".into() });
                                        if let Some(lb) = btn.child().and_then(|w| w.downcast::<Label>().ok()) { lb.set_text(if *s { " Hide" } else { " Reveal" }); }
                                    });
                                    p_row.append(&rev_b);
                                }
                                dr_a.append(&p_row);
                                let qr_btn = left_btn("  Show Wi-Fi Share QR Code", "cc-dev-btn");
                                let (dr_q, s_q, p_q) = (dr_a.clone(), ssid.clone(), pass.clone());
                                qr_btn.connect_clicked(move |b| {
                                    b.set_visible(false);
                                    let qr = Label::new(Some(&wifi_qr_ascii(&s_q, &p_q)));
                                    qr.add_css_class("cc-qr"); qr.set_halign(Align::Center);
                                    dr_q.append(&qr);
                                });
                                dr_a.append(&qr_btn);
                            }
                        });
                        drawer.append(&add_btn);
                    } else {
                        for line in d2.lines() {
                            let p: Vec<&str> = line.splitn(4, '|').collect();
                            if p.len() == 4 {
                                let mac = p[0].to_string();
                                let conn = p[2] == "1";
                                let b = left_btn(&format!("{}{}{}", if conn { "✓ " } else { "" }, p[1], p[3]), "cc-dev-btn");
                                let dr = drawer.clone();
                                b.connect_clicked(move |_| { spawn_bg("bluetoothctl", &[if conn { "disconnect" } else { "connect" }, &mac]); dr.set_visible(false); });
                                drawer.append(&b);
                            }
                        }
                        let scan = left_btn("  Scan Devices (5s)", "cc-dev-btn");
                        let dr_s = drawer.clone();
                        scan.connect_clicked(move |_| { spawn_bg("bluetoothctl", &["--timeout", "5", "scan", "on"]); dr_s.set_visible(false); });
                        drawer.append(&scan);

                        let add_bt = left_btn("  Additional Settings (Adapter)", "cc-mgr-btn");
                        let (dr_b, hp_b) = (drawer.clone(), hp_m.clone());
                        add_bt.connect_clicked(move |_| {
                            while let Some(c) = dr_b.first_child() { dr_b.remove(&c); }
                            let (alias, mac, disc, pair) = read_bt_adapter();
                            let box_a = GtkBox::new(Orientation::Vertical, 4); box_a.add_css_class("cc-prop-box");
                            for line in [format!("Adapter: {}", alias), format!("MAC: {}", mac), format!("Discoverable: {}", if disc { "Yes" } else { "No" }), format!("Pairable: {}", if pair { "Yes" } else { "No" })] {
                                let l = Label::new(Some(&line)); l.set_xalign(0.0); box_a.append(&l);
                            }
                            dr_b.append(&box_a);
                            let d_tog = left_btn(if disc { " Turn Discoverable Off" } else { " Make Discoverable (3m)" }, "cc-dev-btn");
                            let dr2 = dr_b.clone();
                            d_tog.connect_clicked(move |_| { spawn_bg("bluetoothctl", &["discoverable", if disc { "off" } else { "on" }]); dr2.set_visible(false); });
                            dr_b.append(&d_tog);
                            let mgr = left_btn("Open Full Bluetooth Manager ↗", "cc-mgr-btn");
                            let h2 = hp_b.clone();
                            mgr.connect_clicked(move |_| { spawn_bg("blueman-manager", &[]); h2(); });
                            dr_b.append(&mgr);
                        });
                        drawer.append(&add_bt);
                    }
                    glib::ControlFlow::Break
                });
            }
        };
        if let Some(a) = w_arr { let p = pop.clone(); a.connect_clicked(move |_| p("wifi")); }
        if let Some(a) = b_arr { let p = pop.clone(); a.connect_clicked(move |_| p("bt")); }

        let sliders = GtkBox::new(Orientation::Vertical, 10); sliders.add_css_class("cc-slider-card");
        let make_sq_btn = |icon_name: &str| -> (Button, GtkImage) {
            let b = Button::new(); b.set_has_frame(false); b.add_css_class("cc-mute-btn");
            b.set_size_request(32, 32); b.set_valign(Align::Center); b.set_halign(Align::Center);
            let img = GtkImage::from_icon_name(icon_name);
            img.set_pixel_size(16); img.set_halign(Align::Center); img.set_valign(Align::Center);
            b.set_child(Some(&img)); (b, img)
        };

        let v_row = GtkBox::new(Orientation::Horizontal, 10);
        let (v_mute, v_m_lbl) = make_sq_btn("audio-volume-high-symbolic");
        let v_s = Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 2.0); v_s.set_hexpand(true);
        v_s.connect_value_changed(|s| spawn_bg("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{}%", s.value() as i32)]));
        let (vm_c, vm_l) = (v_mute.clone(), v_m_lbl.clone());
        v_mute.connect_clicked(move |_| {
            spawn_bg("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]);
            let m = !vm_c.has_css_class("muted");
            if m { vm_c.add_css_class("muted"); vm_l.set_icon_name(Some("audio-volume-muted-symbolic")); }
            else { vm_c.remove_css_class("muted"); vm_l.set_icon_name(Some("audio-volume-high-symbolic")); }
        });
        v_row.append(&v_mute); v_row.append(&v_s); sliders.append(&v_row);

        let m_row = GtkBox::new(Orientation::Horizontal, 10);
        let (m_mute, m_m_lbl) = make_sq_btn("audio-input-microphone-symbolic");
        let m_s = Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 2.0); m_s.set_hexpand(true);
        m_s.connect_value_changed(|s| spawn_bg("wpctl", &["set-volume", "@DEFAULT_AUDIO_SOURCE@", &format!("{}%", s.value() as i32)]));
        let (mm_c, mm_l) = (m_mute.clone(), m_m_lbl.clone());
        m_mute.connect_clicked(move |_| {
            spawn_bg("wpctl", &["set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"]);
            let m = !mm_c.has_css_class("muted");
            if m { mm_c.add_css_class("muted"); mm_l.set_icon_name(Some("microphone-sensitivity-muted-symbolic")); }
            else { mm_c.remove_css_class("muted"); mm_l.set_icon_name(Some("audio-input-microphone-symbolic")); }
        });
        m_row.append(&m_mute); m_row.append(&m_s); sliders.append(&m_row);
        let b_row = GtkBox::new(Orientation::Horizontal, 10);
        let b_ico = Button::new(); b_ico.set_has_frame(false); b_ico.add_css_class("cc-mute-btn");
        b_ico.set_size_request(32, 32); b_ico.set_valign(Align::Center); b_ico.set_halign(Align::Center); b_ico.set_can_target(false);
        let b_img = GtkImage::from_icon_name("display-brightness-symbolic"); b_img.set_pixel_size(16);
        b_ico.set_child(Some(&b_img));
        let b_s = Scale::with_range(Orientation::Horizontal, 5.0, 100.0, 2.0); b_s.set_hexpand(true);
        b_s.connect_value_changed(|s| spawn_bg("brightnessctl", &["s", &format!("{}%", s.value() as i32)]));
        b_row.append(&b_ico); b_row.append(&b_s); sliders.append(&b_row);
        body.append(&sliders);

        let n_card = GtkBox::new(Orientation::Vertical, 8); n_card.add_css_class("cc-notif-card");
        let n_top = GtkBox::new(Orientation::Horizontal, 6);
        let n_hdr = Label::new(Some("Notifications")); n_hdr.add_css_class("cc-header"); n_hdr.set_xalign(0.0); n_hdr.set_hexpand(true);
        let clr_btn = Button::with_label("Clear All"); clr_btn.add_css_class("cc-clear-btn");
        n_top.append(&n_hdr); n_top.append(&clr_btn); n_card.append(&n_top);

        let n_list = GtkBox::new(Orientation::Vertical, 6);
        n_card.append(&n_list); body.append(&n_card);
        let nl_c = n_list.clone();
        clr_btn.connect_clicked(move |_| {
            let home = std::env::var("HOME").unwrap_or_default();
            let _ = fs::write(format!("{}/.cache/cc.notif_min_id", home), max_notif_id().to_string());
            spawn_bg("makoctl", &["dismiss", "-a"]);
            while let Some(c) = nl_c.first_child() { nl_c.remove(&c); }
            let empty = Label::new(Some("All caught up")); empty.set_xalign(0.0); nl_c.append(&empty);
        });

        let bot = GtkBox::builder().orientation(Orientation::Vertical).spacing(6).build();
        let row1 = GtkBox::builder().orientation(Orientation::Horizontal).spacing(8).homogeneous(true).build();
        let row2 = GtkBox::builder().orientation(Orientation::Horizontal).spacing(8).homogeneous(true).build();
        let actions1: [(&str, &str, &str, &[&str]); 3] = [
            ("camera-photo-symbolic", "Shot", "bash", &["-c", "sleep 0.2 && ~/.local/bin/screenshot-edit"]),
            ("utilities-system-monitor-symbolic", "Boost", "bash", &["-c", "~/.local/bin/niri-memboost"]),
            ("system-lock-screen-symbolic", "Lock", "swaylock", &[]),
        ];
        let actions2: [(&str, &str, &str, &[&str]); 2] = [
            ("system-reboot-symbolic", "Reboot", "loginctl", &["reboot"]),
            ("system-shutdown-symbolic", "Off", "loginctl", &["poweroff"]),
        ];
        for (ico, lbl, prog, args) in actions1 {
            let b = make_action_btn(ico, lbl);
            let hp = hide_panel.clone();
            b.connect_clicked(move |_| { spawn_bg(prog, args); hp(); });
            row1.append(&b);
        }
        for (ico, lbl, prog, args) in actions2 {
            let b = make_action_btn(ico, lbl);
            let hp = hide_panel.clone();
            b.connect_clicked(move |_| { spawn_bg(prog, args); hp(); });
            row2.append(&b);
        }
        bot.append(&row1); bot.append(&row2); root.append(&bot);

        win.set_child(Some(&root)); win.present(); animate_slide(&win, true);

        let refresh = {
            let (wb, wl, bb, bl, db, dl, nb, nl, vs, vm, vml, ms, mm, mml, bs, bat_l, vpn_l, rec_l, n_l) = (
                w_box.clone(), w_lbl.clone(), b_box.clone(), b_lbl.clone(),
                d_box.clone(), d_lbl.clone(), n_box.clone(), n_lbl.clone(),
                v_s.clone(), v_mute.clone(), v_m_lbl.clone(), m_s.clone(), m_mute.clone(), m_m_lbl.clone(), b_s.clone(),
                bat_lbl.clone(), vpn_lbl.clone(), rec_lbl.clone(), n_list.clone()
            );
            move || {
                let (tx, rx) = mpsc::channel();
                thread::spawn(move || {
                    let wifi_on = run_out("nmcli", &["radio", "wifi"]) == "enabled";
                    let ssid = run_out("nmcli", &["-t", "-f", "ACTIVE,SSID", "dev", "wifi"]).lines().find_map(|l| l.strip_prefix("yes:")).unwrap_or("Wi-Fi").to_string();
                    let bt_on = run_out("bluetoothctl", &["show"]).to_uppercase().contains("POWERED: YES");
                    let dnd_on = run_out("makoctl", &["mode"]).contains("do-not-disturb");
                    let nl_on = !run_out("pgrep", &["-x", "gammastep"]).is_empty();
                    let v_out = run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]);
                    let v_muted = v_out.contains("[MUTED]");
                    let vol = v_out.split_whitespace().nth(1).and_then(|s| s.parse::<f64>().ok()).map(|v| v * 100.0).unwrap_or(50.0);
                    let m_out = run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SOURCE@"]);
                    let m_muted = m_out.contains("[MUTED]");
                    let mic = m_out.split_whitespace().nth(1).and_then(|s| s.parse::<f64>().ok()).map(|v| v * 100.0).unwrap_or(65.0);
                    let cur_b = run_out("brightnessctl", &["g"]).parse::<f64>().unwrap_or(80.0);
                    let max_b = run_out("brightnessctl", &["m"]).parse::<f64>().unwrap_or(100.0).max(1.0);
                    let _ = tx.send((wifi_on, ssid, bt_on, dnd_on, nl_on, vol, v_muted, mic, m_muted, (cur_b * 100.0 / max_b).clamp(5.0, 100.0), read_battery(), check_vpn(), check_rec(), read_notifs()));
                });
                let (wb, wl, bb, bl, db, dl, nb, nl, vs, vm, vml, ms, mm, mml, bs, bat_l, vpn_l, rec_l, n_l) = (
                    wb.clone(), wl.clone(), bb.clone(), bl.clone(), db.clone(), dl.clone(), nb.clone(), nl.clone(),
                    vs.clone(), vm.clone(), vml.clone(), ms.clone(), mm.clone(), mml.clone(), bs.clone(), bat_l.clone(), vpn_l.clone(), rec_l.clone(), n_l.clone()
                );
                glib::timeout_add_local(Duration::from_millis(20), move || {
                    if let Ok((wifi_on, ssid, bt_on, dnd_on, nl_on, vol, v_muted, mic, m_muted, br, bat, vpn, rec, notifs)) = rx.try_recv() {
                        set_tile(&wb, &wl, wifi_on, if wifi_on { &ssid } else { "Wi-Fi Off" });
                        set_tile(&bb, &bl, bt_on, if bt_on { "Bluetooth" } else { "BT Off" });
                        set_tile(&db, &dl, dnd_on, if dnd_on { "DND On" } else { "DND Off" });
                        set_tile(&nb, &nl, nl_on, if nl_on { "Night Light On" } else { "Night Light" });
                        vs.set_value(vol);
                        if v_muted { vm.add_css_class("muted"); vml.set_icon_name(Some("audio-volume-muted-symbolic")); } else { vm.remove_css_class("muted"); vml.set_icon_name(Some("audio-volume-high-symbolic")); }
                        ms.set_value(mic);
                        if m_muted { mm.add_css_class("muted"); mml.set_icon_name(Some("microphone-sensitivity-muted-symbolic")); } else { mm.remove_css_class("muted"); mml.set_icon_name(Some("audio-input-microphone-symbolic")); }
                        bs.set_value(br);
                        rec_l.set_visible(rec); vpn_l.set_visible(vpn);
                        if bat.is_empty() { bat_l.set_visible(false); } else { bat_l.set_text(&bat); bat_l.set_visible(true); }
                        while let Some(c) = n_l.first_child() { n_l.remove(&c); }
                        if notifs.is_empty() {
                            let empty = Label::new(Some("All caught up")); empty.set_xalign(0.0); n_l.append(&empty);
                        } else {
                            for (_id, app_n, sum, body) in notifs {
                                let row = GtkBox::new(Orientation::Vertical, 2); row.add_css_class("cc-notif-item");
                                let l_app = Label::new(Some(&app_n)); l_app.add_css_class("cc-notif-app"); l_app.set_xalign(0.0);
                                let txt = if body.is_empty() { sum } else { format!("{} — {}", sum, body) };
                                let l1 = Label::new(Some(&txt)); l1.set_xalign(0.0); l1.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                                row.append(&l_app); row.append(&l1); n_l.append(&row);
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
            glib::timeout_add_local(Duration::from_millis(25), move || {
                while rx_s.try_recv().is_ok() {
                    if win.is_visible() { hide_panel(); }
                    else if last_hide.borrow().elapsed() > Duration::from_millis(220) {
                        apply_live_css(&display); win.present(); animate_slide(&win, true); refresh();
                    }
                }
                glib::ControlFlow::Continue
            });
        }
    });
    app.run();
}
