use gtk4::gdk::{Display, Texture};
use gtk4::gdk_pixbuf::{Colorspace, Pixbuf};
use gtk4::gio::{self, BusNameOwnerFlags, BusType, DBusCallFlags, DBusProxyFlags, DBusSignalFlags};
use gtk4::glib::Bytes;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, GestureClick, Image as GtkImage, Label, Orientation, Popover,
    Revealer, RevealerTransitionType,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::Path,
    rc::Rc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const WATCHER_XML: &str = r#"
<node>
  <interface name="org.kde.StatusNotifierWatcher">
    <method name="RegisterStatusNotifierItem">
      <arg type="s" name="service" direction="in"/>
    </method>
    <method name="RegisterStatusNotifierHost">
      <arg type="s" name="service" direction="in"/>
    </method>
    <property name="RegisteredStatusNotifierItems" type="as" access="read"/>
    <property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
    <property name="ProtocolVersion" type="i" access="read"/>
    <signal name="StatusNotifierItemRegistered">
      <arg type="s" name="service"/>
    </signal>
    <signal name="StatusNotifierItemUnregistered">
      <arg type="s" name="service"/>
    </signal>
    <signal name="StatusNotifierHostRegistered"/>
  </interface>
</node>
"#;

#[derive(Clone, PartialEq)]
struct TrayItem {
    key: String,
    bus_name: String,
    obj_path: String,
    menu_path: String,
    title: String,
    icon_name: String,
    item_is_menu: bool,
    pixmap: Option<(i32, i32, Vec<u8>)>,
}

fn extract_argb_pixmap(var: &glib::Variant) -> Option<(i32, i32, Vec<u8>)> {
    let mut best: Option<(i32, i32, Vec<u8>)> = None;
    for i in 0..var.n_children() {
        let entry = var.child_value(i);
        if entry.n_children() < 3 { continue; }
        let w: i32 = entry.child_value(0).get().unwrap_or(0);
        let h: i32 = entry.child_value(1).get().unwrap_or(0);
        let raw: Vec<u8> = entry.child_value(2).get().unwrap_or_default();
        if w > 0 && h > 0 && raw.len() == (w * h * 4) as usize {
            let mut rgba = Vec::with_capacity(raw.len());
            for px in raw.chunks_exact(4) {
                rgba.extend_from_slice(&[px[1], px[2], px[3], px[0]]);
            }
            if best.as_ref().map(|b| w >= b.0 && b.0 < 24).unwrap_or(true) {
                best = Some((w, h, rgba));
            }
        }
    }
    best
}

fn query_item_props(conn: &gio::DBusConnection, bus: &str, path: &str) -> Option<TrayItem> {
    let proxy = gio::DBusProxy::new_sync(
        conn,
        DBusProxyFlags::DO_NOT_AUTO_START | DBusProxyFlags::DO_NOT_CONNECT_SIGNALS,
        None::<&gio::DBusInterfaceInfo>,
        Some(bus),
        path,
        "org.kde.StatusNotifierItem",
        gio::Cancellable::NONE,
    ).ok()?;

    let id_str = proxy.cached_property("Id").and_then(|v| v.get::<String>()).unwrap_or_default();
    let title = proxy
        .cached_property("Title")
        .and_then(|v| v.get::<String>())
        .filter(|s| !s.is_empty())
        .or_else(|| if !id_str.is_empty() { Some(id_str.clone()) } else { None })
        .unwrap_or_else(|| bus.to_string())
        .lines().next().unwrap_or("Tray App").trim().to_string();

    let icon_name = proxy.cached_property("IconName").and_then(|v| v.get::<String>()).unwrap_or_default();
    let menu_path = proxy.cached_property("Menu").and_then(|v| v.get::<String>()).unwrap_or_default();
    let is_menu_prop = proxy.cached_property("ItemIsMenu").and_then(|v| v.get::<bool>()).unwrap_or(false);
    let is_ibus = false;
    let pixmap = proxy.cached_property("IconPixmap").and_then(|v| extract_argb_pixmap(&v));

    Some(TrayItem {
        key: format!("{}{}", bus, path),
        bus_name: bus.to_string(),
        obj_path: path.to_string(),
        menu_path,
        title,
        icon_name,
        item_is_menu: is_menu_prop || is_ibus,
        pixmap,
    })
}

