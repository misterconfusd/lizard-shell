use gtk4::gdk::Display;
use gtk4::gio::{self, ApplicationFlags, BusType};
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CssProvider, EventControllerMotion,
    GestureClick, GestureDrag, Image as GtkImage, Label, Orientation, Revealer,
    RevealerTransitionType, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    fs,
    path::Path,
    process::{Command, Stdio},
    rc::Rc,
    sync::mpsc,
    time::{Duration, Instant},
};

const INTROSPECTION_XML: &str = r#"
<node>
  <interface name="org.freedesktop.Notifications">
    <method name="GetServerInformation">
      <arg type="s" name="name" direction="out"/>
      <arg type="s" name="vendor" direction="out"/>
      <arg type="s" name="version" direction="out"/>
      <arg type="s" name="spec_version" direction="out"/>
    </method>
    <method name="GetCapabilities">
      <arg type="as" name="capabilities" direction="out"/>
    </method>
    <method name="Notify">
      <arg type="s" name="app_name" direction="in"/>
      <arg type="u" name="replaces_id" direction="in"/>
      <arg type="s" name="app_icon" direction="in"/>
      <arg type="s" name="summary" direction="in"/>
      <arg type="s" name="body" direction="in"/>
      <arg type="as" name="actions" direction="in"/>
      <arg type="a{sv}" name="hints" direction="in"/>
      <arg type="i" name="expire_timeout" direction="in"/>
      <arg type="u" name="id" direction="out"/>
    </method>
    <method name="CloseNotification">
      <arg type="u" name="id" direction="in"/>
    </method>
    <signal name="NotificationClosed">
      <arg type="u" name="id"/>
      <arg type="u" name="reason"/>
    </signal>
    <signal name="ActionInvoked">
      <arg type="u" name="id"/>
      <arg type="s" name="action_key"/>
    </signal>
  </interface>
