use gtk4::gdk::Display;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CheckButton, CssProvider, DropDown,
    EventControllerKey, GestureClick, Grid, Label, Orientation, Scale, Stack, StackSwitcher,
    StackTransitionType, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::{Cell, RefCell},
    fs,
    process::{Command, Stdio},
    rc::Rc,
    time::Duration,
};

const STATIC_CSS: &str = "
window.lt-backdrop { background-color: rgba(0, 0, 0, 0.28); }
.lt-win { border-radius: 14px; padding: 18px; }
.lt-title { font-weight: bold; font-size: 12pt; }
.lt-sub { font-size: 8.2pt; opacity: 0.65; }
.lt-card { background-color: rgba(255, 255, 255, 0.06); border-radius: 12px; padding: 14px 16px; }
.lt-sec { font-weight: bold; font-size: 9pt; opacity: 0.8; margin-top: 4px; }
.lt-val { font-weight: bold; min-width: 48px; }
.lt-btn { background-color: rgba(255, 255, 255, 0.09); border-radius: 8px; padding: 7px 14px; border: none; font-weight: bold; }
.lt-btn:hover { background-color: rgba(255, 255, 255, 0.16); }
stackswitcher { background: rgba(255, 255, 255, 0.06); border-radius: 10px; padding: 4px; }
stackswitcher button { border-radius: 7px; padding: 6px 11px; margin: 0; background: transparent; border: none; box-shadow: none; outline: none; }
stackswitcher button:checked { font-weight: bold; }
scale trough { min-height: 14px; border-radius: 7px; background-color: rgba(255, 255, 255, 0.14); }
scale highlight { min-height: 14px; border-radius: 7px; }
scale slider { min-width: 0px; min-height: 0px; margin: 0; padding: 0; background: transparent; border: none; box-shadow: none; }
";

#[derive(Clone, Copy)]
struct LayoutCfg {
    // Tab 1: Windows & Motion (Niri)
    win_r: i32,
    win_bw: i32,
    win_gaps: i32,
    win_struts: i32,
    anim_on: bool,
    anim_slowdown: i32,
    titlebars: bool,
    hot_corners: bool,
    focus_follows_mouse: bool,
    always_center: bool,
    // Tab 2: Unified Bar & Dock (niri-bar)
    bar_pos: u32, // 0=Bottom Bar, 1=Top Bar, 2=Pure Icon Dock (Auto-Hide)
    bar_h: i32,
    bar_r: i32,
    bar_bw: i32,
    bar_pad: i32,
    bar_margin_v: i32,
    bar_margin_h: i32,
    show_center_app: bool,
    show_visualizer: bool,
    show_net: bool,
    show_vol: bool,
    show_sys: bool,
    show_tray: bool,
    // Tab 3: Dynamic Island & Popups (niri-notify, start-menu, control-center, foot)
    mako_pos: u32, // Dynamic Island position: 0=Top-Center, 1=Top-Right, 2=Bottom-Right, 3=Bottom-Center
    cc_side: u32,  // Control Center side: 0=Right, 1=Left
    mako_timeout: i32,
    pop_r: i32,
    pop_bw: i32,
    term_pad: i32,
    // Tab 4: GTK & Qt Apps
    app_win_r: i32,
    app_card_r: i32,
    app_btn_r: i32,
    app_bw: i32,
    app_pad: i32,
    app_sb: i32,
}

impl Default for LayoutCfg {
    fn default() -> Self {
        Self {
            win_r: 10,
            win_bw: 2,
            win_gaps: 5,
            win_struts: 0,
            anim_on: true,
            anim_slowdown: 100,
            titlebars: true,
            hot_corners: false,
            focus_follows_mouse: false,
            always_center: false,
            bar_pos: 0,
            bar_h: 41,
            bar_r: 14,
            bar_bw: 2,
            bar_pad: 6,
            bar_margin_v: 5,
            bar_margin_h: 5,
            show_center_app: true,
            show_visualizer: true,
            show_net: true,
            show_vol: true,
            show_sys: true,
            show_tray: true,
            mako_pos: 0,
            cc_side: 0,
            mako_timeout: 3200,
            pop_r: 14,
            pop_bw: 2,
            term_pad: 14,
            app_win_r: 10,
            app_card_r: 10,
            app_btn_r: 8,
            app_bw: 1,
            app_pad: 8,
            app_sb: 6,
        }
    }
}