fn read_tray_icon_sz() -> i32 {
    let home = std::env::var("HOME").unwrap_or_default();
    if let Ok(txt) = std::fs::read_to_string(format!("{}/.cache/layout-tuner.conf", home)) {
        for l in txt.lines() {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == "tray_icon_sz" {
                    if let Ok(n) = v.trim().parse::<i32>() { return n.clamp(12, 28); }
                }
            }
        }
    }
    16
}

fn build_real_tray_icon(it: &TrayItem, sz: i32) -> GtkImage {
    if let Some((w, h, ref rgba)) = it.pixmap {
        let pb = Pixbuf::from_bytes(&Bytes::from(rgba), Colorspace::Rgb, true, 8, w, h, w * 4);
        let tex = Texture::for_pixbuf(&pb);
        let img = GtkImage::from_paintable(Some(&tex));
        img.set_pixel_size(sz);
        return img;
    }
    if !it.icon_name.is_empty() && it.icon_name.starts_with('/') && Path::new(&it.icon_name).exists() {
        let img = GtkImage::from_file(&it.icon_name);
        img.set_pixel_size(sz);
        return img;
    }
    if let Some(disp) = Display::default() {
        let theme = gtk4::IconTheme::for_display(&disp);
        let clean = it.icon_name.trim_end_matches("-symbolic").to_string();
        for cand in [clean.as_str(), clean.to_lowercase().as_str(), it.icon_name.as_str(), it.title.to_lowercase().as_str()] {
            if !cand.is_empty() && theme.has_icon(cand) {
                let img = GtkImage::from_icon_name(cand);
                img.set_pixel_size(sz);
                return img;
            }
        }
    }
    let img = GtkImage::from_icon_name("application-x-executable");
    img.set_pixel_size(sz);
    img
}

fn invoke_sni(bus: &str, path: &str, method: &str) {
    if let Ok(conn) = gio::bus_get_sync(BusType::Session, gio::Cancellable::NONE) {
        let _ = conn.call(
            Some(bus), path, "org.kde.StatusNotifierItem", method,
            Some(&(0i32, 0i32).to_variant()), None, DBusCallFlags::NO_AUTO_START, 400, gio::Cancellable::NONE, |_| {},
        );
    }
}

fn send_dbusmenu_click(bus: &str, menu_path: &str, item_id: i32) {
    if let Ok(conn) = gio::bus_get_sync(BusType::Session, gio::Cancellable::NONE) {
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
        let _ = conn.call(
            Some(bus), menu_path, "com.canonical.dbusmenu", "Event",
            Some(&(item_id, "clicked", 0i32.to_variant(), ts).to_variant()),
            None, DBusCallFlags::NO_AUTO_START, 400, gio::Cancellable::NONE, |_| {},
        );
    }
}

fn fetch_dbusmenu_node(bus: &str, menu_path: &str, parent_id: i32, depth: i32) -> Option<glib::Variant> {
    let conn = gio::bus_get_sync(BusType::Session, gio::Cancellable::NONE).ok()?;
    let _ = conn.call_sync(
        Some(bus), menu_path, "com.canonical.dbusmenu", "AboutToShow",
        Some(&(parent_id).to_variant()), None, DBusCallFlags::NO_AUTO_START, 250, gio::Cancellable::NONE,
    );
    let props: Vec<&str> = vec!["label", "enabled", "visible", "type", "toggle-type", "toggle-state", "children-display"];
    let res = conn.call_sync(
        Some(bus), menu_path, "com.canonical.dbusmenu", "GetLayout",
        Some(&(parent_id, depth, props).to_variant()), None, DBusCallFlags::NO_AUTO_START, 350, gio::Cancellable::NONE,
    ).ok()?;
    if res.n_children() >= 2 { Some(res.child_value(1)) } else { None }
}

