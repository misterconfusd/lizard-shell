use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, CssProvider, FlowBox, Image as GtkImage, Label, Orientation,
    SelectionMode, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{cell::{Cell, RefCell}, process::Command, rc::Rc, time::Duration};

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
        let (wx, wvx, pr, cl) = (wob_x.clone(), wob_vx.clone(), prov.clone(), cls.clone());
        glib::timeout_add_local(Duration::from_millis(33), move || {
            let x = wx.get();
            let v = wvx.get();
            if x.abs() > 0.05 || v.abs() > 0.05 {
                let nv = (v - 0.26 * x) * 0.68;
                let nx = (x + nv).clamp(-6.0, 6.0);
                wx.set(nx);
                wvx.set(nv);
                pr.load_from_data(&format!(
                    "window.{} .nw-card {{ transform: rotate({:.2}deg) scale(calc(var(--w-scale, 1.0) * {:.3}), calc(var(--w-scale, 1.0) * {:.3})); }} window.{} .nw-inner {{ transform: translate({:.2}px, {:.2}px) rotate({:.2}deg); }}",
                    cl, nx * 0.55, 1.0 + nx.abs() * 0.003, 1.0 - nx.abs() * 0.002,
                    cl, -nx * 0.75, nx.abs() * 0.25, -nx * 0.22
                ));
            } else if x != 0.0 {
                wx.set(0.0);
                wvx.set(0.0);
                pr.load_from_data("");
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
