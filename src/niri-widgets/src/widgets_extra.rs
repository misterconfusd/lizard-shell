use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, CssProvider, FlowBox, Image as GtkImage, Label, Orientation,
    SelectionMode, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{cell::{Cell, RefCell}, process::Command, rc::Rc, time::Duration};

fn read_w_kv(key: &str, def: &str) -> String {
    let p = format!("{}/.config/niri/widgets.conf", std::env::var("HOME").unwrap_or_default());
    std::fs::read_to_string(p).unwrap_or_default().lines()
        .find_map(|l| l.split_once('=').filter(|(a, _)| a.trim() == key).map(|(_, b)| b.trim().to_string()))
        .unwrap_or_else(|| def.to_string())
}
pub fn make_card_win(
    app: &gtk4::Application, key: &str, ix: i32, iy: i32, sw: i32, sh: i32,
    w_est: i32, h_est: i32, snap: Rc<Cell<bool>>, interactive: bool,
    save_fn: fn(&str, &str), snap_fn: fn(i32, i32, bool) -> i32,
) -> Window {
    let win = Window::builder().application(app).decorated(false).resizable(false).build();
    win.add_css_class("nw-win");
    let cls = format!("nw-wob-{}", key.replace('_', "-"));
    win.add_css_class(&cls);
    win.init_layer_shell();
    win.set_layer(Layer::Bottom);
    win.set_namespace("niri-widgets");
    win.set_keyboard_mode(if interactive { KeyboardMode::OnDemand } else { KeyboardMode::None });
    win.set_anchor(Edge::Top, true);
    win.set_anchor(Edge::Left, true);
    win.set_margin(Edge::Left, ix);
    win.set_margin(Edge::Top, iy);

    let prov = CssProvider::new();
    if let Some(d) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(&d, &prov, gtk4::STYLE_PROVIDER_PRIORITY_USER);
    }

    let pos = Rc::new(RefCell::new((ix, iy)));
    let start = Rc::new(RefCell::new((ix, iy)));
    let last_d = Rc::new(Cell::new((0.0f64, 0.0f64)));
    let wob_x = Rc::new(Cell::new(0.0f64));
    let wob_vx = Rc::new(Cell::new(0.0f64));

    {
        let w_prefix = key.trim_end_matches("_pos").to_string();
        let (wx, wvx, pr, cl, wp) = (wob_x.clone(), wob_vx.clone(), prov.clone(), cls.clone(), w_prefix);
        let tick = Cell::new(14u32);
        glib::timeout_add_local(Duration::from_millis(33), move || {
            let x = wx.get();
            let v = wvx.get();
            let t = tick.get().wrapping_add(1);
            tick.set(t);
            let wob_on = read_w_kv("wobble", "1") != "0";
            let wob_mul: f64 = read_w_kv("wobble_strength", "1.0").parse().unwrap_or(1.0);
            let wob_active = wob_on && wob_mul > 0.05 && (x.abs() > 0.05 || v.abs() > 0.05);
            if wob_active || (t % 15 == 0) {
                let nx = if wob_active {
                    let nv = (v - 0.26 * x) * 0.68;
                    let nx = (x + nv).clamp(-6.0, 6.0);
                    wx.set(nx); wvx.set(nv); nx * wob_mul
                } else { wx.set(0.0); wvx.set(0.0); 0.0 };
                let g_op: f64 = read_w_kv("opacity", "0.86").parse().unwrap_or(0.86);
                let g_rad: f64 = read_w_kv("radius", "18").parse().unwrap_or(18.0);
                let g_bw: f64 = read_w_kv("border_w", "1.1").parse().unwrap_or(1.1);
                let g_ba: f64 = read_w_kv("border_a", "0.30").parse().unwrap_or(0.30);
                let sc: f64 = read_w_kv(&format!("{}_scale", wp), "1.0").parse().unwrap_or(1.0);
                let op: f64 = read_w_kv(&format!("{}_op", wp), &g_op.to_string()).parse().unwrap_or(g_op);
                let rad: f64 = read_w_kv(&format!("{}_rad", wp), &g_rad.to_string()).parse().unwrap_or(g_rad);
                let bw: f64 = read_w_kv(&format!("{}_bw", wp), &g_bw.to_string()).parse().unwrap_or(g_bw);
                let ba: f64 = read_w_kv(&format!("{}_ba", wp), &g_ba.to_string()).parse().unwrap_or(g_ba);
                let (bg, _, acc, _, _) = crate::read_palette();
                let sx = sc * (1.0 + nx.abs() * 0.003);
                let sy = sc * (1.0 - nx.abs() * 0.002);
                pr.load_from_data(&format!(
                    "window.{} .nw-card {{ background-color: alpha({}, {:.2}); border: {:.2}px solid alpha({}, {:.2}); border-radius: {:.0}px; transform: rotate({:.2}deg) scale({:.3}, {:.3}); }} window.{} .nw-inner {{ transform: translate({:.2}px, {:.2}px) rotate({:.2}deg); }}",
                    cl, bg, op, bw, acc, ba, rad, nx * 0.55, sx, sy,
                    cl, -nx * 0.75, nx.abs() * 0.25, -nx * 0.22
                ));
            }
            glib::ControlFlow::Continue
        });
    }

    let drag = gtk4::GestureDrag::new();
    drag.set_button(1);
    {
        let (p, s, ld) = (pos.clone(), start.clone(), last_d.clone());
        drag.connect_drag_begin(move |_, _, _| { *s.borrow_mut() = *p.borrow(); ld.set((0.0, 0.0)); });
    }
    {
        let (w, p, s, ld, wx, wvx) = (win.clone(), pos.clone(), start.clone(), last_d.clone(), wob_x.clone(), wob_vx.clone());
        drag.connect_drag_update(move |_, dx, dy| {
            let (lx, _) = ld.get();
            let vx = dx - lx;
            ld.set((dx, dy));
            wx.set((wx.get() + vx * 0.14).clamp(-5.0, 5.0));
            wvx.set((wvx.get() + vx * 0.10).clamp(-4.0, 4.0));
            let (sx, sy) = *s.borrow();
            let nx = (sx + dx.round() as i32).clamp(0, (sw - w_est).max(0));
            let ny = (sy + dy.round() as i32).clamp(0, (sh - h_est).max(0));
            *p.borrow_mut() = (nx, ny);
            w.set_margin(Edge::Left, nx);
            w.set_margin(Edge::Top, ny);
        });
    }
    {
        let (w, p, sn) = (win.clone(), pos.clone(), snap);
        let ks = key.to_string();
        drag.connect_drag_end(move |_, _, _| {
            let (cx, cy) = *p.borrow();
            let nx = snap_fn(cx, sw - w_est, sn.get());
            let ny = snap_fn(cy, sh - h_est, sn.get());
            *p.borrow_mut() = (nx, ny);
            w.set_margin(Edge::Left, nx);
            w.set_margin(Edge::Top, ny);
            save_fn(&ks, &format!("{},{}", nx, ny));
        });
    }
    win.add_controller(drag);
    win
}