fn spawn_sh(cmd: &str) {
    let _ = Command::new("bash")
        .args(["-c", cmd])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn extract_hex(s: &str) -> Option<String> {
    let idx = s.find('#')?;
    let hex: String = s[idx..].chars().take(7).collect();
    if hex.len() == 7 && hex[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hex)
    } else {
        None
    }
}

fn read_colors() -> (String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let (mut bg, mut fg, mut acc, mut brd) = (
        "#1e1e2e".into(),
        "#cdd6f4".into(),
        "#cba6f7".into(),
        "#45475a".into(),
    );
    if let Ok(txt) = fs::read_to_string(format!("{}/.config/waybar/colors.css", home)) {
        for line in txt.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                if let Some(hex) = extract_hex(line) {
                    match p[1] {
                        "base" | "bg" => bg = hex,
                        "text" => fg = hex,
                        "blue" | "mauve" => acc = hex,
                        "border" => brd = hex,
                        _ => {}
                    }
                }
            }
        }
    }
    (bg, fg, acc, brd)
}

fn load_saved_cfg() -> LayoutCfg {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut c = LayoutCfg::default();
    if let Ok(txt) = fs::read_to_string(format!("{}/.cache/layout-tuner.conf", home)) {
        for line in txt.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let val = v.trim();
                if let Ok(b) = val.parse::<bool>() {
                    match k.trim() {
                        "anim_on" => c.anim_on = b,
                        "titlebars" => c.titlebars = b,
                        "hot_corners" => c.hot_corners = b,
                        "focus_follows_mouse" => c.focus_follows_mouse = b,
                        "always_center" => c.always_center = b,
                        "show_center_app" => c.show_center_app = b,
                        "show_visualizer" => c.show_visualizer = b,
                        "show_net" => c.show_net = b,
                        "show_vol" => c.show_vol = b,
                        "show_sys" => c.show_sys = b,
                        "show_tray" => c.show_tray = b,
                        _ => {}
                    }
                } else if let Ok(n) = val.parse::<i32>() {
                    match k.trim() {
                        "win_r" => c.win_r = n,
                        "win_bw" => c.win_bw = n,
                        "win_gaps" => c.win_gaps = n,
                        "win_struts" => c.win_struts = n,
                        "anim_slowdown" => c.anim_slowdown = n,
                        "bar_pos" => c.bar_pos = n as u32,
                        "bar_h" => c.bar_h = n,
                        "bar_r" => c.bar_r = n,
                        "bar_bw" => c.bar_bw = n,
                        "bar_pad" => c.bar_pad = n,
                        "bar_margin_v" => c.bar_margin_v = n,
                        "bar_margin_h" => c.bar_margin_h = n,
                        "mako_pos" => c.mako_pos = n as u32,
                        "cc_side" => c.cc_side = n as u32,
                        "mako_timeout" => c.mako_timeout = n,
                        "pop_r" => c.pop_r = n,
                        "pop_bw" => c.pop_bw = n,
                        "term_pad" => c.term_pad = n,
                        "app_win_r" => c.app_win_r = n,
                        "app_card_r" => c.app_card_r = n,
                        "app_btn_r" => c.app_btn_r = n,
                        "app_bw" => c.app_bw = n,
                        "app_pad" => c.app_pad = n,
                        "app_sb" => c.app_sb = n,
                        _ => {}
                    }
                }
            }
        }
    }
    c
}

