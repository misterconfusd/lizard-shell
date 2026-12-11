use gtk4::gdk::{Display, Texture};
use gtk4::gdk_pixbuf::{Colorspace, Pixbuf};
use gtk4::gio::{self, BusNameOwnerFlags, BusType, DBusCallFlags, DBusProxyFlags, DBusSignalFlags};
use gtk4::glib::Bytes;
use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, GestureClick, Image as GtkImage, Orientation};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::Path,
    rc::Rc,
    time::Duration,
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

    let pixmap = proxy
        .cached_property("IconPixmap")
        .and_then(|v| extract_argb_pixmap(&v));

    Some(TrayItem {
        key: format!("{}{}", bus, path),
        bus_name: bus.to_string(),
        obj_path: path.to_string(),
        title,
        icon_name,
        pixmap,
    })
}

fn build_real_tray_icon(it: &TrayItem) -> GtkImage {
    // 1. Prefer custom runtime ARGB32 IconPixmap (real app icon/badge) if provided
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
        img.set_pixel_size(16);
        return img;
    }

    // 2. Direct file path icon
    if !it.icon_name.is_empty() && it.icon_name.starts_with('/') && Path::new(&it.icon_name).exists() {
        let img = GtkImage::from_file(&it.icon_name);
        img.set_pixel_size(16);
        return img;
    }

    // 3. Full-color icon theme lookup (stripping `-symbolic` first if a colored version exists)
    if let Some(disp) = Display::default() {
        let theme = gtk4::IconTheme::for_display(&disp);
        let clean = it.icon_name.trim_end_matches("-symbolic").to_string();
        let low_clean = clean.to_lowercase();
        let low_raw = it.icon_name.to_lowercase();
        let low_title = it.title.to_lowercase();

        for candidate in [&clean, &low_clean, &it.icon_name, &low_raw, &low_title] {
            if !candidate.is_empty() && theme.has_icon(candidate) {
                let img = GtkImage::from_icon_name(candidate);
                img.set_pixel_size(16);
                return img;
            }
        }
    }

    let img = GtkImage::from_icon_name("application-x-executable");
    img.set_pixel_size(16);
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

pub fn build_tray_pill() -> GtkBox {
    let pill = GtkBox::new(Orientation::Horizontal, 2);
    pill.add_css_class("nb-group-pill");
    pill.set_valign(Align::Center);
    pill.set_visible(false);

    let items_map: Rc<RefCell<HashMap<String, (String, String)>>> = Rc::new(RefCell::new(HashMap::new()));
    let rendered: Rc<RefCell<Vec<TrayItem>>> = Rc::new(RefCell::new(Vec::new()));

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

                |_, _| {},
                |_, _| {},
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
                map_disc.borrow_mut().retain(|_, (bus, _)| bus != &name);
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

        if *rendered.borrow() != live_items {
            *rendered.borrow_mut() = live_items.clone();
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
center.append(&build_real_tray_icon(it));
b.set_child(Some(&center));
let (bus1, path1) = (it.bus_name.clone(), it.obj_path.clone());
b.connect_clicked(move |_btn| invoke_sni(&bus1, &path1, "Activate"));
let (bus2, path2) = (it.bus_name.clone(), it.obj_path.clone());
let rclick = GestureClick::new();
rclick.set_button(3);
rclick.connect_pressed(move |_g, _n, _x, _y| invoke_sni(&bus2, &path2, "ContextMenu"));
b.add_controller(rclick);
pill_c.append(&b);
}
}
pill_c.set_visible(!live_items.is_empty());
glib::ControlFlow::Continue
});
pill
}