fn collect_dbusmenu_items(node: &glib::Variant, container: &GtkBox, pop: &Popover, bus: &str, menu_path: &str, depth: usize) {
    if node.n_children() < 3 { return; }
    let id: i32 = node.child_value(0).get().unwrap_or(0);
    let props_var = node.child_value(1);
    let children_var = node.child_value(2);

    let (mut label, mut item_type, mut toggle_type, mut children_disp) = (String::new(), String::new(), String::new(), String::new());
    let (mut toggle_state, mut enabled, mut visible) = (-1i32, true, true);

    if let Some(dict) = props_var.get::<glib::VariantDict>() {
        if let Some(v) = dict.lookup_value("label", Some(glib::VariantTy::STRING)) { label = v.get::<String>().unwrap_or_default().replace('_', ""); }
        if let Some(v) = dict.lookup_value("type", Some(glib::VariantTy::STRING)) { item_type = v.get::<String>().unwrap_or_default(); }
        if let Some(v) = dict.lookup_value("toggle-type", Some(glib::VariantTy::STRING)) { toggle_type = v.get::<String>().unwrap_or_default(); }
        if let Some(v) = dict.lookup_value("toggle-state", Some(glib::VariantTy::INT32)) { toggle_state = v.get::<i32>().unwrap_or(-1); }
        if let Some(v) = dict.lookup_value("enabled", Some(glib::VariantTy::BOOLEAN)) { enabled = v.get::<bool>().unwrap_or(true); }
        if let Some(v) = dict.lookup_value("visible", Some(glib::VariantTy::BOOLEAN)) { visible = v.get::<bool>().unwrap_or(true); }
        if let Some(v) = dict.lookup_value("children-display", Some(glib::VariantTy::STRING)) { children_disp = v.get::<String>().unwrap_or_default(); }
    }

    if !visible { return; }
    let has_sub = depth > 0 && (children_disp == "submenu" || children_var.n_children() > 0);

    if depth == 0 {
        let mut cur_card = GtkBox::new(Orientation::Vertical, 2);
        cur_card.add_css_class("tray-group-card");
        for i in 0..children_var.n_children() {
            let cw = children_var.child_value(i);
            let cn = if cw.is_type(glib::VariantTy::VARIANT) { cw.child_value(0) } else { cw };
            let is_sep = cn.n_children() >= 2 && cn.child_value(1).get::<glib::VariantDict>()
                .map(|d| d.lookup_value("type", Some(glib::VariantTy::STRING)).and_then(|v| v.get::<String>()).unwrap_or_default() == "separator")
                .unwrap_or(false);
            if is_sep {
                if cur_card.first_child().is_some() {
                    container.append(&cur_card);
                    cur_card = GtkBox::new(Orientation::Vertical, 2);
                    cur_card.add_css_class("tray-group-card");
                }
            } else {
                collect_dbusmenu_items(&cn, &cur_card, pop, bus, menu_path, 1);
            }
        }
        if cur_card.first_child().is_some() { container.append(&cur_card); }
        return;
    }

    if item_type == "separator" || label.is_empty() { return; }

    let btn = Button::new();
    btn.add_css_class("tray-menu-btn");
    if toggle_state == 1 { btn.add_css_class("tray-checked"); }
    btn.set_can_focus(false);
    btn.set_sensitive(enabled);

    let row = GtkBox::new(Orientation::Horizontal, 8);
    if !has_sub && (toggle_type == "radio" || toggle_type == "checkmark") {
        let ind = if toggle_type == "radio" { if toggle_state == 1 { "●" } else { "○" } } else if toggle_state == 1 { "✓" } else { " " };
        let badge = Label::new(Some(ind));
        badge.add_css_class("tray-ind");
        badge.set_size_request(14, -1);
        row.append(&badge);
    }

    let lbl = Label::new(Some(&label));
    lbl.set_xalign(0.0);
    lbl.set_hexpand(true);
    lbl.set_max_width_chars(26);
    lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    row.append(&lbl);

    if has_sub {
        let chev = Label::new(Some("▸"));
        chev.set_opacity(0.7);
        row.append(&chev);
        btn.set_child(Some(&row));
        container.append(&btn);

        let rev = Revealer::builder().transition_type(RevealerTransitionType::SlideDown).transition_duration(120).reveal_child(false).build();
        let sub_box = GtkBox::new(Orientation::Vertical, 2);
        sub_box.add_css_class("tray-sub-box");
        for i in 0..children_var.n_children() {
            let cw = children_var.child_value(i);
            let cn = if cw.is_type(glib::VariantTy::VARIANT) { cw.child_value(0) } else { cw };
            collect_dbusmenu_items(&cn, &sub_box, pop, bus, menu_path, depth + 1);
        }
        rev.set_child(Some(&sub_box));
        container.append(&rev);

        let (rev_c, chev_c, sb_c, pop_c) = (rev.clone(), chev.clone(), sub_box.clone(), pop.clone());
        let (b_s, m_s) = (bus.to_string(), menu_path.to_string());
        btn.connect_clicked(move |_| {
            let next = !rev_c.reveals_child();
            if next {
                if let Some(fresh) = fetch_dbusmenu_node(&b_s, &m_s, id, 1) {
                    while let Some(ch) = sb_c.first_child() { sb_c.remove(&ch); }
                    let ch_var = fresh.child_value(2);
                    for i in 0..ch_var.n_children() {
                        let cw = ch_var.child_value(i);
                        let cn = if cw.is_type(glib::VariantTy::VARIANT) { cw.child_value(0) } else { cw };
                        collect_dbusmenu_items(&cn, &sb_c, &pop_c, &b_s, &m_s, depth + 1);
                    }
                }
            }
            rev_c.set_reveal_child(next);
            chev_c.set_text(if next { "▾" } else { "▸" });
        });
    } else {
        btn.set_child(Some(&row));
        let (b_c, m_c, p_c) = (bus.to_string(), menu_path.to_string(), pop.clone());
        btn.connect_clicked(move |_| {
            p_c.popdown();
            send_dbusmenu_click(&b_c, &m_c, id);
        });
        container.append(&btn);
    }
}

