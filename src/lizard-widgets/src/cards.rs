use crate::theme::{get_kv, load_style, read_matugen, set_kv};
use gtk4::{glib, prelude::*, Application, Box as GtkBox, CssProvider, Label, Orientation, Window};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{cell::{Cell, RefCell}, rc::Rc, time::Duration};

pub fn make_widget_win(
    app: &Application, key: &str, title: &str, ix: i32, iy: i32, w_est: i32, h_est: i32,
    sw: i32, sh: i32, interactive: bool,
) -> (Window, GtkBox, Rc<dyn Fn()>) {
    let win = Window::builder().application(app).decorated(false).resizable(false).build();
    let cls = format!("nw-w-{}", key);
    win.add_css_class("nw-win");
    win.add_css_class(&cls);
    win.init_layer_shell();
    win.set_layer(Layer::Bottom);
    win.set_namespace("lizard-widgets");
    win.set_keyboard_mode(if interactive { KeyboardMode::OnDemand } else { KeyboardMode::None });
    win.set_anchor(Edge::Left, true);
    win.set_anchor(Edge::Top, true);
    win.set_margin(Edge::Left, ix);
    win.set_margin(Edge::Top, iy);

    let prov = CssProvider::new();
    if let Some(d) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(&d, &prov, gtk4::STYLE_PROVIDER_PRIORITY_USER);
    }

    let apply_css = {
        let (pr, cl, k) = (prov.clone(), cls.clone(), key.to_string());
        move |nx: f64| {
            let st = load_style(&k);
            let pal = read_matugen();
            let sx = st.scale * (1.0 + nx.abs() * 0.003);
            let sy = st.scale * (1.0 - nx.abs() * 0.002);
            let no_card = k == "mond";
            let (op, bw, ba) = if no_card { (0.0, 0.0, 0.0) } else { (st.opacity, st.border_w, st.border_a) }; let extra = if no_card { "box-shadow: none; background-image: none;" } else { "" };
            pr.load_from_data(&format!(
                "window.{cl} .nw-card {{ background-color: alpha({bg}, {op:.2}); border: {bw:.2}px solid alpha({brd}, {ba:.2}); border-radius: {rad:.0}px; padding: 12px 14px; transform: rotate({rot:.2}deg) scale({sx:.3}, {sy:.3}); {extra} }}
                 window.{cl} .nw-inner {{ transform: translate({tx:.2}px, {ty:.2}px) rotate({irot:.2}deg); }}",
                cl = cl, bg = pal.bg_hex, op = op, bw = bw, brd = pal.brd_hex, ba = ba,
                rad = st.radius, rot = nx * 0.55, sx = sx, sy = sy, tx = -nx * 0.75, ty = nx.abs() * 0.25, irot = -nx * 0.22
            ));
        }
    };
    apply_css(0.0);

    let card = GtkBox::new(Orientation::Vertical, 6);
    card.add_css_class("nw-card");
    card.set_margin_top(26); card.set_margin_bottom(26); card.set_margin_start(26); card.set_margin_end(26);
    let hdr_opt = if !title.is_empty() {
        let hdr = Label::new(Some(title));
        hdr.add_css_class("nw-hdr"); hdr.set_xalign(0.0);
        card.append(&hdr);
        Some(hdr)
    } else { None };
    let inner = GtkBox::new(Orientation::Vertical, 6);
    inner.add_css_class("nw-inner");
    card.append(&inner);
    win.set_child(Some(&card));

    card.set_size_request(w_est, -1);
    inner.set_hexpand(true);
    let apply_align = {
        let (inn, ho, k) = (inner.clone(), hdr_opt.clone(), key.to_string());
        move || {
            let g_al = get_kv("align", "left");
            let per = get_kv(&format!("{}_align", k), "");
            let val = if per.is_empty() { g_al } else { per };
            let (al, xa) = match val.as_str() {
                "center" => (gtk4::Align::Center, 0.5f32),
                "right"  => (gtk4::Align::End, 1.0f32),
                _        => (gtk4::Align::Start, 0.0f32),
            };
            inn.set_halign(gtk4::Align::Fill);
            if let Some(ref h) = ho {
                h.set_hexpand(true);
                h.set_halign(gtk4::Align::Fill);
                h.set_xalign(xa);
            }
            let mut ch = inn.first_child();
            while let Some(w) = ch {
                w.set_halign(al);
                if let Some(lbl) = w.downcast_ref::<Label>() {
                    lbl.set_halign(gtk4::Align::Fill);
                    lbl.set_xalign(xa);
                }
                if let Some(bx) = w.downcast_ref::<GtkBox>() {
                    bx.set_halign(al);
                }
                ch = w.next_sibling();
            }
        }
    };
    apply_align();

    let pos = Rc::new(RefCell::new((ix, iy)));
    let start = Rc::new(RefCell::new((ix, iy)));
    let last_d = Rc::new(Cell::new((0.0f64, 0.0f64)));
    let wob_x = Rc::new(Cell::new(0.0f64));
    let wob_vx = Rc::new(Cell::new(0.0f64));

    let refresh_fn: Rc<dyn Fn()> = {
        let (ac, aa) = (apply_css.clone(), apply_align);
        Rc::new(move || { ac(0.0); aa(); })
    };

    {
        let (wx, wvx, ac) = (wob_x.clone(), wob_vx.clone(), apply_css);
        glib::timeout_add_local(Duration::from_millis(33), move || {
            let x = wx.get(); let v = wvx.get();
            let wob_on = get_kv("wobble", "1") != "0";
            let mul: f64 = get_kv("wobble_strength", "1.0").parse().unwrap_or(1.0);
            if wob_on && mul > 0.05 && (x.abs() > 0.05 || v.abs() > 0.05) {
                let nv = (v - 0.26 * x) * 0.68;
                let nx = (x + nv).clamp(-6.0, 6.0);
                wx.set(nx); wvx.set(nv);
                ac(nx * mul);
            } else if x != 0.0 || v != 0.0 {
                wx.set(0.0); wvx.set(0.0);
                ac(0.0);
            }
            glib::ControlFlow::Continue
        });
    }

    let drag = gtk4::GestureDrag::new(); drag.set_button(1);
    { let (p, s, ld) = (pos.clone(), start.clone(), last_d.clone()); drag.connect_drag_begin(move |_, _, _| { *s.borrow_mut() = *p.borrow(); ld.set((0.0, 0.0)); }); }
    {
        let (w, p, s, ld, wx, wvx) = (win.clone(), pos.clone(), start.clone(), last_d.clone(), wob_x.clone(), wob_vx.clone());
        drag.connect_drag_update(move |_, dx, dy| {
            let (lx, _) = ld.get(); let vx = dx - lx; ld.set((dx, dy));
            wx.set((wx.get() + vx * 0.14).clamp(-5.0, 5.0));
            wvx.set((wvx.get() + vx * 0.10).clamp(-4.0, 4.0));
            let (sx, sy) = *s.borrow();
            let nx = (sx + dx.round() as i32).clamp(0, (sw - w_est).max(0));
            let ny = (sy + dy.round() as i32).clamp(0, (sh - h_est).max(0));
            *p.borrow_mut() = (nx, ny);
            w.set_margin(Edge::Left, nx); w.set_margin(Edge::Top, ny);
        });
    }
    {
        let (w, p, k) = (win.clone(), pos.clone(), key.to_string());
        drag.connect_drag_end(move |_, _, _| {
            let (mut x, mut y) = *p.borrow();
            if get_kv("snap", "1") != "0" {
                x = ((x + 10) / 20) * 20; y = ((y + 10) / 20) * 20;
                if x < 24 { x = 20; } if y < 24 { y = 20; }
                if (sw - (x + w_est)).abs() < 24 { x = (sw - w_est - 20).max(0); }
                if (sh - (y + h_est)).abs() < 24 { y = (sh - h_est - 20).max(0); }
            }
            *p.borrow_mut() = (x, y);
            w.set_margin(Edge::Left, x); w.set_margin(Edge::Top, y);
            set_kv(&format!("{}_pos", k), &format!("{},{}", x, y));
        });
    }
    win.add_controller(drag);
    (win, inner, refresh_fn)
}