fn apply_all_geometry(c: LayoutCfg) {
    let home = std::env::var("HOME").unwrap_or_default();
    let _ = fs::write(
        format!("{}/.cache/layout-tuner.conf", home),
        format!(
            "win_r={}\nwin_bw={}\nwin_gaps={}\nwin_struts={}\nanim_on={}\nanim_slowdown={}\ntitlebars={}\nhot_corners={}\nfocus_follows_mouse={}\nalways_center={}\nbar_pos={}\nbar_h={}\nbar_r={}\nbar_bw={}\nbar_pad={}\nbar_margin_v={}\nbar_margin_h={}\nshow_center_app={}\nshow_visualizer={}\nshow_net={}\nshow_vol={}\nshow_sys={}\nshow_tray={}\nmako_pos={}\ncc_side={}\nmako_timeout={}\npop_r={}\npop_bw={}\nterm_pad={}\napp_win_r={}\napp_card_r={}\napp_btn_r={}\napp_bw={}\napp_pad={}\napp_sb={}\n",
            c.win_r, c.win_bw, c.win_gaps, c.win_struts, c.anim_on, c.anim_slowdown, c.titlebars, c.hot_corners, c.focus_follows_mouse, c.always_center,
            c.bar_pos, c.bar_h, c.bar_r, c.bar_bw, c.bar_pad, c.bar_margin_v, c.bar_margin_h,
            c.show_center_app, c.show_visualizer, c.show_net, c.show_vol, c.show_sys, c.show_tray,
            c.mako_pos, c.cc_side, c.mako_timeout, c.pop_r, c.pop_bw, c.term_pad,
            c.app_win_r, c.app_card_r, c.app_btn_r, c.app_bw, c.app_pad, c.app_sb
        ),
    );

    // 1. Niri (Windows, Animations, Hot Corners, Focus, Struts)
    let niri_p = format!("{}/.config/niri/config.kdl", home);
    if let Ok(txt) = fs::read_to_string(&niri_p) {
        let has_gestures = txt.lines().any(|l| l.trim() == "gestures {");
        let mut out = Vec::new();
        out.push("prefer-no-csd".into());
        let (mut in_border, mut saw_width, mut in_struts, mut skip_hc, mut in_anim) =
            (false, false, false, false, false);
        for line in txt.lines() {
            let t = line.trim();
            if t == "prefer-no-csd" {
                continue;
            }
            if skip_hc {
                if t == "}" {
                    skip_hc = false;
                }
                continue;
            }
            if t == "hot-corners {" {
                skip_hc = true;
                continue;
            }
if t.starts_with("focus-follows-mouse") || t.starts_with("always-center-single-column") {
continue;
}
if t == "gestures {" {
out.push(line.to_string());
out.push(if c.hot_corners {
"    hot-corners {\n        top-left\n    }".into()
} else {
"    hot-corners {\n        off\n    }".into()
});
} else if t == "input {" {
out.push(line.to_string());
if c.focus_follows_mouse {
out.push("    focus-follows-mouse max-scroll-amount=\"10%\"".into());
}
} else if t == "layout {" {
out.push(line.to_string());
out.push(format!(
"    struts {{\n        left {}\n        right {}\n        top {}\n        bottom {}\n    }}",
c.win_struts, c.win_struts, c.win_struts, c.win_struts
));
if c.always_center {
out.push("    always-center-single-column".into());
}
} else if t == "animations {" {
in_anim = true;
out.push(line.to_string());
if !c.anim_on {
out.push("    off".into());
}
out.push(format!("    slowdown {:.2}", c.anim_slowdown as f64 / 100.0));
} else if in_anim && (t == "off" || t.starts_with("slowdown ")) {
continue;
} else if in_anim && t == "}" {
in_anim = false;
out.push(line.to_string());
} else if t.starts_with("gaps ") {
out.push(format!("    gaps {}", c.win_gaps));
} else if t.starts_with("geometry-corner-radius ") {
out.push(format!("    geometry-corner-radius {}", c.win_r));
} else if t == "border {" {
in_border = true;
saw_width = false;
out.push(line.to_string());
} else if in_border && t.starts_with("width ") {
saw_width = true;
out.push(format!("        width {}", c.win_bw));
} else if in_border && t == "}" {
if !saw_width {
out.push(format!("        width {}", c.win_bw));
}
in_border = false;
out.push(line.to_string());
} else if t == "struts {" {
in_struts = true;
} else if in_struts && t == "}" {
in_struts = false;
} else if !in_struts {
out.push(line.to_string());
}
}
if !has_gestures {
out.push(if c.hot_corners {
"gestures {\n    hot-corners {\n        top-left\n    }\n}".into()
} else {
"gestures {\n    hot-corners {\n        off\n    }\n}".into()
});
}
let _ = fs::write(&niri_p, out.join("\n").trim_end().to_string() + "\n");
}
// 2. Control Center Side & Foot Terminal Padding
let _ = fs::write(
format!("{}/.cache/cc.side", home),
if c.cc_side == 1 { "left" } else { "right" },
);
for fp in [
format!("{}/.config/foot/foot.ini", home),
format!("{}/.config/matugen/templates/foot.ini", home),
] {
if let Ok(txt) = fs::read_to_string(&fp) {
let new_txt: Vec<String> = txt
.lines()
.map(|l| {
if l.trim().starts_with("pad=") {
format!("pad={}x{}", c.term_pad, c.term_pad)
} else {
l.to_string()
}
})
.collect();
let _ = fs::write(&fp, new_txt.join("\n") + "\n");
}
}
// 3. GTK3, GTK4 & Qt App Geometry
let pad_v = (c.app_pad / 2).max(2);
let gtk_geo = format!(
"/* LAYOUT_TUNER_OVERRIDE /
decoration, window.csd, window.background, headerbar, popover > contents, .cc-card, .sm-card, .ts-win, .lt-win {{ border-radius: {}px; border-width: {}px; }}
window.popup decoration, menu, .menu, .context-menu {{ border-radius: {}px; border-width: {}px; margin: 2px; }}
frame > border, .card, .cc-drawer, .cc-slider-card, .cc-notif-card, .ts-card, .lt-card {{ border-radius: {}px; padding: {}px; border-width: {}px; }}
button, entry, combobox, spinbutton, row, .cc-tile, .cc-dev-btn, .cc-mgr-btn, .cc-power-btn, .cc-notif-item, .ts-btn, .lt-btn {{ border-radius: {}px; padding: {}px {}px; }}
scrollbar slider {{ min-width: {}px; min-height: {}px; border-radius: {}px; }}
",c.app_win_r, c.app_bw, c.pop_r, c.pop_bw, c.app_card_r, c.app_pad + 4, c.app_bw,c.app_btn_r, pad_v, c.app_pad + 2, c.app_sb, c.app_sb, c.app_sb / 2
);
for gp in [
format!("{}/.config/gtk-3.0/gtk.css", home),
format!("{}/.config/gtk-4.0/gtk.css", home),
] {
let mut base = fs::read_to_string(&gp).unwrap_or_default();
if let Some(idx) = base.find("/ LAYOUT_TUNER_OVERRIDE */") {
base.truncate(idx);
}
let _ = fs::write(&gp, format!("{}\n{}", base.trim_end(), gtk_geo));
}
let qt_qss = format!(
"/* LAYOUT_TUNER_QT /
QMainWindow, QDialog, QMenu {{ border-radius: {}px; border-width: {}px; }}
QFrame, QGroupBox {{ border-radius: {}px; border-width: {}px; padding: {}px; }}
QPushButton, QLineEdit, QComboBox, QSpinBox, QTabBar::tab {{ border-radius: {}px; padding: {}px {}px; border-width: {}px; }}
QScrollBar:vertical {{ width: {}px; }} QScrollBar:horizontal {{ height: {}px; }}
QScrollBar::handle {{ border-radius: {}px; min-height: 20px; }}
",c.app_win_r, c.app_bw, c.app_card_r, c.app_bw, c.app_pad + 4,c.app_btn_r, pad_v, c.app_pad + 2, c.app_bw, c.app_sb, c.app_sb, c.app_sb / 2
);
for qp in [
format!("{}/.config/qt5ct/qss/graphite-dynamic.qss", home),
format!("{}/.config/qt6ct/qss/graphite-dynamic.qss", home),
] {
if let Ok(mut base) = fs::read_to_string(&qp) {
if let Some(idx) = base.find("/ LAYOUT_TUNER_QT */") {
base.truncate(idx);
}
let _ = fs::write(&qp, format!("{}\n{}", base.trim_end(), qt_qss));
}
}
spawn_sh("niri msg action load-config-file >/dev/null 2>&1");
}
fn main() {
if std::env::var("GSK_RENDERER").is_err() {
unsafe {
std::env::set_var("GSK_RENDERER", "cairo");
}
}
let app = Application::builder()
.application_id("local.niri.layouttuner")
.flags(ApplicationFlags::NON_UNIQUE)
.build();
app.connect_activate(|app| {
let display = Display::default().unwrap();
let p_st = CssProvider::new();
p_st.load_from_data(STATIC_CSS);
gtk4::style_context_add_provider_for_display(
&display,
&p_st,
gtk4::STYLE_PROVIDER_PRIORITY_USER,
);
let (bg, fg, acc, brd) = read_colors();
let dyn_css = format!(
".lt-win {{ background-color: {}; color: {}; border: 2px solid {}; }}
.lt-btn {{ color: {}; }}
stackswitcher button:checked {{ background-color: {}; color: {}; }}
stackswitcher button:checked label {{ color: {}; font-weight: bold; }}
scale highlight {{ background-color: {}; }}",
bg, fg, brd, fg, acc, bg, bg, acc
);
let p_dy = CssProvider::new();
p_dy.load_from_data(&dyn_css);
gtk4::style_context_add_provider_for_display(
&display,
&p_dy,
gtk4::STYLE_PROVIDER_PRIORITY_USER + 2,
);
let win = Window::builder()
.application(app)
.title("Desktop Layout Studio")
.build();
win.add_css_class("lt-backdrop");
win.init_layer_shell();
win.set_layer(Layer::Overlay);
win.set_namespace("layout-tuner");
win.set_keyboard_mode(KeyboardMode::OnDemand);
for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
win.set_anchor(edge, true);
}
win.set_exclusive_zone(-1);
let app_k = app.clone();
let kc = EventControllerKey::new();
kc.connect_key_pressed(move |_, k, _, _| {
if k == gtk4::gdk::Key::Escape {
app_k.quit();
glib::Propagation::Stop
} else {
glib::Propagation::Proceed
}
});
win.add_controller(kc);
let card = GtkBox::new(Orientation::Vertical, 12);
card.add_css_class("lt-win");
card.set_size_request(640, 490);
card.set_halign(Align::Center);
card.set_valign(Align::Center);
let bg_click = GestureClick::new();
let (card_c, win_c, app_c) = (card.clone(), win.clone(), app.clone());
bg_click.connect_pressed(move |_, _, x, y| {
if let Some(bounds) = card_c.compute_bounds(&win_c) {
if !bounds.contains_point(&gtk4::graphene::Point::new(x as f32, y as f32)) {
app_c.quit();
}
}
});
win.add_controller(bg_click);
let stack = Stack::builder()
.transition_type(StackTransitionType::SlideLeftRight)
.transition_duration(140)
.vexpand(true)
.build();
let switcher = StackSwitcher::builder().stack(&stack).build();
let top = GtkBox::new(Orientation::Horizontal, 10);
let title_col = GtkBox::new(Orientation::Vertical, 1);
title_col.set_hexpand(true);
let title = Label::new(Some("Desktop Layout Studio"));
title.add_css_class("lt-title");
title.set_xalign(0.0);
let sub = Label::new(Some("Live Niri, Bar/Dock, Dynamic Island & App Tweaker"));
sub.add_css_class("lt-sub");
sub.set_xalign(0.0);
title_col.append(&title);
title_col.append(&sub);
top.append(&title_col);
top.append(&switcher);
card.append(&top);
let state = Rc::new(RefCell::new(load_saved_cfg()));
let dirty = Rc::new(Cell::new(false));
let suppress = Rc::new(Cell::new(false));
let st_tick = state.clone();
let dr_tick = dirty.clone();
glib::timeout_add_local(Duration::from_millis(120), move || {
if dr_tick.replace(false) {
apply_all_geometry(*st_tick.borrow());
}
glib::ControlFlow::Continue
});
let make_row = |label_txt: &str, min: f64, max: f64, step: f64, unit: &str, init: i32| -> (GtkBox, Scale, Label) {
let row = GtkBox::new(Orientation::Horizontal, 10);
let lbl = Label::new(Some(label_txt));
lbl.set_xalign(0.0);
lbl.set_size_request(185, -1);
let sc = Scale::with_range(Orientation::Horizontal, min, max, step);
sc.set_hexpand(true);
sc.set_value(init as f64);
let val = Label::new(Some(&format!("{} {}", init, unit)));
val.add_css_class("lt-val");
val.set_xalign(1.0);
row.append(&lbl);
row.append(&sc);
row.append(&val);
(row, sc, val)
};
macro_rules! bind_slider {
($sc:expr, $val:expr, $unit:expr, $field:ident) => {{
let (st, dr, sp, vl) = (state.clone(), dirty.clone(), suppress.clone(), $val.clone());
let u = $unit;
$sc.connect_value_changed(move |s| {
let n = s.value().round() as i32;
vl.set_text(&format!("{} {}", n, u));
if !sp.get() {
st.borrow_mut().$field = n;
dr.set(true);
}
});
}};
}
macro_rules! bind_chk {
($chk:expr, $field:ident) => {{
let (st, dr, sp) = (state.clone(), dirty.clone(), suppress.clone());
$chk.connect_toggled(move |b| {
if !sp.get() {
st.borrow_mut().$field = b.is_active();
dr.set(true);
}
});
}};
}
macro_rules! bind_dd {
($dd:expr, $field:ident) => {{
let (st, dr, sp) = (state.clone(), dirty.clone(), suppress.clone());
$dd.connect_selected_notify(move |d| {
if !sp.get() {
st.borrow_mut().$field = d.selected();
dr.set(true);
}
});
}};
}
let init = *state.borrow();
// ================= TAB 1: WINDOWS & MOTION (NIRI) =================
let t_win = GtkBox::new(Orientation::Vertical, 10);
t_win.add_css_class("lt-card");
let (r_wr, s_wr, v_wr) = make_row("Window Corner Radius", 0.0, 24.0, 1.0, "px", init.win_r);
let (r_wb, s_wb, v_wb) = make_row("Window Border Width", 0.0, 6.0, 1.0, "px", init.win_bw);
let (r_wg, s_wg, v_wg) = make_row("Window Gaps", 0.0, 24.0, 1.0, "px", init.win_gaps);
let (r_ws, s_ws, v_ws) = make_row("Screen Outer Struts", 0.0, 24.0, 1.0, "px", init.win_struts);
let (r_as, s_as, v_as) = make_row("Animation Speed", 25.0, 200.0, 5.0, "%", init.anim_slowdown);
for r in [&r_wr, &r_wb, &r_wg, &r_ws, &r_as] {
t_win.append(r);
}
let w_grid = Grid::builder().column_spacing(18).row_spacing(8).margin_top(6).build();
let c_anim = CheckButton::with_label("Enable Niri Animations");
c_anim.set_active(init.anim_on);
let c_tb = CheckButton::with_label("Top Window Island");
c_tb.set_active(init.titlebars);
let c_hc = CheckButton::with_label("Top-Left Overview Hot Corner");
c_hc.set_active(init.hot_corners);
let c_ffm = CheckButton::with_label("Focus Follows Mouse");
c_ffm.set_active(init.focus_follows_mouse);
let c_ac = CheckButton::with_label("Always Center Single Column");
c_ac.set_active(init.always_center);
w_grid.attach(&c_anim, 0, 0, 1, 1);
w_grid.attach(&c_tb, 1, 0, 1, 1);
w_grid.attach(&c_hc, 0, 1, 1, 1);
w_grid.attach(&c_ffm, 1, 1, 1, 1);
w_grid.attach(&c_ac, 0, 2, 1, 1);
t_win.append(&w_grid);
bind_slider!(s_wr, v_wr, "px", win_r);
bind_slider!(s_wb, v_wb, "px", win_bw);
bind_slider!(s_wg, v_wg, "px", win_gaps);
bind_slider!(s_ws, v_ws, "px", win_struts);
bind_slider!(s_as, v_as, "%", anim_slowdown);
bind_chk!(c_anim, anim_on);
bind_chk!(c_tb, titlebars);
bind_chk!(c_hc, hot_corners);
bind_chk!(c_ffm, focus_follows_mouse);
bind_chk!(c_ac, always_center);
stack.add_titled(&t_win, Some("win"), "Windows");
// ================= TAB 2: BAR & DOCK (NIRI-BAR) =================
let t_bar = GtkBox::new(Orientation::Vertical, 9);
t_bar.add_css_class("lt-card");
let b_pos_row = GtkBox::new(Orientation::Horizontal, 10);
let b_pos_lbl = Label::new(Some("Shell Bar Mode"));
b_pos_lbl.set_xalign(0.0);
b_pos_lbl.set_size_request(185, -1);
let dd_bpos = DropDown::from_strings(&["Bottom Bar", "Top Bar", "Pure Icon Dock (Auto-Hide)"]);
dd_bpos.set_selected(init.bar_pos);
dd_bpos.set_hexpand(true);
b_pos_row.append(&b_pos_lbl);
b_pos_row.append(&dd_bpos);
t_bar.append(&b_pos_row);
let (r_bh, s_bh, v_bh) = make_row("Bar Height", 32.0, 56.0, 1.0, "px", init.bar_h);
let (r_br, s_br, v_br) = make_row("Bar Outer Radius", 0.0, 24.0, 1.0, "px", init.bar_r);
let (r_bb, s_bb, v_bb) = make_row("Bar Border Width", 0.0, 6.0, 1.0, "px", init.bar_bw);
let (r_bp, s_bp, v_bp) = make_row("Bar Inner Padding", 2.0, 20.0, 1.0, "px", init.bar_pad);
let (r_bmv, s_bmv, v_bmv) = make_row("Vertical Edge Gap", 0.0, 20.0, 1.0, "px", init.bar_margin_v);
let (r_bmh, s_bmh, v_bmh) = make_row("Horizontal Edge Gap", 0.0, 24.0, 1.0, "px", init.bar_margin_h);
for r in [&r_bh, &r_br, &r_bb, &r_bp, &r_bmv, &r_bmh] {
t_bar.append(r);
}
let mod_lbl = Label::new(Some("Visible Bar Modules"));
mod_lbl.add_css_class("lt-sec");
mod_lbl.set_xalign(0.0);
t_bar.append(&mod_lbl);
let m_grid = Grid::builder().column_spacing(16).row_spacing(6).build();
let c_m_app = CheckButton::with_label("Active App Pill");
c_m_app.set_active(init.show_center_app);
let c_m_viz = CheckButton::with_label("Audio Beat Visualizer");
c_m_viz.set_active(init.show_visualizer);
let c_m_net = CheckButton::with_label("Network Speed");
c_m_net.set_active(init.show_net);
let c_m_vol = CheckButton::with_label("Volume Pill");
c_m_vol.set_active(init.show_vol);
let c_m_sys = CheckButton::with_label("CPU & RAM Pills");
c_m_sys.set_active(init.show_sys);
m_grid.attach(&c_m_app, 0, 0, 1, 1);
m_grid.attach(&c_m_viz, 1, 0, 1, 1);
m_grid.attach(&c_m_net, 0, 1, 1, 1);
m_grid.attach(&c_m_vol, 1, 1, 1, 1);
m_grid.attach(&c_m_sys, 0, 2, 1, 1);
        m_grid.attach(&c_m_tray, 1, 2, 1, 1);
t_bar.append(&m_grid);
bind_dd!(dd_bpos, bar_pos);
bind_slider!(s_bh, v_bh, "px", bar_h);
bind_slider!(s_br, v_br, "px", bar_r);
bind_slider!(s_bb, v_bb, "px", bar_bw);
bind_slider!(s_bp, v_bp, "px", bar_pad);
bind_slider!(s_bmv, v_bmv, "px", bar_margin_v);
bind_slider!(s_bmh, v_bmh, "px", bar_margin_h);
bind_chk!(c_m_app, show_center_app);
bind_chk!(c_m_viz, show_visualizer);
bind_chk!(c_m_net, show_net);
bind_chk!(c_m_vol, show_vol);
bind_chk!(c_m_sys, show_sys);
        bind_chk!(c_m_tray, show_tray);
stack.add_titled(&t_bar, Some("bar"), "Bar & Dock");
// ================= TAB 3: DYNAMIC ISLAND & POPUPS =================
let t_pop = GtkBox::new(Orientation::Vertical, 10);
t_pop.add_css_class("lt-card");
let pos_row1 = GtkBox::new(Orientation::Horizontal, 10);
let lbl_di = Label::new(Some("Dynamic Island Position"));
lbl_di.set_xalign(0.0);
lbl_di.set_size_request(185, -1);
let dd_mako = DropDown::from_strings(&[
"Top-Center (Dynamic Island)",
"Top-Right",
"Bottom-Right",
"Bottom-Center",
]);
dd_mako.set_selected(init.mako_pos);
dd_mako.set_hexpand(true);
pos_row1.append(&lbl_di);
pos_row1.append(&dd_mako);
t_pop.append(&pos_row1);
let pos_row2 = GtkBox::new(Orientation::Horizontal, 10);
let lbl_cc = Label::new(Some("Control Center Side"));
lbl_cc.set_xalign(0.0);
lbl_cc.set_size_request(185, -1);
let dd_cc = DropDown::from_strings(&["Right Edge", "Left Edge"]);
dd_cc.set_selected(init.cc_side);
dd_cc.set_hexpand(true);
pos_row2.append(&lbl_cc);
pos_row2.append(&dd_cc);
t_pop.append(&pos_row2);
let (r_nt, s_nt, v_nt) = make_row("Notification Timeout", 1200.0, 8000.0, 200.0, "ms", init.mako_timeout);
let (r_pr, s_pr, v_pr) = make_row("Popup Corner Radius", 6.0, 24.0, 1.0, "px", init.pop_r);
let (r_pb, s_pb, v_pb) = make_row("Popup Border Width", 0.0, 5.0, 1.0, "px", init.pop_bw);
let (r_tp, s_tp, v_tp) = make_row("Foot Terminal Padding", 4.0, 30.0, 1.0, "px", init.term_pad);
for r in [&r_nt, &r_pr, &r_pb, &r_tp] {
t_pop.append(r);
}
bind_dd!(dd_mako, mako_pos);
bind_dd!(dd_cc, cc_side);
bind_slider!(s_nt, v_nt, "ms", mako_timeout);
bind_slider!(s_pr, v_pr, "px", pop_r);
bind_slider!(s_pb, v_pb, "px", pop_bw);
bind_slider!(s_tp, v_tp, "px", term_pad);
stack.add_titled(&t_pop, Some("pop"), "Islands & Popups");
// ================= TAB 4: GTK & QT APPS =================
let t_app = GtkBox::new(Orientation::Vertical, 10);
t_app.add_css_class("lt-card");
let (r_awr, s_awr, v_awr) = make_row("App Window Radius", 0.0, 20.0, 1.0, "px", init.app_win_r);
let (r_acr, s_acr, v_acr) = make_row("Card / Frame Radius", 0.0, 20.0, 1.0, "px", init.app_card_r);
let (r_abr, s_abr, v_abr) = make_row("Button & Entry Radius", 0.0, 20.0, 1.0, "px", init.app_btn_r);
let (r_abw, s_abw, v_abw) = make_row("App Border Width", 0.0, 4.0, 1.0, "px", init.app_bw);
let (r_apd, s_apd, v_apd) = make_row("Control Inner Padding", 4.0, 16.0, 1.0, "px", init.app_pad);
let (r_asb, s_asb, v_asb) = make_row("Scrollbar Width", 4.0, 14.0, 1.0, "px", init.app_sb);
for r in [&r_awr, &r_acr, &r_abr, &r_abw, &r_apd, &r_asb] {
t_app.append(r);
}
bind_slider!(s_awr, v_awr, "px", app_win_r);
bind_slider!(s_acr, v_acr, "px", app_card_r);
bind_slider!(s_abr, v_abr, "px", app_btn_r);
bind_slider!(s_abw, v_abw, "px", app_bw);
bind_slider!(s_apd, v_apd, "px", app_pad);
bind_slider!(s_asb, v_asb, "px", app_sb);
stack.add_titled(&t_app, Some("app"), "GTK & Qt Apps");
card.append(&stack);
// Footer Controls
let foot = GtkBox::new(Orientation::Horizontal, 10);
let reset_btn = Button::with_label("Reset Defaults");
reset_btn.add_css_class("lt-btn");
let close_btn = Button::with_label("Done");
close_btn.add_css_class("lt-btn");
let spacer = GtkBox::new(Orientation::Horizontal, 0);
spacer.set_hexpand(true);
foot.append(&reset_btn);
foot.append(&spacer);
foot.append(&close_btn);
card.append(&foot);
let (st_r, dr_r, sp_r) = (state.clone(), dirty.clone(), suppress.clone());
reset_btn.connect_clicked(move |_| {
let def = LayoutCfg::default();
sp_r.set(true);
s_wr.set_value(def.win_r as f64);
s_wb.set_value(def.win_bw as f64);
s_wg.set_value(def.win_gaps as f64);
s_ws.set_value(def.win_struts as f64);
s_as.set_value(def.anim_slowdown as f64);
c_anim.set_active(def.anim_on);
c_tb.set_active(def.titlebars);
c_hc.set_active(def.hot_corners);
c_ffm.set_active(def.focus_follows_mouse);
c_ac.set_active(def.always_center);
dd_bpos.set_selected(def.bar_pos);
s_bh.set_value(def.bar_h as f64);
s_br.set_value(def.bar_r as f64);
s_bb.set_value(def.bar_bw as f64);
s_bp.set_value(def.bar_pad as f64);
s_bmv.set_value(def.bar_margin_v as f64);
s_bmh.set_value(def.bar_margin_h as f64);
c_m_app.set_active(def.show_center_app);
c_m_viz.set_active(def.show_visualizer);
c_m_net.set_active(def.show_net);
c_m_vol.set_active(def.show_vol);
c_m_sys.set_active(def.show_sys);
            c_m_tray.set_active(def.show_tray);
dd_mako.set_selected(def.mako_pos);
dd_cc.set_selected(def.cc_side);
s_nt.set_value(def.mako_timeout as f64);
s_pr.set_value(def.pop_r as f64);
s_pb.set_value(def.pop_bw as f64);
s_tp.set_value(def.term_pad as f64);
s_awr.set_value(def.app_win_r as f64);
s_acr.set_value(def.app_card_r as f64);
s_abr.set_value(def.app_btn_r as f64);
s_abw.set_value(def.app_bw as f64);
s_apd.set_value(def.app_pad as f64);
s_asb.set_value(def.app_sb as f64);
sp_r.set(false);
*st_r.borrow_mut() = def;
dr_r.set(true);
});
let app_close = app.clone();
close_btn.connect_clicked(move |_| app_close.quit());
win.set_child(Some(&card));
win.present();
});
app.run();
}
