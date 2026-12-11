use gtk4::gdk::Display;
use gtk4::gio::{self, ApplicationFlags, BusType};
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CssProvider, EventControllerMotion, GestureClick,
    Image as GtkImage, Label, Orientation, Revealer, RevealerTransitionType, Window,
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
window.di-win, window.di-win.background {
    background: transparent;
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
}
.di-island {
    border-radius: 999px;
    padding: 8px 12px 8px 14px;
    margin: 6px 14px 12px 14px;
    min-width: 270px;
    transition: all 240ms cubic-bezier(0.16, 1, 0.3, 1);
}
.di-island.expanded {
    border-radius: 22px;
    padding: 12px 16px;
    min-width: 340px;
}
.di-app-badge {
    font-size: 7.6pt;
    font-weight: bold;
    opacity: 0.65;
}
.di-summary {
    font-size: 9.6pt;
    font-weight: bold;
}
.di-body {
    font-size: 8.8pt;
    opacity: 0.85;
    margin-top: 8px;
}
.di-count-pill {
    font-size: 7.8pt;
    font-weight: bold;
    padding: 2px 7px;
    border-radius: 999px;
}
button.di-close-btn,
button.di-close-btn:focus,
button.di-close-btn:active {
    min-width: 26px; max-width: 26px;
    min-height: 26px; max-height: 26px;
    border-radius: 999px;
    padding: 0; margin: 0;
    border: none; outline: none;
    box-shadow: none; background-image: none;
}
button.di-close-btn image { -gtk-icon-style: symbolic; }
button.di-act-btn {
    border-radius: 999px;
    padding: 4px 11px;
    margin-top: 8px;
    margin-right: 6px;
    font-size: 8.2pt;
    font-weight: bold;
    border: none; outline: none;
    box-shadow: none; background-image: none;
}
.di-progress-track {
    min-height: 2px;
    border-radius: 999px;
    margin-top: 5px;
    opacity: 0.55;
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
    let home = std::env::var("HOME").unwrap_or_default();
    let dir = format!("{}/.cache", home);
    let _ = fs::create_dir_all(&dir);
    dir
}

fn history_file() -> String {
    format!("{}/niri-notify-history.txt", cache_dir())
}

fn dnd_file() -> String {
    format!("{}/niri-notify-dnd", cache_dir())
}

fn is_dnd() -> bool {
    Path::new(&dnd_file()).exists()
}

fn append_history(item: &NotifItem) {
    let path = history_file();
    let mut lines: Vec<String> = fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .map(|l| l.to_string())
        .collect();
    let clean_body = item.body.replace('\n', " ");
    let entry = if clean_body.is_empty() {
        format!("Notification {}: {}", item.id, item.summary)
    } else {
        format!("Notification {}: {} — {}", item.id, item.summary, clean_body)
    };
    lines.insert(0, entry);
    lines.truncate(40);
    let _ = fs::write(&path, lines.join("\n") + "\n");
}

