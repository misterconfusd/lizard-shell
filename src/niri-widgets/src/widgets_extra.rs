use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, Entry, FlowBox, Image as GtkImage, Label, Orientation,
    ScrolledWindow, SelectionMode, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{cell::{Cell, RefCell}, env, fs, process::Command, rc::Rc};

pub fn make_card_win(
    app: &gtk4::Application, key: &str, ix: i32, iy: i32, sw: i32, sh: i32,
    w_est: i32, h_est: i32, snap: Rc<Cell<bool>>, interactive: bool,
    save_fn: fn(&str, &str), snap_fn: fn(i32, i32, bool) -> i32,
) -> Window {
    let win = Window::builder().application(app).decorated(false).resizable(false).build();
    win.add_css_class("nw-win");
    win.init_layer_shell();
    win.set_layer(Layer::Bottom);
    win.set_namespace("niri-widgets");
    win.set_keyboard_mode(if interactive { KeyboardMode::OnDemand } else { KeyboardMode::None });
    win.set_anchor(Edge::Top, true);
    win.set_anchor(Edge::Left, true);
    win.set_margin(Edge::Left, ix);
    win.set_margin(Edge::Top, iy);

    let pos = Rc::new(RefCell::new((ix, iy)));
    let start = Rc::new(RefCell::new((ix, iy)));
    let drag = gtk4::GestureDrag::new();
    drag.set_button(1);
    { let (p, s) = (pos.clone(), start.clone()); drag.connect_drag_begin(move |_, _, _| { *s.borrow_mut() = *p.borrow(); }); }
    {
        let (w, p, s, sn) = (win.clone(), pos.clone(), start.clone(), snap);
        drag.connect_drag_update(move |_, dx, dy| {
            let (sx, sy) = *s.borrow();
            let nx = snap_fn(sx + dx.round() as i32, sw - w_est, sn.get());
            let ny = snap_fn(sy + dy.round() as i32, sh - h_est, sn.get());
            *p.borrow_mut() = (nx, ny);
            w.set_margin(Edge::Left, nx);
            w.set_margin(Edge::Top, ny);
        });
    }
    {
        let p = pos.clone();
        let ks = key.to_string();
        drag.connect_drag_end(move |_, _, _| {
            let (nx, ny) = *p.borrow();
            save_fn(&ks, &format!("{},{}", nx, ny));
        });
    }
    win.add_controller(drag);
    win
}

pub fn build_app_folder(win: &Window) {
    let card = GtkBox::new(Orientation::Vertical, 8);
    card.add_css_class("nw-card");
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
            let _ = Command::new("sh").args(["-c", &format!("nohup {} >/dev/null 2>&1 &", c_str)]).spawn();
        });
        flow.insert(&btn, -1);
    }
    card.append(&flow);
    win.set_child(Some(&card));
}
