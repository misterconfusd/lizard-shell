use gtk4::gdk::{Display, Texture};
use gtk4::gdk_pixbuf::{Colorspace, Pixbuf};
use gtk4::gio::{self, BusNameOwnerFlags, BusType, DBusCallFlags, DBusProxyFlags, DBusSignalFlags};
use gtk4::glib::Bytes;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, GestureClick, Image as GtkImage, Label, Orientation, Popover,
    Revealer, RevealerTransitionType, Switch,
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
    pixmap: Option<(i32, i32, Vec<u8>)>,
}

fn extract_argb_pixmap(var: &glib::Variant) -> Option<(i32, i32, Vec<u8>)> {
    let n = var.n_children();
    let mut best: Option<(i32, i32, Vec<u8>)> = None;
    for i in 0..n {
        let entry = var.child_value(i);
        if entry.n_children() < 3 {
            continue;
        }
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
    )
    .ok()?;

    let title = proxy
        .cached_property("Title")
        .and_then(|v| v.get::<String>())
        .filter(|s| !s.is_empty())
        .or_else(|| proxy.cached_property("Id").and_then(|v| v.get::<String>()))
        .unwrap_or_else(|| bus.to_string());

    let icon_name = proxy
        .cached_property("IconName")
        .and_then(|v| v.get::<String>())
        .unwrap_or_default();

    let menu_path = proxy
        .cached_property("Menu")
        .and_then(|v| v.get::<String>())
        .unwrap_or_default();

    let pixmap = proxy
        .cached_property("IconPixmap")
        .and_then(|v| extract_argb_pixmap(&v));

    Some(TrayItem {
        key: format!("{}{}", bus, path),
        bus_name: bus.to_string(),
        obj_path: path.to_string(),
        menu_path,
        title,
        icon_name,
        pixmap,
    })
}

fn read_tray_icon_sz() -> i32 {
    let home = std::env::var("HOME").unwrap_or_default();
    if let Ok(txt) = std::fs::read_to_string(format!("{}/.cache/layout-tuner.conf", home)) {
        for l in txt.lines() { if let Some((k, v)) = l.split_once('=') { if k.trim() == "tray_icon_sz" { if let Ok(n) = v.trim().parse::<i32>() { return n.clamp(12, 28); } } } }
    }
    16
}

fn build_real_tray_icon(it: &TrayItem, sz: i32) -> GtkImage {
    if let Some((w, h, ref rgba)) = it.pixmap {
        let pb = Pixbuf::from_bytes(
            &Bytes::from(rgba),
            Colorspace::Rgb,
            true,
            8,
            w,
            h,
            w * 4,
        );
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
        let low_clean = clean.to_lowercase();
        let low_raw = it.icon_name.to_lowercase();
        let low_title = it.title.to_lowercase();

        for candidate in [&clean, &low_clean, &it.icon_name, &low_raw, &low_title] {
            if !candidate.is_empty() && theme.has_icon(candidate) {
                let img = GtkImage::from_icon_name(candidate);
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
            Some(bus),
            path,
            "org.kde.StatusNotifierItem",
            method,
            Some(&(0i32, 0i32).to_variant()),
            None,
            DBusCallFlags::NO_AUTO_START,
            400,
            gio::Cancellable::NONE,

            |_| {},
        );
    }
}

fn send_dbusmenu_click(bus: &str, menu_path: &str, item_id: i32) {
    if let Ok(conn) = gio::bus_get_sync(BusType::Session, gio::Cancellable::NONE) {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as u32)
            .unwrap_or(0);
        let data = 0i32.to_variant();
        let _ = conn.call(
            Some(bus),
            menu_path,
            "com.canonical.dbusmenu",
            "Event",
            Some(&(item_id, "clicked", data, ts).to_variant()),
            None,
            DBusCallFlags::NO_AUTO_START,
            400,
            gio::Cancellable::NONE,

            |_| {},
        );
    }
}