</node>
"#;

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
window.di-win, window.di-win.background { background: transparent; border: none; box-shadow: none; }
.di-island {
    border-radius: 24px;
    padding: 9px 14px;
    margin-left: 6px;
    margin-right: 6px;
    margin-bottom: 6px;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.42);
}
.di-island.expanded { border-radius: 20px; padding: 9px 14px; }
.di-app-badge { font-size: 9; font-weight: 700; opacity: 0.70; }
.di-summary { font-size: 9; font-weight: 700; }
.di-body { font-size: 9; opacity: 0.88; margin-top: 8px; }
.di-count-pill { font-size: 9; font-weight: 800; padding: 2px 7px; border-radius: 999px; }
button.di-circle-btn, button.di-circle-btn:focus, button.di-circle-btn:active {
    min-width: 26px; max-width: 26px; min-height: 26px; max-height: 26px;
    border-radius: 999px; padding: 0; margin: 0;
    border: none; outline: none; box-shadow: none; background-image: none;
}
button.di-circle-btn image { -gtk-icon-style: symbolic; }
button.di-close-danger:hover { background-color: #f38ba8; color: #11111b; }
button.di-act-btn {
    border-radius: 999px; padding: 4px 11px; margin-top: 8px; margin-right: 6px;
    font-size: 9; font-weight: 700; border: none; outline: none; box-shadow: none;
}
";
#[derive(Clone, Debug)]
struct NotifItem {
    id: u32,
    app_name: String,
    app_icon: String,
    summary: String,
    body: String,
    actions: Vec<(String, String)>,
    timeout_ms: u64,
    urgency: u8,
}

enum DaemonCmd {
    Show(NotifItem),
    Close(u32),
}

fn cache_dir() -> String {
    let dir = format!("{}/.cache", std::env::var("HOME").unwrap_or_default());
    let _ = fs::create_dir_all(&dir);
    dir
}

fn history_file() -> String { format!("{}/lizard-notify-history.txt", cache_dir()) }
fn dnd_file() -> String { format!("{}/lizard-notify-dnd", cache_dir()) }
fn is_dnd() -> bool { Path::new(&dnd_file()).exists() }

fn animate_island_slide(island: &GtkBox, show: bool, gen_cell: &Rc<Cell<u64>>, on_done: Option<Rc<dyn Fn()>>) {
    let gen = gen_cell.get().wrapping_add(1);
    gen_cell.set(gen);
    let is_bottom = island.valign() == Align::End;
    let start_m = if is_bottom {
        if show { -68 } else { island.margin_bottom() }
    } else if show { -68 } else { island.margin_top() };
    let target_m = if show { 6 } else { -68 };
    let start_op = if show { 0.0 } else { island.opacity() };
    let target_op = if show { 1.0 } else { 0.0 };
    if show {
        island.set_margin_top(start_m);
        island.set_opacity(0.0);
    }
    let t0 = Instant::now();
    let dur_ms = if show { 230.0 } else { 200.0 };
    let isl = island.clone();
    let gc = gen_cell.clone();
    glib::timeout_add_local(Duration::from_millis(8), move || {
        if gc.get() != gen { return glib::ControlFlow::Break; }
        let p = (t0.elapsed().as_secs_f64() * 1000.0 / dur_ms).clamp(0.0, 1.0);
        let ease = if show { 1.0 - (1.0 - p).powi(3) } else { p * p };
        let cur_m = (start_m as f64 + (target_m - start_m) as f64 * ease).round() as i32;
        let cur_op = start_op + (target_op - start_op) * ease;
        if is_bottom { isl.set_margin_top(0); isl.set_margin_bottom(8); } else { isl.set_margin_top(cur_m); }
        isl.set_opacity(cur_op);
        if p >= 1.0 {
            if is_bottom { isl.set_margin_top(0); isl.set_margin_bottom(8); } else { isl.set_margin_top(target_m); }
            isl.set_opacity(target_op);
            if let Some(ref cb) = on_done { cb(); }
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

fn append_history(item: &NotifItem) {
    let path = history_file();
    let mut lines: Vec<String> = fs::read_to_string(&path).unwrap_or_default().lines().map(|l| l.to_string()).collect();
    let clean_app = item.app_name.replace('|', " ").replace('\n', " ");
    let clean_ico = item.app_icon.replace('|', " ").replace('\n', " ");
    let clean_sum = item.summary.replace('|', " ").replace('\n', " ");
    let clean_body = item.body.replace('|', " ").replace('\n', " ");
    let entry = format!("{}|{}|{}|{}|{}", item.id, clean_app, clean_ico, clean_sum, clean_body);
    lines.insert(0, entry);
    lines.truncate(40);
    let _ = fs::write(&path, lines.join("\n") + "\n");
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

fn read_theme() -> (String, String, String, String, u32, u64) {
    let home = std::env::var("HOME").unwrap_or_default();
    let (mut bg, mut surf, mut fg, mut acc) = ("#11111b".into(), "#1e1e2e".into(), "#f4f6fb".into(), "#cba6f7".into());
    let (mut pos, mut timeout) = (0u32, 3200u64);
    if let Ok(txt) = fs::read_to_string(format!("{}/.config/lizard-shell/colors.css", home)) {
        for line in txt.lines() {
            let p: Vec<&str> = line.trim().trim_end_matches(';').split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                let v = p[2].to_string();
                match p[1] {
                    "base" | "bg" => bg = v,
                    "surface" | "surface-hi" => surf = v,
                    "text" => fg = v,
                    "mauve" | "blue" => acc = v,
                    _ => {}
                }
            }
        }
    }
    if let Ok(txt) = fs::read_to_string(format!("{}/.cache/layout-tuner.conf", home)) {
        for line in txt.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if let Ok(n) = v.trim().parse::<i32>() {
                    match k.trim() {
                        "mako_pos" => pos = n as u32,
                        "mako_timeout" => timeout = (n.max(1200)) as u64,
                        _ => {}
                    }
                }
            }
        }
    }
    (apply_hex_alpha(&bg, "lizard-notify"), "rgba(255, 255, 255, 0.055)".to_string(), fg, acc, pos, timeout)
}
fn read_pop_geo() -> (i32, i32) {
    let home = std::env::var("HOME").unwrap_or_default();
    let (mut r, mut bw) = (16, 2);
    if let Ok(txt) = fs::read_to_string(format!("{}/.cache/layout-tuner.conf", home)) {
        for l in txt.lines() {
            if let Some((k, v)) = l.split_once('=') {
                if let Ok(n) = v.trim().parse::<i32>() {
                    match k.trim() { "pop_r" => r = n, "pop_bw" => bw = n, _ => {} }
                }
            }
        }
    }
    (r, bw)
}

fn apply_live_css(prov: &CssProvider, bg: &str, surf: &str, fg: &str, acc: &str, urgency: u8) {
    let border_col = if urgency == 2 { "#f38ba8" } else { acc };
    let (pop_r, pop_bw) = read_pop_geo();
    let css = format!(
        ".di-island {{ background-color: {bg}; color: {fg}; border: {pop_bw}px solid {border_col}; border-radius: {pop_r}px; }}
         .di-count-pill {{ background-color: {surf}; color: {acc}; }}
         button.di-circle-btn {{ background-color: {surf}; color: {fg}; }}
         button.di-circle-btn:hover {{ background-color: {acc}; color: {bg}; }}
         button.di-act-btn {{ background-color: {surf}; color: {fg}; }}
         button.di-act-btn:hover {{ background-color: {acc}; color: {bg}; }}",
        bg = bg, surf = surf, fg = fg, acc = acc, border_col = border_col, pop_r = pop_r, pop_bw = pop_bw,
    );
    prov.load_from_data(&css);
}

fn hex_rgb(hx: &str) -> (f64, f64, f64) {
    let h = hx.trim_start_matches('#');
    if h.len() >= 6 {
        let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(203) as f64 / 255.0;
        let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(166) as f64 / 255.0;
        let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(247) as f64 / 255.0;
        return (r, g, b);
    }
    (0.8, 0.65, 0.97)
}

fn resolve_icon(icon_hint: &str, app_name: &str) -> GtkImage {
    let img = if !icon_hint.is_empty() && icon_hint.starts_with('/') && Path::new(icon_hint).exists() {
        GtkImage::from_file(icon_hint)
    } else if let Some(disp) = Display::default() {
        let theme = gtk4::IconTheme::for_display(&disp);
        let lower = app_name.to_lowercase();
        if !icon_hint.is_empty() && theme.has_icon(icon_hint) { GtkImage::from_icon_name(icon_hint) }
        else if !lower.is_empty() && theme.has_icon(&lower) { GtkImage::from_icon_name(&lower) }
        else { GtkImage::from_icon_name("preferences-system-notifications-symbolic") }
    } else {
        GtkImage::from_icon_name("preferences-system-notifications-symbolic")
    };
    img.set_pixel_size(22);
    img
}

fn handle_cli_args() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() { return false; }
    match args[0].as_str() {
        "history" => { if let Ok(txt) = fs::read_to_string(history_file()) { print!("{}", txt); } true }
        "dismiss" => {
            let _ = fs::remove_file(history_file());
            let _ = Command::new("gdbus").args(["call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.CloseNotification", "0"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            true
        }
        "mode" => {
            if args.len() >= 3 && args[2] == "do-not-disturb" {
                if args[1] == "-a" { let _ = fs::write(dnd_file(), "1"); } else if args[1] == "-r" { let _ = fs::remove_file(dnd_file()); }
            } else { println!("{}", if is_dnd() { "do-not-disturb" } else { "default" }); }
            true
        }
        "reload" => true,
        _ => false,
    }
}

fn ensure_session_dbus() {
    if std::env::var("DBUS_SESSION_BUS_ADDRESS").map(|v| !v.is_empty()).unwrap_or(false) { return; }
    let uid = unsafe { libc::getuid() };
    let run_bus = format!("/run/user/{}/bus", uid);
    if std::path::Path::new(&run_bus).exists() {
        std::env::set_var("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", run_bus));
        return;
    }
    let addr_file = format!("/tmp/lizard-dbus-{}.addr", uid);
    if let Ok(saved) = std::fs::read_to_string(&addr_file) {
        let addr = saved.trim();
        if !addr.is_empty() {
            if let Some(p) = addr.strip_prefix("unix:path=") {
                if std::path::Path::new(p).exists() {
                    std::env::set_var("DBUS_SESSION_BUS_ADDRESS", addr);
                    return;
                }
            }
        }
    }
    if let Ok(out) = std::process::Command::new("dbus-daemon").args(["--session", "--fork", "--print-address"]).output() {
        if out.status.success() {
            let addr = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !addr.is_empty() {
                let _ = std::fs::write(&addr_file, &addr);
                std::env::set_var("DBUS_SESSION_BUS_ADDRESS", addr);
            }
        }
    }
}

fn start_dbus_server(tx: mpsc::Sender<DaemonCmd>) -> Option<gio::DBusConnection> {
    ensure_session_dbus();
    let conn = gio::bus_get_sync(BusType::Session, gio::Cancellable::NONE).ok()?;
    let node = gio::DBusNodeInfo::for_xml(INTROSPECTION_XML).ok()?;
    let iface_info = node.lookup_interface("org.freedesktop.Notifications")?;
    let next_id = Rc::new(Cell::new(1u32));
    let _reg_id = conn
        .register_object("/org/freedesktop/Notifications", &iface_info)
        .method_call(move |_conn, _sender, _path, _iface, method, params, invocation| {
            match method {
                "GetServerInformation" => {
                    let reply = glib::Variant::tuple_from_iter(["lizard-notify".to_variant(), "lizard-shell".to_variant(), "0.3.0".to_variant(), "1.2".to_variant()]);
                    invocation.return_value(Some(&reply));
                }
                "GetCapabilities" => {
                    let caps: Vec<&str> = vec!["body", "body-markup", "actions", "icon-static"];
                    invocation.return_value(Some(&glib::Variant::tuple_from_iter([caps.to_variant()])));
                }
                "Notify" => {
                    let app_name: String = params.child_value(0).get().unwrap_or_default();
                    let replaces_id: u32 = params.child_value(1).get().unwrap_or(0);
                    let app_icon: String = params.child_value(2).get().unwrap_or_default();
                    let summary: String = params.child_value(3).get().unwrap_or_default();
                    let body: String = params.child_value(4).get().unwrap_or_default();
                    let raw_actions: Vec<String> = params.child_value(5).get().unwrap_or_default();
                    let hints_var = params.child_value(6);
                    let expire_timeout: i32 = params.child_value(7).get().unwrap_or(-1);
                    let id = if replaces_id > 0 { replaces_id } else { let c = next_id.get(); next_id.set(c.wrapping_add(1).max(1)); c };
                    let urgency = hints_var.get::<glib::VariantDict>().and_then(|d| d.lookup_value("urgency", Some(glib::VariantTy::BYTE))).and_then(|u| u.get::<u8>()).unwrap_or(1);
                    let mut actions = Vec::new();
                    let mut it = raw_actions.into_iter();
                    while let (Some(k), Some(l)) = (it.next(), it.next()) { if !k.is_empty() && !l.is_empty() { actions.push((k, l)); } }
                    let (_, _, _, _, _, default_to) = read_theme();
                    let timeout_ms = if expire_timeout > 0 { expire_timeout as u64 } else if expire_timeout == 0 { 0 } else { default_to };
                    let item = NotifItem { id, app_name, app_icon, summary, body, actions, timeout_ms, urgency };
                    append_history(&item);
                    if !is_dnd() || urgency == 2 { let _ = tx.send(DaemonCmd::Show(item)); }
                    invocation.return_value(Some(&glib::Variant::tuple_from_iter([id.to_variant()])));
                }
                "CloseNotification" => {
                    let _ = tx.send(DaemonCmd::Close(params.child_value(0).get().unwrap_or(0)));
                    invocation.return_value(None);
                }
                _ => invocation.return_value(None),
            }
        })
        .build().ok()?;
    let _owner = gio::bus_own_name_on_connection(&conn, "org.freedesktop.Notifications", gio::BusNameOwnerFlags::REPLACE | gio::BusNameOwnerFlags::ALLOW_REPLACEMENT, |_, _| {}, |_, _| {});
    Some(conn)
}
fn apply_island_pos(island: &gtk4::Box, win: &Window, pos: u32) {
    island.set_margin_start(0);
    island.set_margin_end(0);
    island.set_margin_top(0);
    island.set_margin_bottom(0);
    match pos {
        1 => {
            LayerShell::set_anchor(win, Edge::Top, true);
            LayerShell::set_anchor(win, Edge::Right, true);
            LayerShell::set_anchor(win, Edge::Bottom, false);
            LayerShell::set_anchor(win, Edge::Left, false);
            LayerShell::set_margin(win, Edge::Top, 6);
            LayerShell::set_margin(win, Edge::Right, 6);
            LayerShell::set_margin(win, Edge::Bottom, 0);
            LayerShell::set_margin(win, Edge::Left, 6);
            island.set_halign(Align::End);
            island.set_valign(Align::Start);
        }
        2 => {
            LayerShell::set_anchor(win, Edge::Top, false);
            LayerShell::set_anchor(win, Edge::Right, true);
            LayerShell::set_anchor(win, Edge::Bottom, true);
            LayerShell::set_anchor(win, Edge::Left, false);
            LayerShell::set_margin(win, Edge::Top, 0);
            LayerShell::set_margin(win, Edge::Right, 6);
            LayerShell::set_margin(win, Edge::Bottom, 8);
            LayerShell::set_margin(win, Edge::Left, 6);
            island.set_halign(Align::End);
            island.set_valign(Align::End);
        }
        3 => {
            LayerShell::set_anchor(win, Edge::Top, false);
            LayerShell::set_anchor(win, Edge::Right, false);
            LayerShell::set_anchor(win, Edge::Bottom, true);
            LayerShell::set_anchor(win, Edge::Left, false);
            LayerShell::set_margin(win, Edge::Top, 0);
            LayerShell::set_margin(win, Edge::Right, 6);
            LayerShell::set_margin(win, Edge::Bottom, 8);
            LayerShell::set_margin(win, Edge::Left, 6);
            island.set_halign(Align::Center);
            island.set_valign(Align::End);
        }
        4 => {
            LayerShell::set_anchor(win, Edge::Top, true);
            LayerShell::set_anchor(win, Edge::Right, false);
            LayerShell::set_anchor(win, Edge::Bottom, false);
            LayerShell::set_anchor(win, Edge::Left, true);
            LayerShell::set_margin(win, Edge::Top, 6);
            LayerShell::set_margin(win, Edge::Right, 6);
            LayerShell::set_margin(win, Edge::Bottom, 0);
            LayerShell::set_margin(win, Edge::Left, 6);
            island.set_halign(Align::Start);
            island.set_valign(Align::Start);
        }
        5 => {
            LayerShell::set_anchor(win, Edge::Top, false);
            LayerShell::set_anchor(win, Edge::Right, false);
            LayerShell::set_anchor(win, Edge::Bottom, true);
            LayerShell::set_anchor(win, Edge::Left, true);
            LayerShell::set_margin(win, Edge::Top, 0);
            LayerShell::set_margin(win, Edge::Right, 6);
            LayerShell::set_margin(win, Edge::Bottom, 8);
            LayerShell::set_margin(win, Edge::Left, 6);
            island.set_halign(Align::Start);
            island.set_valign(Align::End);
        }
        _ => {
            LayerShell::set_anchor(win, Edge::Top, true);
            LayerShell::set_anchor(win, Edge::Right, false);
            LayerShell::set_anchor(win, Edge::Bottom, false);
            LayerShell::set_anchor(win, Edge::Left, false);
            LayerShell::set_margin(win, Edge::Top, 6);
            LayerShell::set_margin(win, Edge::Right, 6);
            LayerShell::set_margin(win, Edge::Bottom, 0);
            LayerShell::set_margin(win, Edge::Left, 6);
            island.set_halign(Align::Center);
            island.set_valign(Align::Start);
        }
    }
}

fn main() {
    unsafe {
        libc::signal(libc::SIGCHLD, libc::SIG_IGN);
    }

    if handle_cli_args() { return; }
    let app = Application::builder().application_id("local.niri.notify").flags(ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(|app| {
        let display = Display::default().expect("No display");
        let static_prov = CssProvider::new(); static_prov.load_from_data(STATIC_CSS);
        gtk4::style_context_add_provider_for_display(&display, &static_prov, gtk4::STYLE_PROVIDER_PRIORITY_USER);
        let dyn_prov = CssProvider::new();
        let (bg, surf, fg, acc, _pos, _) = read_theme();
        apply_live_css(&dyn_prov, &bg, &surf, &fg, &acc, 1);
        gtk4::style_context_add_provider_for_display(&display, &dyn_prov, gtk4::STYLE_PROVIDER_PRIORITY_USER + 1);

        let win = Window::builder().application(app).title("Dynamic Island").resizable(false).decorated(false).build();
        win.add_css_class("di-win");
        win.init_layer_shell();
        win.set_layer(Layer::Overlay);
        win.set_namespace("niri-dynamic-island");
        win.set_keyboard_mode(KeyboardMode::None);
        win.set_anchor(Edge::Top, true);
        win.set_anchor(Edge::Bottom, true);
        win.set_anchor(Edge::Left, true);
        win.set_anchor(Edge::Right, true);
        win.set_exclusive_zone(-1);
        LayerShell::set_anchor(&win, Edge::Top, true);
        LayerShell::set_anchor(&win, Edge::Bottom, true);
        LayerShell::set_anchor(&win, Edge::Left, true);
        LayerShell::set_anchor(&win, Edge::Right, true);

        let island = GtkBox::new(Orientation::Vertical, 0);
        island.add_css_class("di-island");
        let mako_pos: u32 = std::env::var("HOME")
            .ok()
            .and_then(|h| std::fs::read_to_string(format!("{h}/.cache/layout-tuner.conf")).ok())
            .and_then(|s| {
                s.lines().find_map(|l| {
                    l.strip_prefix("mako_pos=")
                        .and_then(|v| v.trim().parse::<u32>().ok())
                })
            })
            .unwrap_or(0);
        apply_island_pos(&island, &win, mako_pos);
        island.set_size_request(352, -1);

        let top_row = GtkBox::new(Orientation::Horizontal, 10);
        top_row.set_valign(Align::Center); top_row.set_halign(Align::Fill); top_row.set_hexpand(true);
        let icon_holder = GtkBox::new(Orientation::Horizontal, 0);
        top_row.append(&icon_holder);

        let text_col = GtkBox::new(Orientation::Vertical, 1);
        text_col.set_hexpand(true); text_col.set_valign(Align::Center);
        let app_lbl = Label::new(Some("System")); app_lbl.add_css_class("di-app-badge"); app_lbl.set_halign(Align::Center);
        let sum_lbl = Label::new(Some("Notification")); sum_lbl.add_css_class("di-summary"); sum_lbl.set_halign(Align::Center);
        sum_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End); sum_lbl.set_max_width_chars(24);
        text_col.append(&app_lbl); text_col.append(&sum_lbl);
        top_row.append(&text_col);

        let stack_badge = Label::new(Some("+1")); stack_badge.add_css_class("di-count-pill"); stack_badge.set_visible(false);
        top_row.append(&stack_badge);
        let ring_overlay = gtk4::Overlay::new();
        let ring_area = gtk4::DrawingArea::new();
        ring_area.set_content_width(30); ring_area.set_content_height(30);
        ring_overlay.set_child(Some(&ring_area));

        let btn_close = Button::new(); btn_close.add_css_class("di-circle-btn"); btn_close.add_css_class("di-close-danger");
        btn_close.set_can_focus(false); btn_close.set_halign(Align::Center); btn_close.set_valign(Align::Center);
        let c_ico = GtkImage::from_icon_name("window-close-symbolic"); c_ico.set_pixel_size(12);
        btn_close.set_child(Some(&c_ico));
        ring_overlay.add_overlay(&btn_close);
        top_row.append(&ring_overlay);
        island.append(&top_row);

        let expand_rev = Revealer::builder().transition_type(RevealerTransitionType::SlideDown).transition_duration(220).reveal_child(false).build();
        let expand_box = GtkBox::new(Orientation::Vertical, 4); expand_box.set_halign(Align::Fill); expand_box.set_hexpand(true);
        let body_lbl = Label::new(Some("")); body_lbl.add_css_class("di-body"); body_lbl.set_halign(Align::Fill); body_lbl.set_hexpand(true);
        body_lbl.set_justify(gtk4::Justification::Center); body_lbl.set_wrap(true); body_lbl.set_max_width_chars(34); body_lbl.set_size_request(316, -1);
        expand_box.append(&body_lbl);
        let actions_row = GtkBox::new(Orientation::Horizontal, 4); actions_row.set_halign(Align::Center);
        expand_box.append(&actions_row);
        expand_rev.set_child(Some(&expand_box));
        island.append(&expand_rev);

        let frame = GtkBox::new(Orientation::Vertical, 0);
        frame.set_hexpand(true);
        frame.set_vexpand(true);
        frame.set_halign(Align::Fill);
        frame.set_valign(Align::Fill);
        island.set_size_request(352, -1);
        apply_island_pos(&island, &win, mako_pos);
        frame.append(&island);
        {
            let isl_poll = island.clone();
            let win_poll = win.clone();
            let last_pos = std::rc::Rc::new(std::cell::Cell::new(mako_pos));
            glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
                let cur = std::env::var("HOME")
                    .ok()
                    .and_then(|h| std::fs::read_to_string(format!("{h}/.cache/layout-tuner.conf")).ok())
                    .and_then(|s| s.lines().find_map(|l| l.strip_prefix("mako_pos=").and_then(|v| v.trim().parse::<u32>().ok())))
                    .unwrap_or(0);
                if cur != last_pos.get() {
                    last_pos.set(cur);
                    apply_island_pos(&isl_poll, &win_poll, cur);
                }
                glib::ControlFlow::Continue
            });
        }
        win.set_child(Some(&frame));
        win.set_visible(false);

        let (tx, rx) = mpsc::channel::<DaemonCmd>();
        let dbus_conn = start_dbus_server(tx);

        let queue: Rc<RefCell<VecDeque<NotifItem>>> = Rc::new(RefCell::new(VecDeque::new()));
        let current_item: Rc<RefCell<Option<NotifItem>>> = Rc::new(RefCell::new(None));
        let hovered = Rc::new(Cell::new(false));
        let shown_at = Rc::new(RefCell::new(Instant::now()));
        let paused_elapsed = Rc::new(Cell::new(0u64));
        let ring_frac = Rc::new(Cell::new(1.0f64));
        let ring_col = Rc::new(RefCell::new(acc.clone()));
        let anim_gen = Rc::new(Cell::new(0u64));
        {
            let rf = ring_frac.clone(); let rc = ring_col.clone();
            ring_area.set_draw_func(move |_area, cr, w, h| {
                let (cx, cy, r) = (w as f64 / 2.0, h as f64 / 2.0, (w.min(h) as f64 / 2.0) - 2.0);
                let (rr, gg, bb) = hex_rgb(&rc.borrow());
                cr.set_line_width(2.0);
                cr.set_source_rgba(rr, gg, bb, 0.22);
                cr.arc(cx, cy, r, 0.0, std::f64::consts::TAU);
                let _ = cr.stroke();
                let frac = rf.get().clamp(0.0, 1.0);
                if frac > 0.01 {
                    cr.set_source_rgba(rr, gg, bb, 0.95);
                    let start = -std::f64::consts::FRAC_PI_2;
                    cr.arc(cx, cy, r, start, start + frac * std::f64::consts::TAU);
                    let _ = cr.stroke();
                }
            });
        }

        let show_next: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
        let dismiss_current: Rc<dyn Fn(u32)> = {
            let (w_ref, e_rev, isl, cur_i, q_ref, sn_ref, conn_c, ag_d) = (
                win.clone(), expand_rev.clone(), island.clone(), current_item.clone(),
                queue.clone(), show_next.clone(), dbus_conn.clone(), anim_gen.clone(),
            );
            Rc::new(move |reason: u32| {
                if let Some(prev) = cur_i.borrow_mut().take() {
                    if let Some(ref c) = conn_c {
                        let _ = c.emit_signal(None::<&str>, "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "NotificationClosed", Some(&(prev.id, reason).to_variant()));
                    }
                }
                e_rev.set_reveal_child(false);
                isl.remove_css_class("expanded");
                if !q_ref.borrow().is_empty() {
                    if let Some(cb) = sn_ref.borrow().as_ref() { cb(); }
                } else {
                    let (w2, q2, c2) = (w_ref.clone(), q_ref.clone(), cur_i.clone());
                    animate_island_slide(&isl, false, &ag_d, Some(Rc::new(move || {
                        if q2.borrow().is_empty() && c2.borrow().is_none() { w2.set_visible(false); }
                    })));
                }
            })
        };

        // Drag downward to dismiss (slides & fades up into the top edge)
        {
            let drag = GestureDrag::new();
            let isl_d = island.clone();
            drag.connect_drag_update(move |_, _, dy| {
                if dy > 0.0 {
                    isl_d.set_margin_top(6 + (dy * 0.35).min(24.0) as i32);
                }
            });
            let (isl_e, dis_e) = (island.clone(), dismiss_current.clone());
            drag.connect_drag_end(move |_, _, dy| {
                if dy > 28.0 {
                    dis_e(2);
                } else {
                    isl_e.set_margin_top(6);
                }
            });
            island.add_controller(drag);
        }

        // Hover pauses countdown; click text expands body card
        {
            let (h1, sa1, pe1) = (hovered.clone(), shown_at.clone(), paused_elapsed.clone());
            let m = EventControllerMotion::new();
            m.connect_enter(move |_, _, _| { h1.set(true); pe1.set(pe1.get() + sa1.borrow().elapsed().as_millis() as u64); });
            let (h2, sa2) = (hovered.clone(), shown_at.clone());
            m.connect_leave(move |_| { h2.set(false); *sa2.borrow_mut() = Instant::now(); });
            island.add_controller(m);

            let (i_c, e_c, b_c) = (island.clone(), expand_rev.clone(), body_lbl.clone());
            let clk = GestureClick::new();
            clk.connect_pressed(move |_, _, _, _| {
                if !b_c.text().is_empty() {
                    let next = !e_c.reveals_child();
                    e_c.set_reveal_child(next);
                    if next { i_c.add_css_class("expanded"); }
                    else { i_c.remove_css_class("expanded"); }
                }
            });
            text_col.add_controller(clk);
        }

        {
            let (q_ref, cur_i, w_ref, e_rev, isl, ih, al, sl, bl, sb, ar, sh_at, p_el, d_prov, r_col, r_frac, r_area, conn_c, dis_c, ag_s) = (
                queue.clone(), current_item.clone(), win.clone(), expand_rev.clone(),
                island.clone(), icon_holder.clone(), app_lbl.clone(), sum_lbl.clone(),
                body_lbl.clone(), stack_badge.clone(), actions_row.clone(), shown_at.clone(),
                paused_elapsed.clone(), dyn_prov.clone(), ring_col.clone(), ring_frac.clone(),
                ring_area.clone(), dbus_conn.clone(), dismiss_current.clone(), anim_gen.clone(),
            );
            *show_next.borrow_mut() = Some(Rc::new(move || {
                let Some(item) = q_ref.borrow_mut().pop_front() else { return; };
                let (bg, surf, fg, acc, _, _) = read_theme();
                apply_live_css(&d_prov, &bg, &surf, &fg, &acc, item.urgency);
                *r_col.borrow_mut() = if item.urgency == 2 { "#f38ba8".into() } else { acc };
                while let Some(c) = ih.first_child() { ih.remove(&c); }
                ih.append(&resolve_icon(&item.app_icon, &item.app_name));
                al.set_text(if item.app_name.is_empty() { "System" } else { &item.app_name });
                sl.set_text(&item.summary);
                bl.set_text(&item.body);
                let rem = q_ref.borrow().len();
                sb.set_visible(rem > 0);
                if rem > 0 { sb.set_text(&format!("+{}", rem)); }
                while let Some(c) = ar.first_child() { ar.remove(&c); }
                for (key, lbl) in &item.actions {
                    let b = Button::with_label(lbl); b.add_css_class("di-act-btn");
                    let (id_c, k_c, c_c, d_c) = (item.id, key.clone(), conn_c.clone(), dis_c.clone());
                    b.connect_clicked(move |_| {
                        if let Some(ref c) = c_c { let _ = c.emit_signal(None::<&str>, "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "ActionInvoked", Some(&(id_c, k_c.clone()).to_variant())); }
                        d_c(2);
                    });
                    ar.append(&b);
                }
                e_rev.set_reveal_child(false);
                *cur_i.borrow_mut() = Some(item);
                *sh_at.borrow_mut() = Instant::now();
                p_el.set(0); r_frac.set(1.0); r_area.queue_draw();
                let was_hidden = !w_ref.is_visible();
                isl.set_size_request(352, -1);
                w_ref.present();
                if was_hidden { animate_island_slide(&isl, true, &ag_s, None); }
            }));
        }

        let dis_btn = dismiss_current.clone();
        btn_close.connect_clicked(move |_| dis_btn(2));

        let (q_poll, cur_poll, sn_poll, dis_poll, hov_poll, sh_poll, pe_poll, rf_poll, ra_poll, sb_poll) = (
            queue.clone(), current_item.clone(), show_next.clone(), dismiss_current.clone(),
            hovered.clone(), shown_at.clone(), paused_elapsed.clone(), ring_frac.clone(),
            ring_area.clone(), stack_badge.clone(),
        );
        glib::timeout_add_local(Duration::from_millis(16), move || {
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    DaemonCmd::Show(item) => {
                        let mut q = q_poll.borrow_mut();
                        q.retain(|x| x.id != item.id);
                        q.push_back(item);
                        let rem = q.len();
                        drop(q);
                        if cur_poll.borrow().is_none() {
                            if let Some(cb) = sn_poll.borrow().as_ref() { cb(); }
                        } else { sb_poll.set_visible(rem > 0); sb_poll.set_text(&format!("+{}", rem)); }
                    }
                    DaemonCmd::Close(id) => {
                        if id == 0 { q_poll.borrow_mut().clear(); dis_poll(3); }
                        else if cur_poll.borrow().as_ref().map(|x| x.id) == Some(id) { dis_poll(3); }
                        else { q_poll.borrow_mut().retain(|x| x.id != id); }
                    }
                }
            }
            if let Some(ref item) = *cur_poll.borrow() {
                if item.timeout_ms > 0 && !hov_poll.get() {
                    let el = pe_poll.get() + sh_poll.borrow().elapsed().as_millis() as u64;
                    let frac = 1.0 - (el as f64 / item.timeout_ms as f64);
                    rf_poll.set(frac); ra_poll.queue_draw();
                    if el >= item.timeout_ms { dis_poll(1); }
                }
            }
            glib::ControlFlow::Continue
        });
    });
    app.run();
}