pub fn build_app_folder(win: &Window) {
    let card = GtkBox::new(Orientation::Vertical, 8);
    card.add_css_class("nw-card"); card.set_margin_top(28); card.set_margin_bottom(28); card.set_margin_start(28); card.set_margin_end(28);
    card.set_size_request(234, 240);

    let hdr = Label::new(Some("APPS FOLDER"));
    hdr.add_css_class("nw-hdr");
    hdr.set_xalign(0.0);
    card.append(&hdr);

    let flow = FlowBox::new();
    flow.set_max_children_per_line(3);
    flow.set_min_children_per_line(3);
    flow.set_selection_mode(SelectionMode::None);
    flow.set_row_spacing(8);
    flow.set_column_spacing(8);

    let apps = [
        ("utilities-terminal", "Term", "foot"),
        ("brave-browser", "Brave", "brave"),
        ("system-file-manager", "Files", "thunar"),
        ("preferences-system", "Settings", "mocha-settings"),
        ("utilities-system-monitor", "Btop", "foot -e btop"),
        ("accessories-text-editor", "Code", "code"),
        ("multimedia-volume-control", "Audio", "pavucontrol"),
        ("network-wireless", "Wi-Fi", "control-center"),
        ("applications-graphics", "Shots", "niri-shot"),
    ];

    for (icon, name, cmd) in apps {
        let btn = Button::new();
        btn.add_css_class("nw-app-tile");
        btn.set_size_request(60, 60);
        let vb = GtkBox::new(Orientation::Vertical, 3);
        vb.set_halign(Align::Center);
        vb.set_valign(Align::Center);
        let img = GtkImage::from_icon_name(icon);
        img.set_pixel_size(26);
        let lbl = Label::new(Some(name));
        lbl.add_css_class("nw-app-lbl");
        vb.append(&img);
        vb.append(&lbl);
        btn.set_child(Some(&vb));
        let c_str = cmd.to_string();
        btn.connect_clicked(move |_| {
            let _ = Command::new("sh").args(["-c", &format!("setsid -f {} >/dev/null 2>&1", c_str)]).spawn();
        });
        flow.insert(&btn, -1);
    }
    let inner = GtkBox::new(Orientation::Vertical, 0); inner.add_css_class("nw-inner"); inner.append(&flow); card.append(&inner);
    win.set_child(Some(&card));
}