fn show_tray_context_menu(anchor_btn: &Button, bus: &str, obj_path: &str, menu_path: &str) {
    if !menu_path.is_empty() {
        if let Some(root_node) = fetch_dbusmenu_node(bus, menu_path, 0, 1) {
            let pop = Popover::new();
            pop.add_css_class("tray-pop");
            pop.set_parent(anchor_btn);
            pop.set_has_arrow(false);
            pop.set_offset(0, -10);

            let menu_box = GtkBox::new(Orientation::Vertical, 3);
            menu_box.add_css_class("tray-menu-box");
            let tip_owned = anchor_btn.tooltip_text().map(|s| s.to_string()).unwrap_or_else(|| "Tray App".into());
            let hdr = Label::new(Some(if tip_owned.is_empty() { "Tray App" } else { &tip_owned }));
            hdr.add_css_class("tray-menu-hdr");
            hdr.set_xalign(0.0);
            menu_box.append(&hdr);

            let items_scroll_box = GtkBox::new(Orientation::Vertical, 3);
            collect_dbusmenu_items(&root_node, &items_scroll_box, &pop, bus, menu_path, 0);
            if items_scroll_box.first_child().is_some() {
                let sc = gtk4::ScrolledWindow::builder()
                    .hscrollbar_policy(gtk4::PolicyType::Never)
                    .vscrollbar_policy(gtk4::PolicyType::Automatic)
                    .propagate_natural_height(true)
                    .max_content_height(300)
                    .build();
                sc.set_child(Some(&items_scroll_box));
                menu_box.append(&sc);
                pop.set_child(Some(&menu_box));
                pop.popup();
                return;
            }
        }
    }
    invoke_sni(bus, obj_path, "ContextMenu");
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

pub fn build_tray_pill() -> GtkBox {
    ensure_session_dbus();
    let pill = GtkBox::new(Orientation::Horizontal, 2);
    pill.add_css_class("nb-tray-item");
    pill.set_valign(Align::Center);
    pill.set_visible(false);

    let items_map: Rc<RefCell<HashMap<String, (String, String)>>> = Rc::new(RefCell::new(HashMap::new()));
    let rendered: Rc<RefCell<(i32, Vec<TrayItem>)>> = Rc::new(RefCell::new((16, Vec::new())));

    let conn = match gio::bus_get_sync(BusType::Session, gio::Cancellable::NONE) {
        Ok(c) => c,
        Err(_) => return pill,
    };

    if let Ok(node) = gio::DBusNodeInfo::for_xml(WATCHER_XML) {
        if let Some(iface) = node.lookup_interface("org.kde.StatusNotifierWatcher") {
            let map_reg = items_map.clone();
            let _ = conn
                .register_object("/StatusNotifierWatcher", &iface)
                .method_call(move |_c, sender, _p, _i, method, params, invocation| {
                    match method {
                        "RegisterStatusNotifierItem" => {
                            let arg: String = params.child_value(0).get().unwrap_or_default();
                            let (bus, path) = if arg.starts_with('/') {
                                (sender.map(|s| s.to_string()).unwrap_or_default(), arg)
                            } else {
                                (arg, "/StatusNotifierItem".to_string())
                            };
                            if !bus.is_empty() {
                                map_reg.borrow_mut().insert(format!("{}{}", bus, path), (bus, path));
                            }
                            invocation.return_value(None);
                        }
                        "RegisterStatusNotifierHost" => invocation.return_value(None),
                        _ => invocation.return_value(None),
                    }
                })
                .property(|_c, _s, _p, _i, prop| match prop {
                    "RegisteredStatusNotifierItems" => Vec::<String>::new().to_variant(),
                    "IsStatusNotifierHostRegistered" => true.to_variant(),
                    "ProtocolVersion" => 0i32.to_variant(),
                    _ => "".to_variant(),
                })
                .build();
            let _ = gio::bus_own_name_on_connection(
                &conn, "org.kde.StatusNotifierWatcher",
                BusNameOwnerFlags::REPLACE | BusNameOwnerFlags::ALLOW_REPLACEMENT,

                |_conn, _name| {}, |_conn, _name| {},
            );
        }
    }

    let map_disc = items_map.clone();
    conn.signal_subscribe(
        Some("org.freedesktop.DBus"), Some("org.freedesktop.DBus"), Some("NameOwnerChanged"),
        Some("/org/freedesktop/DBus"), None, DBusSignalFlags::NONE,
        move |_c, _s, _p, _i, _sig, params| {
            let name: String = params.child_value(0).get().unwrap_or_default();
            let new_owner: String = params.child_value(2).get().unwrap_or_default();
            if new_owner.is_empty() && !name.is_empty() {
                map_disc.borrow_mut().retain(|_k, (bus, _p)| bus != &name);
            }
        },
    );

    let pill_c = pill.clone();
    glib::timeout_add_local(Duration::from_millis(800), move || {
        let entries: Vec<(String, String)> = items_map.borrow().values().cloned().collect();
        let mut live_items = Vec::new();
        for (bus, path) in entries {
            if let Some(it) = query_item_props(&conn, &bus, &path) { live_items.push(it); }
        }
        live_items.sort_by(|a, b| a.key.cmp(&b.key));
        let cur_sz = read_tray_icon_sz();
        if rendered.borrow().0 != cur_sz || rendered.borrow().1 != live_items {
            *rendered.borrow_mut() = (cur_sz, live_items.clone());
            while let Some(c) = pill_c.first_child() { pill_c.remove(&c); }
            for it in &live_items {
                let b = Button::new();
                b.add_css_class("nb-task-btn");
                b.set_can_focus(false);
                b.set_valign(Align::Center);
                b.set_tooltip_text(Some(&it.title));
                let center = GtkBox::new(Orientation::Horizontal, 0);
                center.set_hexpand(true); center.set_vexpand(true);
                center.set_halign(Align::Center); center.set_valign(Align::Center);
                center.append(&build_real_tray_icon(it, cur_sz));
                b.set_hexpand(true); b.set_vexpand(true);
                b.set_halign(Align::Center); b.set_valign(Align::Center);
                b.set_child(Some(&center));

                let (bus1, path1, menu1, is_menu1) = (it.bus_name.clone(), it.obj_path.clone(), it.menu_path.clone(), it.item_is_menu);
                let btn_l = b.clone();
                b.connect_clicked(move |_btn| {
                    if is_menu1 && !menu1.is_empty() {
                        show_tray_context_menu(&btn_l, &bus1, &path1, &menu1);
                    } else {
                        invoke_sni(&bus1, &path1, "Activate");
                    }
                });

                let (bus2, path2, menu2) = (it.bus_name.clone(), it.obj_path.clone(), it.menu_path.clone());
                let btn_r = b.clone();
                let rclick = GestureClick::new();
                rclick.set_button(3);
                rclick.connect_pressed(move |_g, _n, _x, _y| show_tray_context_menu(&btn_r, &bus2, &path2, &menu2));
                b.add_controller(rclick);
                let card = GtkBox::new(Orientation::Horizontal, 0);
                card.add_css_class("nb-pill");
                card.add_css_class("nb-ring-pill");
                card.set_valign(Align::Center);
                card.set_halign(Align::Center);
                card.append(&b);
                pill_c.append(&card);
            }
        }
        pill_c.set_visible(!live_items.is_empty());
        glib::ControlFlow::Continue
    });
    pill
}
