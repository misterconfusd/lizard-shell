use gtk4::gdk::Display;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CssProvider, EventControllerMotion, GestureClick,
    Orientation, Revealer, RevealerTransitionType, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::{Cell, RefCell},
    fs,
    process::{Command, Stdio},
    rc::Rc,
    time::Duration,
};

fn niri_action(action: &str) {
    let _ = Command::new("niri").args(["msg", "action", action]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn spawn_sh(cmd: &str) {
    let _ = Command::new("bash").args(["-c", cmd]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn read_colors() -> (String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let (mut bg, mut fg, mut acc, mut brd) = ("#100d14".into(), "#e8e0ea".into(), "#dbb8ff".into(), "#424655".into());
    if let Ok(txt) = fs::read_to_string(format!("{}/.config/waybar/colors.css", home)) {
        for line in txt.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                if let Some(idx) = line.find('#') {
                    let hex: String = line[idx..].chars().take(7).collect();
                    if hex.len() == 7 {
                        match p[1] { "base" | "bg" => bg = hex, "text" => fg = hex, "blue" => acc = hex, "border" => brd = hex, _ => {} }
                    }
                }
            }
        }
    }
    (bg, fg, acc, brd)
}

#[derive(Clone, Copy, PartialEq)]
struct DotCfg {
    enabled: bool,
    knob_sz: i32,
    btn_sz: i32,
}

fn read_dot_cfg() -> DotCfg {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut cfg = DotCfg { enabled: true, knob_sz: 32, btn_sz: 28 };
    if let Ok(txt) = fs::read_to_string(format!("{}/.cache/layout-tuner.conf", home)) {
        for l in txt.lines() {
            if let Some((k, v)) = l.split_once('=') {
                let val = v.trim();
                match k.trim() {
                    "titlebars" => cfg.enabled = val == "true",
                    "dot_size" => if let Ok(n) = val.parse::<i32>() { cfg.knob_sz = n.clamp(24, 44); },
                    "dot_btn" => if let Ok(n) = val.parse::<i32>() { cfg.btn_sz = n.clamp(22, 38); },
                    _ => {}
                }
            }
        }
    }
    cfg
}

fn load_pos() -> (i32, i32) {
    let home = std::env::var("HOME").unwrap_or_default();
    if let Ok(txt) = fs::read_to_string(format!("{}/.cache/niri-dot-xy.pos", home)) {
        if let Some((x, y)) = txt.trim().split_once(',') {
            if let (Ok(lx), Ok(ty)) = (x.parse::<i32>(), y.parse::<i32>()) {
                return (lx.clamp(6, 1550), ty.clamp(6, 810));
            }
        }
    }
    (1548, 800)
}

fn save_pos(lx: i32, ty: i32) {
    let home = std::env::var("HOME").unwrap_or_default();
    let _ = fs::write(format!("{}/.cache/niri-dot-xy.pos", home), format!("{},{}", lx, ty));
}

fn main() {
    if std::env::var("GSK_RENDERER").is_err() {
        unsafe { std::env::set_var("GSK_RENDERER", "cairo"); }
    }
    let app = Application::builder()
        .application_id("local.niri.floatingdot")
        .flags(ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(|app| {
        let display = Display::default().unwrap();
        let provider = CssProvider::new();
        gtk4::style_context_add_provider_for_display(&display, &provider, gtk4::STYLE_PROVIDER_PRIORITY_USER + 30);

        let reload_style = {
            let prov = provider.clone();
            move |dcfg: DotCfg| {
                let (bg, fg, acc, brd) = read_colors();
                let core_sz = (dcfg.knob_sz / 3).max(8);
                let css = format!(
                    "window.dot-win {{ background: transparent; }}
                     .dot-pill {{ background-color: {}; border: 2px solid {}; border-radius: 999px; padding: 3px; }}
                     .dot-knob {{ min-width: {}px; max-width: {}px; min-height: {}px; max-height: {}px; border-radius: 999px; background-color: rgba(255,255,255,0.06); }}
                     .dot-core {{ min-width: {}px; max-width: {}px; min-height: {}px; max-height: {}px; border-radius: 999px; background-color: {}; }}
                     .dot-acts {{ margin-right: 4px; }}
                     button.dot-btn {{ min-width: {}px; max-width: {}px; min-height: {}px; max-height: {}px; padding: 0; margin: 0; border-radius: 999px; border: none; background-color: rgba(255,255,255,0.08); color: {}; font-family: 'JetBrainsMono Nerd Font'; font-size: 9pt; }}
                     button.dot-btn label {{ padding: 0; margin: 0; min-width: 0; min-height: 0; }}
                     button.dot-btn:hover {{ background-color: {}; color: {}; }}
                     button.dot-cls:hover {{ background-color: #f38ba8; color: #11111b; }}",
                    bg, brd,
                    dcfg.knob_sz, dcfg.knob_sz, dcfg.knob_sz, dcfg.knob_sz,
                    core_sz, core_sz, core_sz, core_sz, acc,
                    dcfg.btn_sz, dcfg.btn_sz, dcfg.btn_sz, dcfg.btn_sz, fg,
                    acc, bg
                );
                prov.load_from_data(&css);
            }
        };

        let init_dcfg = read_dot_cfg();
        if !init_dcfg.enabled {
            app.quit();
            return;
        }
        reload_style(init_dcfg);

        let (init_x, init_y) = load_pos();
        // Compact window sized strictly to the pill (clickable area = ONLY the dot/pill!)
        let win = Window::builder().application(app).title("Quick Action Pill").resizable(false).build();
        win.add_css_class("dot-win");
        win.init_layer_shell();
        win.set_layer(Layer::Top);
        win.set_namespace("niri-action-dot");
        win.set_keyboard_mode(KeyboardMode::None);
        win.set_anchor(Edge::Left, true);
        win.set_anchor(Edge::Top, true);
        win.set_margin(Edge::Left, init_x);
        win.set_margin(Edge::Top, init_y);
        win.set_exclusive_zone(-1);

        // Full-screen invisible drag catcher activated ONLY while dragging (prevents window-shift feedback loop!)
        let drag_pad = Window::builder().application(app).title("Drag Surface").build();
        drag_pad.add_css_class("dot-win");
        drag_pad.init_layer_shell();
        drag_pad.set_layer(Layer::Overlay);
        drag_pad.set_namespace("niri-dot-dragpad");
        drag_pad.set_keyboard_mode(KeyboardMode::None);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            drag_pad.set_anchor(edge, true);
        }
        drag_pad.set_exclusive_zone(-1);

        let pill = GtkBox::new(Orientation::Horizontal, 0);
        pill.add_css_class("dot-pill");
        pill.set_halign(Align::Start);
        pill.set_valign(Align::Start);

        let rev = Revealer::builder()
            .transition_type(RevealerTransitionType::SlideLeft)
            .transition_duration(140)
            .reveal_child(false)
            .build();

        let acts = GtkBox::new(Orientation::Horizontal, 4);
        acts.add_css_class("dot-acts");

        let mk_btn = |ico: &str, tip: &str, cls: Option<&str>| -> Button {
            let b = Button::with_label(ico);
            b.add_css_class("dot-btn");
            if let Some(c) = cls { b.add_css_class(c); }
            b.set_tooltip_text(Some(tip));
            b
        };

        let r1 = rev.clone();
        let b_flt = mk_btn("", "Float / Tile", None);
        b_flt.connect_clicked(move |_| { r1.set_reveal_child(false); niri_action("toggle-window-floating"); });

        let r2 = rev.clone();
        let b_ctr = mk_btn("", "Center Window", None);
        b_ctr.connect_clicked(move |_| { r2.set_reveal_child(false); niri_action("center-column"); });

        let r3 = rev.clone();
        let b_sht = mk_btn("", "Screenshot Area", None);
        b_sht.connect_clicked(move |_| { r3.set_reveal_child(false); spawn_sh("sleep 0.15 && grim -g \"$(slurp)\" - | wl-copy && notify-send 'Screenshot' 'Copied to clipboard'"); });

        let r4 = rev.clone();
        let b_cls = mk_btn("", "Close Window", Some("dot-cls"));
        b_cls.connect_clicked(move |_| { r4.set_reveal_child(false); niri_action("close-window"); });

        acts.append(&b_flt);
        acts.append(&b_ctr);
        acts.append(&b_sht);
        acts.append(&b_cls);
        rev.set_child(Some(&acts));

        let knob = GtkBox::new(Orientation::Horizontal, 0);
        knob.add_css_class("dot-knob");
        let core = GtkBox::new(Orientation::Horizontal, 0);
        core.add_css_class("dot-core");
        core.set_halign(Align::Center);
        core.set_valign(Align::Center);
        core.set_hexpand(true);
        core.set_vexpand(true);
        knob.append(&core);

        let cur_x = Rc::new(Cell::new(init_x));
        let cur_y = Rc::new(Cell::new(init_y));
        let start_win = Rc::new(Cell::new((init_x, init_y)));
        let start_ptr = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
        let moved = Rc::new(Cell::new(false));
        let dragging = Rc::new(Cell::new(false));

        // Pressing on the knob opens the stationary full-screen drag_pad so pointer coords never jitter!
        let click = GestureClick::new();
        let (dg1, mv1, sw1, sp1, cx1, cy1, dp1) = (dragging.clone(), moved.clone(), start_win.clone(), start_ptr.clone(), cur_x.clone(), cur_y.clone(), drag_pad.clone());
        click.connect_pressed(move |_, _, x, y| {
            dg1.set(true);
            mv1.set(false);
            sw1.set((cx1.get(), cy1.get()));
            sp1.set((cx1.get() as f64 + x + 5.0, cy1.get() as f64 + y + 5.0));
            dp1.set_visible(true);
            dp1.present();
        });

let (dg2, mv2, cx2, cy2, dp2, rev_t) = (dragging.clone(), moved.clone(), cur_x.clone(), cur_y.clone(), drag_pad.clone(), rev.clone());
click.connect_released(move |_, _, _, _| {
dg2.set(false);
dp2.set_visible(false);
if mv2.get() {
save_pos(cx2.get(), cy2.get());
} else {
rev_t.set_reveal_child(!rev_t.reveals_child());
}
});
knob.add_controller(click);
// Track stationary screen-space cursor on drag_pad
let pad_motion = EventControllerMotion::new();
let (dg3, mv3, sw3, sp3, cx3, cy3, w_m) = (dragging.clone(), moved.clone(), start_win.clone(), start_ptr.clone(), cur_x.clone(), cur_y.clone(), win.clone());
pad_motion.connect_motion(move |_, rx, ry| {
if dg3.get() {
let (px, py) = sp3.get();
let dx = rx - px;
let dy = ry - py;
if dx.abs() > 4.0 || dy.abs() > 4.0 {
mv3.set(true);
}
if mv3.get() {
let (wx, wy) = sw3.get();
let nx = (wx + dx.round() as i32).clamp(4, 1555);
let ny = (wy + dy.round() as i32).clamp(4, 815);
cx3.set(nx);
cy3.set(ny);
w_m.set_margin(Edge::Left, nx);
w_m.set_margin(Edge::Top, ny);
}
}
});
drag_pad.add_controller(pad_motion);
let pad_rel = GestureClick::new();
let (dg4, mv4, cx4, cy4, dp4, rev_t2) = (dragging.clone(), moved.clone(), cur_x.clone(), cur_y.clone(), drag_pad.clone(), rev.clone());
pad_rel.connect_released(move |_, _, _, _| {
if dg4.replace(false) {
dp4.set_visible(false);
if mv4.get() {
save_pos(cx4.get(), cy4.get());
} else {
rev_t2.set_reveal_child(!rev_t2.reveals_child());
}
}
});
drag_pad.add_controller(pad_rel);
pill.append(&rev);
pill.append(&knob);
win.set_child(Some(&pill));
let last_colors = Rc::new(RefCell::new(read_colors()));
let dcfg_state = Rc::new(Cell::new(init_dcfg));
let app_exit = app.clone();
glib::timeout_add_local(Duration::from_millis(250), move || {
let new_dc = read_dot_cfg();
if !new_dc.enabled {
app_exit.quit();
return glib::ControlFlow::Break;
}
let cur_col = read_colors();
if *last_colors.borrow() != cur_col || dcfg_state.get() != new_dc {
*last_colors.borrow_mut() = cur_col;
dcfg_state.set(new_dc);
reload_style(new_dc);
}
glib::ControlFlow::Continue
});
win.present();
});
app.run();
}