fn has_visible_children(children_var: &glib::Variant) -> bool {
    for i in 0..children_var.n_children() {
        let cw = children_var.child_value(i);
        let cn = if cw.is_type(glib::VariantTy::VARIANT) { cw.child_value(0) } else { cw };
        if cn.n_children() >= 2 {
            if let Some(d) = cn.child_value(1).get::<glib::VariantDict>() {
                let vis = d.lookup_value("visible", Some(glib::VariantTy::BOOLEAN)).and_then(|v| v.get::<bool>()).unwrap_or(true);
                let lbl = d.lookup_value("label", Some(glib::VariantTy::STRING)).and_then(|v| v.get::<String>()).unwrap_or_default();
                if vis && !lbl.is_empty() { return true; }
            }
        }
    }
    false
}

fn collect_dbusmenu_items(node: &glib::Variant, container: &GtkBox, pop: &Popover, bus: &str, menu_path: &str, depth: usize) {
    if node.n_children() < 3 { return; }
    let id: i32 = node.child_value(0).get().unwrap_or(0);
    let props_var = node.child_value(1);
    let children_var = node.child_value(2);

    let mut label = String::new();
    let mut item_type = String::new();
    let mut toggle_type = String::new();
    let mut toggle_state: i32 = -1;
    let mut enabled = true;
    let mut visible = true;

    if let Some(dict) = props_var.get::<glib::VariantDict>() {
        if let Some(v) = dict.lookup_value("label", Some(glib::VariantTy::STRING)) {
            label = v.get::<String>().unwrap_or_default().replace('_', "");
        }
        if let Some(v) = dict.lookup_value("type", Some(glib::VariantTy::STRING)) {
            item_type = v.get::<String>().unwrap_or_default();
        }
        if let Some(v) = dict.lookup_value("toggle-type", Some(glib::VariantTy::STRING)) {
            toggle_type = v.get::<String>().unwrap_or_default();
        }
        if let Some(v) = dict.lookup_value("toggle-state", Some(glib::VariantTy::INT32)) {
            toggle_state = v.get::<i32>().unwrap_or(-1);
        }
        if let Some(v) = dict.lookup_value("enabled", Some(glib::VariantTy::BOOLEAN)) {
            enabled = v.get::<bool>().unwrap_or(true);
        }
        if let Some(v) = dict.lookup_value("visible", Some(glib::VariantTy::BOOLEAN)) {
            visible = v.get::<bool>().unwrap_or(true);
        }
    }

    if !visible { return; }
    let has_sub = depth > 0 && has_visible_children(&children_var);

    if depth == 0 {
        container.set_spacing(4);
        let mut cur_card = GtkBox::new(Orientation::Vertical, 1);
        cur_card.add_css_class("tray-group-card");
        for i in 0..children_var.n_children() {
            let cw = children_var.child_value(i);
            let cn = if cw.is_type(glib::VariantTy::VARIANT) { cw.child_value(0) } else { cw };
            let mut is_sep = false;
            if cn.n_children() >= 2 {
                if let Some(d) = cn.child_value(1).get::<glib::VariantDict>() {
                    let vis = d.lookup_value("visible", Some(glib::VariantTy::BOOLEAN)).and_then(|v| v.get::<bool>()).unwrap_or(true);
                    let tp = d.lookup_value("type", Some(glib::VariantTy::STRING)).and_then(|v| v.get::<String>()).unwrap_or_default();
                    if vis && tp == "separator" {
                        is_sep = true;
                    }
                }
            }
            if is_sep {
                if cur_card.first_child().is_some() {
                    container.append(&cur_card);
                    cur_card = GtkBox::new(Orientation::Vertical, 1);
                    cur_card.add_css_class("tray-group-card");
                }
            } else {
                collect_dbusmenu_items(&cn, &cur_card, pop, bus, menu_path, 1);
            }
        }
        if cur_card.first_child().is_some() {
            container.append(&cur_card);
        }
        return;
    }

    if item_type == "separator" {
        return;
    } else if !label.is_empty() {
        let is_toggle = (toggle_type == "checkmark" || toggle_type == "radio") && (toggle_state == 0 || toggle_state == 1);
        if is_toggle && !has_sub {
            let row = GtkBox::new(Orientation::Horizontal, 8);
            row.add_css_class("tray-toggle-row");
            row.set_sensitive(enabled);
            let lbl = Label::new(Some(&label));
            lbl.add_css_class("tray-toggle-lbl");
            lbl.set_xalign(0.0);
            lbl.set_hexpand(true);
            lbl.set_max_width_chars(22);
            lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            let sw = Switch::new();
            sw.add_css_class("tray-sw");
            sw.set_active(toggle_state == 1);
            sw.set_valign(Align::Center);
            sw.set_can_focus(false);
            row.append(&lbl);
            row.append(&sw);

            let b_c = bus.to_string();
            let m_c = menu_path.to_string();
            let p_c = pop.clone();
            sw.connect_state_set(move |_, _| {
                p_c.popdown();
                send_dbusmenu_click(&b_c, &m_c, id);
                glib::Propagation::Proceed
            });
            container.append(&row);
            return;
        }

        let btn = Button::new();
        btn.add_css_class("tray-menu-btn");
        if toggle_state == 1 {
            btn.add_css_class("tray-checked");
        }
        btn.set_can_focus(false);
        btn.set_sensitive(enabled);

        let row = GtkBox::new(Orientation::Horizontal, 4);
        let lbl = Label::new(Some(&label));
        lbl.set_xalign(if has_sub { 0.0 } else { 0.5 });
        if !has_sub { lbl.set_halign(Align::Center); }
        lbl.set_hexpand(true);
        lbl.set_max_width_chars(22);
        lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        row.append(&lbl);

        if has_sub {
            let chev = Label::new(Some("▸"));
            chev.set_opacity(0.75);
            row.append(&chev);
            btn.set_child(Some(&row));
            container.append(&btn);

            let rev = Revealer::builder()
                .transition_type(RevealerTransitionType::SlideDown)
                .transition_duration(120)
                .reveal_child(false)
                .build();
            let sub_box = GtkBox::new(Orientation::Vertical, 1);
            sub_box.add_css_class("tray-sub-box");
            for i in 0..children_var.n_children() {
                let cw = children_var.child_value(i);
                let cn = if cw.is_type(glib::VariantTy::VARIANT) { cw.child_value(0) } else { cw };
                collect_dbusmenu_items(&cn, &sub_box, pop, bus, menu_path, depth + 1);
            }
            rev.set_child(Some(&sub_box));
            container.append(&rev);

            let (rev_c, chev_c) = (rev.clone(), chev.clone());
            btn.connect_clicked(move |_| {
                let next = !rev_c.reveals_child();
                rev_c.set_reveal_child(next);
                chev_c.set_text(if next { "▾" } else { "▸" });
            });
            return;
        } else {
            btn.set_child(Some(&row));
            let b_c = bus.to_string();
            let m_c = menu_path.to_string();
            let p_c = pop.clone();
            btn.connect_clicked(move |_| {
                p_c.popdown();
                send_dbusmenu_click(&b_c, &m_c, id);
            });
            container.append(&btn);
        }
    }

    for i in 0..children_var.n_children() {
        let child_wrap = children_var.child_value(i);
        let child_node = if child_wrap.is_type(glib::VariantTy::VARIANT) {
            child_wrap.child_value(0)
        } else {
            child_wrap
        };
        collect_dbusmenu_items(&child_node, container, pop, bus, menu_path, depth + 1);
    }
}

