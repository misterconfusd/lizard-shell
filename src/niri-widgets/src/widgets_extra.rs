use crate::theme::{get_kv, load_style, read_matugen};
use gtk4::{
    glib, prelude::*, Application, Box as GtkBox, Button, CssProvider, FlowBox, Image, Label,
    Orientation, SelectionMode, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{cell::{Cell, RefCell}, fs, process::Command, rc::Rc, time::Duration};

pub fn make_card_win(
    app: &Application, key: &str, ix: i32, iy: i32, sw: i32, sh: i32, w_est: i32, h_est: i32,
    snap: Rc<Cell<bool>>, interactive: bool,
) -> Window {
    let win = Window::builder().application(app).decorated(false).resizable(false).build();
    let prefix = key.trim_end_matches("_pos").to_string();
    let cls = format!("nw-wob-{}", prefix);
    win.add_css_class("nw-win");
    win.add_css_class(&cls);
    win.init_layer_shell();
    win.set_layer(Layer::Bottom);
    win.set_namespace("niri-widgets");
    win.set_keyboard_mode(if interactive { KeyboardMode::OnDemand } else { KeyboardMode::None });
    win.set_anchor(Edge::Left, true);
    win.set_anchor(Edge::Top, true);
    win.set_margin(Edge::Left, ix);
    win.set_margin(Edge::Top, iy);

    let prov = CssProvider::new();
    if let Some(d) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(&d, &prov, gtk4::STYLE_PROVIDER_PRIORITY_USER);
    }

    let render_css = |pr: &CssProvider, cl: &str, pfx: &str, nx: f64| {
        let st = load_style(pfx);
        let pal = read_matugen();
        let sx = st.scale * (1.0 + nx.abs() * 0.003);
        let sy = st.scale * (1.0 - nx.abs() * 0.002);
        pr.load_from_data(&format!(
            "window.{cl} .nw-card {{ background-color: alpha({bg}, {op:.2}); border: {bw:.2}px solid alpha({acc}, {ba:.2}); border-radius: {rad:.0}px; padding: 12px 14px; transform: rotate({rot:.2}deg) scale({sx:.3}, {sy:.3}); }}
             window.{cl} .nw-inner {{ transform: translate({tx:.2}px, {ty:.2}px) rotate({irot:.2}deg); }}",
            cl = cl, bg = pal.bg_hex, op = st.opacity, bw = st.border_w, acc = pal.acc_hex, ba = st.border_a,
            rad = st.radius, rot = nx * 0.55, sx = sx, sy = sy, tx = -nx * 0.75, ty = nx.abs() * 0.25, irot = -nx * 0.22
        ));
    };
    render_css(&prov, &cls, &prefix, 0.0);

    let pos = Rc::new(RefCell::new((ix, iy)));
    let start = Rc::new(RefCell::new((ix, iy)));
    let last_d = Rc::new(Cell::new((0.0f64, 0.0f64)));
    let wob_x = Rc::new(Cell::new(0.0f64));
    let wob_vx = Rc::new(Cell::new(0.0f64));

    {
        let (wx, wvx, pr, cl, pfx) = (wob_x.clone(), wob_vx.clone(), prov.clone(), cls.clone(), prefix.clone());
        let tick = Cell::new(0u32);
        glib::timeout_add_local(Duration::from_millis(33), move || {
            let x = wx.get();
            let v = wvx.get();
            let t = tick.get().wrapping_add(1);
            tick.set(t);
            let wob_on = get_kv("wobble", "1") != "0";
            let wob_mul: f64 = get_kv("wobble_strength", "1.0").parse().unwrap_or(1.0);
            let active = wob_on && wob_mul > 0.05 && (x.abs() > 0.05 || v.abs() > 0.05);
            if active || (t % 20 == 0) {
                let nx = if active {
                    let nv = (v - 0.26 * x) * 0.68;
                    let nx = (x + nv).clamp(-6.0, 6.0);
                    wx.set(nx); wvx.set(nv); nx * wob_mul
                } else { wx.set(0.0); wvx.set(0.0); 0.0 };
                render_css(&pr, &cl, &pfx, nx);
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
            let (mut x, mut y) = *p.borrow();
            if sn.get() {
                x = ((x + 10) / 20) * 20;
                y = ((y + 10) / 20) * 20;
                if x < 24 { x = 20; }
                if y < 24 { y = 20; }
                if (sw - (x + w_est)).abs() < 24 { x = (sw - w_est - 20).max(0); }
                if (sh - (y + h_est)).abs() < 24 { y = (sh - h_est - 20).max(0); }
            }
            *p.borrow_mut() = (x, y);
            w.set_margin(Edge::Left, x);
            w.set_margin(Edge::Top, y);
            crate::theme::set_kv(&ks, &format!("{},{}", x, y));
        });
    }
    win.add_controller(drag);
    win
}

pub fn build_app_folder(win: &Window) {
    let card = GtkBox::new(Orientation::Vertical, 6);
    card.add_css_class("nw-card");
    card.set_margin_top(28); card.set_margin_bottom(28); card.set_margin_start(28); card.set_margin_end(28);
    let hdr = Label::new(Some("APPS FOLDER"));
    hdr.add_css_class("nw-hdr"); hdr.set_xalign(0.0);
    card.append(&hdr);

    let flow = FlowBox::new();
    flow.set_max_children_per_line(3);
    flow.set_min_children_per_line(3);
    flow.set_selection_mode(SelectionMode::None);
    flow.set_row_spacing(6);
    flow.set_column_spacing(6);

    let cfg_apps = format!("{}/.config/niri/widget_apps.txt", std::env::var("HOME").unwrap_or_default());
    if !std::path::Path::new(&cfg_apps).exists() {
        let _ = fs::write(&cfg_apps, "Term|utilities-terminal|foot\nBrave|brave-browser|brave\nFiles|system-file-manager|thunar\nSettings|preferences-system|mocha-settings\nBtop|utilities-system-monitor|foot -e btop\nCode|visual-studio-code|code\nAudio|multimedia-volume-control|pavucontrol\nWi-Fi|network-wireless|control-center\nShots|applets-screenshooter|niri-shot\n");
    }
    let raw = fs::read_to_string(&cfg_apps).unwrap_or_default();
    for line in raw.lines().take(9) {
        let p: Vec<&str> = line.split('|').collect();
        if p.len() < 3 { continue; }
        let (name, icon_n, cmd) = (p[0].trim(), p[1].trim(), p[2].trim().to_string());
        let btn = Button::new();
        btn.add_css_class("nw-app-tile");
        btn.set_size_request(56, 56);
        let bx = GtkBox::new(Orientation::Vertical, 2);
        bx.set_halign(gtk4::Align::Center); bx.set_valign(gtk4::Align::Center);
        let img = Image::from_icon_name(icon_n);
        img.set_pixel_size(24);
        let lbl = Label::new(Some(name));
        lbl.add_css_class("nw-app-lbl");
        bx.append(&img); bx.append(&lbl);
        btn.set_child(Some(&bx));
        btn.connect_clicked(move |_| {
            let _ = Command::new("sh").args(["-c", &format!("setsid -f {} >/dev/null 2>&1", cmd)]).spawn();
        });
        flow.insert(&btn, -1);
    }
    let inner = GtkBox::new(Orientation::Vertical, 0);
    inner.add_css_class("nw-inner");
    inner.append(&flow);
    card.append(&inner);
    win.set_child(Some(&card));
}