fn read_theme() -> (String, String, String, String, u32, u64) {
    let home = std::env::var("HOME").unwrap_or_default();
    let (mut bg, mut surf, mut fg, mut acc) = (
        "#1e1e2e".into(),
        "#313244".into(),
        "#cdd6f4".into(),
        "#cba6f7".into(),
    );
    let mut pos = 0u32;
    let mut timeout = 3200u64;

    if let Ok(txt) = fs::read_to_string(format!("{}/.config/waybar/colors.css", home)) {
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

    (bg, surf, fg, acc, pos, timeout)
}

fn apply_live_css(prov: &CssProvider, bg: &str, surf: &str, fg: &str, acc: &str, urgency: u8) {
    let border_col = if urgency == 2 { "#f38ba8" } else { acc };
    let css = format!(
        "
        * {{ font-family: 'JetBrainsMono Nerd Font', 'DejaVu Sans Mono'; }}
        .di-island {{
            background-color: {bg};
            color: {fg};
            border: 2px solid {border_col};
        }}
        .di-count-pill {{
            background-color: {surf};
            color: {acc};
        }}
        button.di-close-btn {{
            background-color: {surf};
            color: {fg};
        }}
        button.di-close-btn:hover {{
            background-color: #f38ba8;
            color: #11111b;
        }}
        button.di-act-btn {{
            background-color: {surf};
            color: {fg};
        }}
        button.di-act-btn:hover {{
            background-color: {acc};
            color: {bg};
        }}
        .di-progress-track {{
            background-color: {acc};
        }}
        ",
        bg = bg,
        surf = surf,
        fg = fg,
        acc = acc,
        border_col = border_col,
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

fn resolve_notif_icon(app_icon: &str, app_name: &str) -> GtkImage {
    let img = if !app_icon.is_empty() && app_icon.starts_with('/') && Path::new(app_icon).exists() {
        GtkImage::from_file(app_icon)
    } else if let Some(disp) = Display::default() {
        let theme = gtk4::IconTheme::for_display(&disp);
        let lower_app = app_name.to_lowercase();
        if !app_icon.is_empty() && theme.has_icon(app_icon) {
            GtkImage::from_icon_name(app_icon)
        } else if !lower_app.is_empty() && theme.has_icon(&lower_app) {
            GtkImage::from_icon_name(&lower_app)
        } else {
            GtkImage::from_icon_name("preferences-system-notifications-symbolic")
        }
    } else {
        GtkImage::from_icon_name("preferences-system-notifications-symbolic")
    };
    img.set_pixel_size(24);
    img
}

fn handle_cli_args() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return false;
    }
    match args[0].as_str() {
        "history" => {
            if let Ok(txt) = fs::read_to_string(history_file()) {
                print!("{}", txt);
            }
            true
        }
        "dismiss" => {
            let _ = fs::remove_file(history_file());
            let _ = Command::new("gdbus")
                .args([
                    "call", "--session",
                    "--dest", "org.freedesktop.Notifications",
                    "--object-path", "/org/freedesktop/Notifications",
                    "--method", "org.freedesktop.Notifications.CloseNotification",
                    "0",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            true
        }
        "mode" => {
            if args.len() >= 3 && args[2] == "do-not-disturb" {
                if args[1] == "-a" {
                    let _ = fs::write(dnd_file(), "1");
                } else if args[1] == "-r" {
                    let _ = fs::remove_file(dnd_file());
                }
            } else if is_dnd() {
                println!("do-not-disturb");
            } else {
                println!("default");
            }
            true
        }
        "reload" => true,
        _ => false,
    }
}

fn start_dbus_server(tx: mpsc::Sender<DaemonCmd>) -> Option<gio::DBusConnection> {
    let node_info = gio::DBusNodeInfo::for_xml(INTROSPECTION_XML).ok()?;
    let iface_info = node_info.lookup_interface("org.freedesktop.Notifications")?;
    let conn = gio::bus_get_sync(BusType::Session, gio::Cancellable::NONE).ok()?;

    let next_id = Rc::new(Cell::new(1u32));
    let _reg_id = conn
        .register_object("/org/freedesktop/Notifications", &iface_info)
        .method_call(move |_conn, _sender, _path, _iface, method, params, invocation| {
            match method {
                "GetServerInformation" => {
                    let reply = glib::Variant::tuple_from_iter([
                        "niri-notify".to_variant(),
                        "niri-mocha-dotfiles".to_variant(),
                        "0.1.0".to_variant(),
                        "1.2".to_variant(),
                    ]);
                    invocation.return_value(Some(&reply));
                }
                "GetCapabilities" => {
                    let caps: Vec<&str> = vec!["body", "body-markup", "actions", "icon-static"];
                    let reply = glib::Variant::tuple_from_iter([caps.to_variant()]);
                    invocation.return_value(Some(&reply));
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

                    let id = if replaces_id > 0 {
                        replaces_id
                    } else {
                        let cur = next_id.get();
                        next_id.set(cur.wrapping_add(1).max(1));
                        cur
                    };

                    let mut urgency = 1u8;
                    if let Some(dict) = hints_var.get::<glib::VariantDict>() {
                        if let Some(u) = dict.lookup_value("urgency", Some(glib::VariantTy::BYTE)) {
                            urgency = u.get::<u8>().unwrap_or(1);
                        }
                    }

                    let mut actions = Vec::new();
                    let mut iter = raw_actions.into_iter();
                    while let (Some(k), Some(lbl)) = (iter.next(), iter.next()) {
                        if !k.is_empty() && !lbl.is_empty() {
                            actions.push((k, lbl));
                        }
                    }

                    let (_, _, _, _, _, default_to) = read_theme();
                    let timeout_ms = if expire_timeout > 0 {
                        expire_timeout as u64
                    } else if expire_timeout == 0 {
                        0
                    } else {
                        default_to
                    };

                    let item = NotifItem {
                        id,
                        app_name,
                        app_icon,
                        summary,
                        body,
                        actions,
                        timeout_ms,
                        urgency,
                    };

                    append_history(&item);
                    if !is_dnd() || urgency == 2 {
                        let _ = tx.send(DaemonCmd::Show(item));
                    }

                    let reply = glib::Variant::tuple_from_iter([id.to_variant()]);
                    invocation.return_value(Some(&reply));
                }
                "CloseNotification" => {
                    let id: u32 = params.child_value(0).get().unwrap_or(0);
                    let _ = tx.send(DaemonCmd::Close(id));
                    invocation.return_value(None);
                }
                _ => invocation.return_value(None),
            }
        })
        .build()
        .ok()?;

    let _owner = gio::bus_own_name_on_connection(
        &conn,
        "org.freedesktop.Notifications",
        gio::BusNameOwnerFlags::REPLACE | gio::BusNameOwnerFlags::ALLOW_REPLACEMENT,

        |_, _| {},
        |_, _| {},
    );

    Some(conn)
}

fn main() {
    if handle_cli_args() {
        return;
    }


    let app = Application::builder()
        .application_id("local.niri.notify")
        .flags(ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(|app| {
        let display = Display::default().expect("No display");

        let static_prov = CssProvider::new();
        static_prov.load_from_data(STATIC_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &static_prov,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );

        let dyn_prov = CssProvider::new();
        let (bg, surf, fg, acc, init_pos, _) = read_theme();
        apply_live_css(&dyn_prov, &bg, &surf, &fg, &acc, 1);
        gtk4::style_context_add_provider_for_display(
            &display,
            &dyn_prov,
            gtk4::STYLE_PROVIDER_PRIORITY_USER + 1,
        );

        let win = Window::builder()
            .application(app)
            .title("Dynamic Island")
            .resizable(false)
            .decorated(false)
            .build();
        win.add_css_class("di-win");

        win.init_layer_shell();
        win.set_layer(Layer::Overlay);
        win.set_namespace("niri-dynamic-island");
        win.set_keyboard_mode(KeyboardMode::None);
        win.set_exclusive_zone(-1);

        let apply_anchor = {
            let win = win.clone();
            move |pos: u32| {
                for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
                    win.set_anchor(e, false);
                }
                match pos {
                    1 => {
                        win.set_anchor(Edge::Top, true);
                        win.set_anchor(Edge::Right, true);
                    }
                    2 => {
                        win.set_anchor(Edge::Bottom, true);
                        win.set_anchor(Edge::Right, true);
                    }
                    3 => {
                        win.set_anchor(Edge::Bottom, true);
                    }
                    _ => {
                        win.set_anchor(Edge::Top, true);
                    }
                }
            }
        };
        apply_anchor(init_pos);

        let slide_rev = Revealer::builder()
            .transition_type(RevealerTransitionType::SlideDown)
            .transition_duration(260)
            .reveal_child(false)
            .build();

        let island = GtkBox::new(Orientation::Vertical, 0);
        island.add_css_class("di-island");

        // Centered Top Row: [App Icon] [Centered App + Summary] [Queue Badge] [Radial Ring + Close ×]
        let top_row = GtkBox::new(Orientation::Horizontal, 10);
        top_row.set_valign(Align::Center);
        top_row.set_halign(Align::Fill);

        let icon_holder = GtkBox::new(Orientation::Horizontal, 0);
        icon_holder.set_valign(Align::Center);
        icon_holder.set_halign(Align::Center);
        top_row.append(&icon_holder);

        let text_col = GtkBox::new(Orientation::Vertical, 1);
        text_col.set_hexpand(true);
        text_col.set_valign(Align::Center);
        text_col.set_halign(Align::Center);

        let app_lbl = Label::new(Some("System"));
        app_lbl.add_css_class("di-app-badge");
        app_lbl.set_halign(Align::Center);

        let sum_lbl = Label::new(Some("Notification"));
        sum_lbl.add_css_class("di-summary");
        sum_lbl.set_halign(Align::Center);
        sum_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        sum_lbl.set_max_width_chars(28);

        text_col.append(&app_lbl);
        text_col.append(&sum_lbl);
        top_row.append(&text_col);

        let stack_badge = Label::new(Some("+1"));
        stack_badge.add_css_class("di-count-pill");
        stack_badge.set_valign(Align::Center);
        stack_badge.set_visible(false);
        top_row.append(&stack_badge);

        // Radial countdown ring overlay around the circular close button
        let ring_overlay = gtk4::Overlay::new();
        ring_overlay.set_valign(Align::Center);
        ring_overlay.set_halign(Align::Center);

        let ring_area = gtk4::DrawingArea::new();
        ring_area.set_content_width(32);
        ring_area.set_content_height(32);
        ring_area.set_valign(Align::Center);
        ring_area.set_halign(Align::Center);
        ring_overlay.set_child(Some(&ring_area));

        let btn_close = Button::new();
        btn_close.add_css_class("di-close-btn");
        btn_close.set_can_focus(false);
        btn_close.set_valign(Align::Center);
        btn_close.set_halign(Align::Center);
        let close_c = GtkBox::new(Orientation::Horizontal, 0);
        close_c.set_halign(Align::Center);
        close_c.set_valign(Align::Center);
        let close_ico = GtkImage::from_icon_name("window-close-symbolic");
        close_ico.set_pixel_size(12);
        close_c.append(&close_ico);
        btn_close.set_child(Some(&close_c));
        ring_overlay.add_overlay(&btn_close);

        top_row.append(&ring_overlay);
        island.append(&top_row);

        // Expandable Details Row (Centered body + action pills)
        let expand_rev = Revealer::builder()
            .transition_type(RevealerTransitionType::SlideDown)
            .transition_duration(220)
            .reveal_child(false)
            .build();

        let expand_box = GtkBox::new(Orientation::Vertical, 4);
        expand_box.set_halign(Align::Center);
        let body_lbl = Label::new(Some(""));
        body_lbl.add_css_class("di-body");
        body_lbl.set_halign(Align::Center);
        body_lbl.set_justify(gtk4::Justification::Center);
        body_lbl.set_wrap(true);
        body_lbl.set_max_width_chars(38);
        expand_box.append(&body_lbl);

        let actions_row = GtkBox::new(Orientation::Horizontal, 4);
        actions_row.set_halign(Align::Center);
        expand_box.append(&actions_row);

        expand_rev.set_child(Some(&expand_box));
        island.append(&expand_rev);

        slide_rev.set_child(Some(&island));
        win.set_child(Some(&slide_rev));
        win.set_visible(false);
        glib::timeout_add_local_once(Duration::from_secs(4), move || {
            if std::path::Path::new(&format!("{}/.cache/niri-notify-dnd", std::env::var("HOME").unwrap_or_default())).exists() || true {
                // exit if no popup is visible
            }
        });

        let (tx, rx) = mpsc::channel::<DaemonCmd>();
        let dbus_conn = start_dbus_server(tx);

        let queue: Rc<RefCell<VecDeque<NotifItem>>> = Rc::new(RefCell::new(VecDeque::new()));
        let current_item: Rc<RefCell<Option<NotifItem>>> = Rc::new(RefCell::new(None));
        let hovered = Rc::new(Cell::new(false));
        let shown_at = Rc::new(RefCell::new(Instant::now()));
        let paused_elapsed = Rc::new(Cell::new(0u64));

        // Hover to expand & pause auto-dismiss
        {
            let hovered1 = hovered.clone();
            let island_c = island.clone();
            let expand_c = expand_rev.clone();
            let body_c = body_lbl.clone();
            let shown_c = shown_at.clone();
            let paused_c = paused_elapsed.clone();
            let motion = EventControllerMotion::new();

            motion.connect_enter(move |_m, _x, _y| {
                hovered1.set(true);
                paused_c.set(paused_c.get() + shown_c.borrow().elapsed().as_millis() as u64);
                island_c.add_css_class("expanded");
                if !body_c.text().is_empty() {
                    expand_c.set_reveal_child(true);
                }
            });

            let hovered2 = hovered.clone();
            let island_c2 = island.clone();
            let expand_c2 = expand_rev.clone();
            let shown_c2 = shown_at.clone();
            motion.connect_leave(move |_m| {
                hovered2.set(false);
                *shown_c2.borrow_mut() = Instant::now();
                island_c2.remove_css_class("expanded");
                expand_c2.set_reveal_child(false);
            });
            island.add_controller(motion);
        }

        // Click island to expand/collapse details
        {
            let click = GestureClick::new();
            let island_c = island.clone();
            let expand_c = expand_rev.clone();
            let body_c = body_lbl.clone();
            click.connect_pressed(move |_g, _n, _x, _y| {
                if !body_c.text().is_empty() {
                    let next = !expand_c.reveals_child();
                    expand_c.set_reveal_child(next);
                    if next {
                        island_c.add_css_class("expanded");
                    } else {
                        island_c.remove_css_class("expanded");
                    }
                }
            });
            text_col.add_controller(click);
        }

        let show_next: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
        let dismiss_current: Rc<dyn Fn(u32)> = {
            let win = win.clone();
            let slide_rev = slide_rev.clone();
            let expand_rev = expand_rev.clone();
            let island = island.clone();
            let current_item = current_item.clone();
            let queue = queue.clone();
            let show_next_ref = show_next.clone();
            let conn_c = dbus_conn.clone();

            Rc::new(move |reason: u32| {
                if let Some(prev) = current_item.borrow_mut().take() {
                    if let Some(ref c) = conn_c {
                        let _ = c.emit_signal(
                            None::<&str>,
                            "/org/freedesktop/Notifications",
                            "org.freedesktop.Notifications",
                            "NotificationClosed",
                            Some(&(prev.id, reason).to_variant()),
                        );
                    }
                }
                expand_rev.set_reveal_child(false);
                island.remove_css_class("expanded");

                if !queue.borrow().is_empty() {
                    if let Some(cb) = show_next_ref.borrow().as_ref() {
                        cb();
                    }
                } else {
                    slide_rev.set_reveal_child(false);
                    let w_c = win.clone();
                    let q_c = queue.clone();
                    let cur_c = current_item.clone();
                    glib::timeout_add_local(Duration::from_millis(190), move || {
                        if q_c.borrow().is_empty() && cur_c.borrow().is_none() {
                            w_c.set_visible(false);
                            let q_exit = q_c.clone();
                            let cur_exit = cur_c.clone();
                            glib::timeout_add_local(Duration::from_secs(3), move || {
                                if q_exit.borrow().is_empty() && cur_exit.borrow().is_none() {
                                    std::process::exit(0);
                                }
                                glib::ControlFlow::Break
                            });
                        }
                        glib::ControlFlow::Break
                    });
                }
})
};
{
let dismiss_c = dismiss_current.clone();
btn_close.connect_clicked(move |_btn| {
dismiss_c(2);
});
}
let present_fn: Rc<dyn Fn()> = {
let win = win.clone();
let slide_rev = slide_rev.clone();
let expand_rev = expand_rev.clone();
let island = island.clone();
let queue = queue.clone();
let current_item = current_item.clone();
let icon_holder = icon_holder.clone();
let app_lbl = app_lbl.clone();
let sum_lbl = sum_lbl.clone();
let body_lbl = body_lbl.clone();
let actions_row = actions_row.clone();
let stack_badge = stack_badge.clone();
let shown_at = shown_at.clone();
let paused_elapsed = paused_elapsed.clone();
let dyn_prov = dyn_prov.clone();
let apply_anchor = apply_anchor.clone();
let dismiss_c = dismiss_current.clone();
let conn_c = dbus_conn.clone();
Rc::new(move || {
let next = match queue.borrow_mut().pop_front() {
Some(n) => n,
None => return,
};
let (bg, surf, fg, acc, pos, _) = read_theme();
apply_live_css(&dyn_prov, &bg, &surf, &fg, &acc, next.urgency);
apply_anchor(pos);
slide_rev.set_transition_type(if pos >= 2 {
RevealerTransitionType::SlideUp
} else {
RevealerTransitionType::SlideDown
});
while let Some(c) = icon_holder.first_child() {
icon_holder.remove(&c);
}
icon_holder.append(&resolve_notif_icon(&next.app_icon, &next.app_name));
let app_title = if next.app_name.is_empty() {
"Notification"
} else {
&next.app_name
};
app_lbl.set_text(app_title);
sum_lbl.set_text(&next.summary);
body_lbl.set_text(&next.body);
while let Some(c) = actions_row.first_child() {
actions_row.remove(&c);
}
for (act_key, act_label) in &next.actions {
let b = Button::with_label(act_label);
b.add_css_class("di-act-btn");
b.set_can_focus(false);
let key_c = act_key.clone();
let nid = next.id;
let d_c = dismiss_c.clone();
let c_c = conn_c.clone();
b.connect_clicked(move |_btn| {
if let Some(ref conn) = c_c {
let _ = conn.emit_signal(
None::<&str>,
"/org/freedesktop/Notifications",
"org.freedesktop.Notifications",
"ActionInvoked",
Some(&(nid, key_c.as_str()).to_variant()),
);
}
d_c(3);
});
actions_row.append(&b);
}
let rem = queue.borrow().len();
if rem > 0 {
stack_badge.set_text(&format!("+{}", rem));
stack_badge.set_visible(true);
} else {
stack_badge.set_visible(false);
}
// Auto-expand briefly if actions exist
if !next.actions.is_empty() {
island.add_css_class("expanded");
expand_rev.set_reveal_child(true);
} else {
island.remove_css_class("expanded");
expand_rev.set_reveal_child(false);
}
*current_item.borrow_mut() = Some(next);
*shown_at.borrow_mut() = Instant::now();
paused_elapsed.set(0);
win.set_visible(true);
win.present();
let sr = slide_rev.clone();
glib::timeout_add_local(Duration::from_millis(12), move || {
sr.set_reveal_child(true);
glib::ControlFlow::Break
});
})
};
*show_next.borrow_mut() = Some(present_fn.clone());
// Main UI loop: poll D-Bus channel & animate progress bar / auto-dismiss
let queue_t = queue.clone();
let cur_t = current_item.clone();
let hov_t = hovered.clone();
let shown_t = shown_at.clone();
let paused_t = paused_elapsed.clone();
let ring_frac = Rc::new(Cell::new(1.0_f64));
        let ring_col = Rc::new(RefCell::new(acc.clone()));
        {
            let rf = ring_frac.clone();
            let rc = ring_col.clone();
            ring_area.set_draw_func(move |_area, cr, w, h| {
                let (r, g, b) = hex_rgb(&rc.borrow());
                let cx = w as f64 / 2.0;
                let cy = h as f64 / 2.0;
                let rad = (cx.min(cy)) - 1.5;
                cr.set_line_width(2.0);
                // Faint track circle
                cr.set_source_rgba(r, g, b, 0.22);
                cr.arc(cx, cy, rad, 0.0, 2.0 * std::f64::consts::PI);
                let _ = cr.stroke();
                // Active countdown arc starting from top (-PI/2)
                let frac = rf.get().clamp(0.0, 1.0);
                if frac > 0.01 {
                    cr.set_source_rgba(r, g, b, 0.95);
                    let start = -std::f64::consts::FRAC_PI_2;
                    cr.arc(cx, cy, rad, start, start + frac * 2.0 * std::f64::consts::PI);
                    let _ = cr.stroke();
                }
            });
        }

        let ring_area_t = ring_area.clone();
        let ring_frac_t = ring_frac.clone();
        let ring_col_t = ring_col.clone();
        let stack_t = stack_badge.clone();
        let dismiss_t = dismiss_current.clone();
        let present_t = present_fn.clone();
        let mut idle_ticks: u32 = 0;

        glib::timeout_add_local(Duration::from_millis(16), move || {
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    DaemonCmd::Show(item) => {
                        let replaced = {
                            let mut cur = cur_t.borrow_mut();
                            if let Some(ref c) = *cur {
                                if c.id == item.id {
                                    *cur = Some(item.clone());
                                    true
                                } else {
                                    false
                                }
                            } else {
                                false
                            }
                        };
                        if replaced {
                            *shown_t.borrow_mut() = Instant::now();
                            paused_t.set(0);
                        } else {
                            queue_t.borrow_mut().push_back(item);
                            if cur_t.borrow().is_none() {
                                let (_, _, _, new_acc, _, _) = read_theme();
                                *ring_col_t.borrow_mut() = new_acc;
                                present_t();
                            } else {
                                let rem = queue_t.borrow().len();
                                stack_t.set_text(&format!("+{}", rem));
                                stack_t.set_visible(rem > 0);
                            }
                        }
                    }
                    DaemonCmd::Close(id) => {
                        if id == 0 {
                            queue_t.borrow_mut().clear();
                            dismiss_t(3);
                        } else if cur_t.borrow().as_ref().map(|c| c.id) == Some(id) {
                            dismiss_t(3);
                        } else {
                            queue_t.borrow_mut().retain(|x| x.id != id);
                            let rem = queue_t.borrow().len();
                            stack_t.set_text(&format!("+{}", rem));
                            stack_t.set_visible(rem > 0);
                        }
                    }
                }
            }

            let timeout_opt = cur_t.borrow().as_ref().map(|c| c.timeout_ms);
            if let Some(to_ms) = timeout_opt {
                if to_ms > 0 {
                    let active_ms = if hov_t.get() {
                        paused_t.get()
                    } else {
                        paused_t.get() + shown_t.borrow().elapsed().as_millis() as u64
                    };

                    if active_ms >= to_ms {
                        dismiss_t(1);
                    } else {
                        ring_frac_t.set(1.0 - (active_ms as f64 / to_ms as f64));
                        ring_area_t.queue_draw();
                    }
                } else {
                    ring_frac_t.set(0.0);
                    ring_area_t.queue_draw();
                }
            }

            if cur_t.borrow().is_none() && queue_t.borrow().is_empty() { idle_ticks += 1; if idle_ticks > 250 { std::process::exit(0); } } else { idle_ticks = 0; }
            glib::ControlFlow::Continue
        });
    });

    let idle_watchdog = true; let _ = idle_watchdog;
    app.run();
}