fn show_tray_context_menu(anchor_btn: &Button, bus: &str, obj_path: &str, menu_path: &str) {
    if !menu_path.is_empty() {
        if let Ok(conn) = gio::bus_get_sync(BusType::Session, gio::Cancellable::NONE) {
            let _ = conn.call_sync(
                Some(bus),
                menu_path,
                "com.canonical.dbusmenu",
                "AboutToShow",
                Some(&(0i32).to_variant()),
                None,
                DBusCallFlags::NO_AUTO_START,
250,
gio::Cancellable::NONE,
);
let props: Vec<&str> = vec!["label", "enabled", "visible", "type", "toggle-type", "toggle-state"];
if let Ok(res) = conn.call_sync(
Some(bus),
menu_path,
"com.canonical.dbusmenu",
"GetLayout",
Some(&(0i32, -1i32, props).to_variant()),
None,
DBusCallFlags::NO_AUTO_START,
350,
gio::Cancellable::NONE,
) {
if res.n_children() >= 2 {
let root_node = res.child_value(1);
let pop = Popover::new();
pop.add_css_class("tray-pop");
pop.set_parent(anchor_btn);
pop.set_has_arrow(false);
    pop.set_offset(0, -10);
let menu_box = GtkBox::new(Orientation::Vertical, 5);
menu_box.add_css_class("tray-menu-box");
let tip_owned = anchor_btn.tooltip_text().map(|s| s.to_string()).unwrap_or_else(|| "Tray App".to_string());
let hdr = Label::new(Some(if tip_owned.is_empty() { "Tray App" } else { &tip_owned }));
hdr.add_css_class("tray-menu-hdr");
hdr.set_xalign(0.5);
menu_box.append(&hdr);
collect_dbusmenu_items(&root_node, &menu_box, &pop, bus, menu_path, 0);
if menu_box.first_child().is_some() {
pop.set_child(Some(&menu_box));
pop.popup();
return;
}
}
}
}
}
invoke_sni(bus, obj_path, "ContextMenu");
}
pub fn build_tray_pill() -> GtkBox {
let pill = GtkBox::new(Orientation::Horizontal, 2);
pill.add_css_class("nb-group-pill");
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
let key = format!("{}{}", bus, path);
map_reg.borrow_mut().insert(key, (bus, path));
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
&conn,
"org.kde.StatusNotifierWatcher",
BusNameOwnerFlags::REPLACE | BusNameOwnerFlags::ALLOW_REPLACEMENT,
|_conn, _name| {},
|_conn, _name| {},
);
}
}
let map_disc = items_map.clone();
conn.signal_subscribe(
Some("org.freedesktop.DBus"),
Some("org.freedesktop.DBus"),
Some("NameOwnerChanged"),
Some("/org/freedesktop/DBus"),
None,
DBusSignalFlags::NONE,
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
if let Some(it) = query_item_props(&conn, &bus, &path) {
live_items.push(it);
}
}
live_items.sort_by(|a, b| a.key.cmp(&b.key));
let cur_sz = read_tray_icon_sz();
if rendered.borrow().0 != cur_sz || rendered.borrow().1 != live_items {
*rendered.borrow_mut() = (cur_sz, live_items.clone());
while let Some(c) = pill_c.first_child() {
pill_c.remove(&c);
}
for it in &live_items {
let b = Button::new();
b.add_css_class("nb-task-btn");
b.set_can_focus(false);
b.set_valign(Align::Center);
b.set_tooltip_text(Some(&it.title));
let center = GtkBox::new(Orientation::Horizontal, 0);
center.set_hexpand(true);
center.set_vexpand(true);
center.set_halign(Align::Center);
center.set_valign(Align::Center);
center.append(&build_real_tray_icon(it, cur_sz));
b.set_child(Some(&center));
let (bus1, path1) = (it.bus_name.clone(), it.obj_path.clone());
b.connect_clicked(move |_btn| invoke_sni(&bus1, &path1, "Activate"));
let (bus2, path2, menu2) = (it.bus_name.clone(), it.obj_path.clone(), it.menu_path.clone());
let btn_ref = b.clone();
let rclick = GestureClick::new();
rclick.set_button(3);
rclick.connect_pressed(move |_g, _n, _x, _y| {
show_tray_context_menu(&btn_ref, &bus2, &path2, &menu2);
});
b.add_controller(rclick);
pill_c.append(&b);
}
}
pill_c.set_visible(!live_items.is_empty());
glib::ControlFlow::Continue
});
pill
}
