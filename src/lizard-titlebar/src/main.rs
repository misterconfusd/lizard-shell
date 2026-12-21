use gtk4::gdk::Display;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CssProvider, EventControllerMotion,
    EventControllerScroll, EventControllerScrollFlags, Fixed, GestureClick, Image as GtkImage,
    Label, Orientation, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::{Cell, RefCell},
    fs,
    process::{Command, Stdio},
    rc::Rc,
    time::{Duration, Instant},
};

const STATIC_CSS: &str = "
/* Smooth GTK4 transitions across widgets */
button, .sm-place-chip, .sm-pin-btn, .sm-dock-btn, .sm-ctx-btn, .sm-clear-btn {
    transition: background-color 160ms cubic-bezier(0.22, 1, 0.36, 1),
                color 160ms cubic-bezier(0.22, 1, 0.36, 1),
                border-color 160ms cubic-bezier(0.22, 1, 0.36, 1),
                opacity 160ms cubic-bezier(0.22, 1, 0.36, 1);
}
row, list row, .sm-row {
    transition: background-color 150ms cubic-bezier(0.22, 1, 0.36, 1),
                color 150ms cubic-bezier(0.22, 1, 0.36, 1),
                border-color 150ms cubic-bezier(0.22, 1, 0.36, 1),
                opacity 150ms cubic-bezier(0.22, 1, 0.36, 1);
}
entry, .sm-search-pill {
    transition: background-color 160ms cubic-bezier(0.22, 1, 0.36, 1),
                border-color 160ms cubic-bezier(0.22, 1, 0.36, 1),
                opacity 160ms cubic-bezier(0.22, 1, 0.36, 1);
}
revealer > * {
    transition: opacity 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

* { font-family: 'JetBrainsMono Nerd Font', 'DejaVu Sans Mono'; }
window.tb-win, window.tb-win.background { background: transparent; border: none; box-shadow: none; }
.tb-sensor { min-width: 280px; min-height: 5px; background-color: rgba(0, 0, 0, 0.01); }
.tb-pill {
    border-radius: 14px;
    padding: 6px 8px 6px 12px;
    margin: 0px 16px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.52), 0 1px 0 rgba(255, 255, 255, 0.06) inset;
}
.tb-title { font-size: 9.2pt; font-weight: 700; margin: 0 12px 0 8px; }
button.tb-btn, button.tb-btn:focus, button.tb-btn:active {
    min-width: 24px; max-width: 24px; min-height: 24px; max-height: 24px;
    border-radius: 8px; padding: 0; margin: 0 1px;
    border: none; outline: none; box-shadow: none; background-image: none;
    transition: background-color 140ms ease, color 140ms ease;
}
button.tb-btn image { -gtk-icon-style: symbolic; opacity: 0.85; }
button.tb-btn:hover image { opacity: 1.0; }
button.tb-close:hover { background-color: #f38ba8; color: #11111b; }
";

fn niri_action(action: &str) {
    if let Ok(mut c) = Command::new("setsid")
        .args(["-f", "niri", "msg", "action", action])
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn()
    { let _ = c.wait(); }
}

fn read_colors() -> (String, String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let (mut bg, mut surf, mut fg, mut acc, mut brd) = ("#11111b".into(), "#1e1e2e".into(), "#f4f6fb".into(), "#cba6f7".into(), "#cba6f7".into());
    if let Ok(txt) = fs::read_to_string(format!("{}/.config/lizard-shell/colors.css", home)) {
        for line in txt.lines() {
            let p: Vec<&str> = line.trim().trim_end_matches(';').split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                let v = p[2].to_string();
                match p[1] {
                    "base" | "bg" => bg = v,
                    "surface" | "surface-hi" => surf = v,
                    "text" => fg = v,
                    "mauve" | "blue" => acc = v,
                    "border" => brd = v,
                    _ => {}
                }
            }
        }
    }
    (bg, surf, fg, acc, brd)
}

fn is_enabled() -> bool {
    let home = std::env::var("HOME").unwrap_or_default();
    if let Ok(txt) = fs::read_to_string(format!("{}/.cache/layout-tuner.conf", home)) {
        for l in txt.lines() {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == "titlebars" { return v.trim() == "true"; }
            }
        }
    }
    true
}

fn focused_window_info() -> Option<(String, String)> {
    let out = Command::new("niri").args(["msg", "-j", "focused-window"]).stderr(Stdio::null()).output().ok()?;
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    if val.is_null() { return None; }
    let title = val.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let app_id = val.get("app_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if title.is_empty() && app_id.is_empty() { return None; }
    let raw = if !app_id.is_empty() {
        app_id.rsplit('.').next().unwrap_or(&app_id).replace('-', " ")
    } else {
        title
    };
    let mut chars = raw.chars();
    let pretty = match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => "Desktop".to_string(),
    };
    Some((pretty, app_id))
}

fn resolve_app_icon(app_id: &str) -> String {
    if app_id.is_empty() { return "application-x-executable-symbolic".to_string(); }
    let lower = app_id.to_lowercase();
    if let Some(disp) = Display::default() {
        let theme = gtk4::IconTheme::for_display(&disp);
        for candidate in [app_id, &lower] {
            if theme.has_icon(candidate) { return candidate.to_string(); }
        }
    }
    "application-x-executable-symbolic".to_string()
}

fn apply_live_css(provider: &CssProvider) {
    let (bg, _surf, fg, acc, _brd) = read_colors();
    let css = format!(
        ".tb-pill {{ background-color: {bg}; color: {fg}; border: 2px solid {acc}; }}
         .tb-divider {{ background-color: {fg}; }}
         button.tb-btn {{ background-color: transparent; color: {fg}; }}
         button.tb-btn:hover {{ background-color: {acc}; color: {bg}; }}",
        bg = bg, fg = fg, acc = acc,
    );
    provider.load_from_data(&css);
}

fn animate_pill(fixed: &Fixed, pill: &GtkBox, cur_y: &Rc<Cell<f64>>, show: bool, gen_cell: &Rc<Cell<u64>>) {
    let gen = gen_cell.get().wrapping_add(1);
    gen_cell.set(gen);
    if show { pill.set_visible(true); }
    let start_y = cur_y.get();
    let target_y = if show { 6.0 } else { -40.0 };
    let start_op = pill.opacity();
    let target_op = if show { 1.0 } else { 0.0 };
    let t0 = Instant::now();
    let dur_ms = if show { 185.0 } else { 155.0 };
    let (f_c, p_c, y_c, gc) = (fixed.clone(), pill.clone(), cur_y.clone(), gen_cell.clone());
    glib::timeout_add_local(Duration::from_millis(8), move || {
        if gc.get() != gen { return glib::ControlFlow::Break; }
        let p = (t0.elapsed().as_secs_f64() * 1000.0 / dur_ms).clamp(0.0, 1.0);
        let ease = if show { 1.0 - (1.0 - p).powi(3) } else { p * p };
        let y = start_y + (target_y - start_y) * ease;
        y_c.set(y);
        f_c.move_(&p_c, 0.0, y);
        p_c.set_opacity(start_op + (target_op - start_op) * ease);
        if p >= 1.0 {
            y_c.set(target_y);
            f_c.move_(&p_c, 0.0, target_y);
            p_c.set_opacity(target_op);
            if !show { p_c.set_visible(false); }
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}
fn main() {
    let app = Application::builder().application_id("local.niri.windowisland").flags(ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(|app| {
        let display = Display::default().expect("No display");
        let static_prov = CssProvider::new(); static_prov.load_from_data(STATIC_CSS);
        gtk4::style_context_add_provider_for_display(&display, &static_prov, gtk4::STYLE_PROVIDER_PRIORITY_USER);
        let dyn_prov = CssProvider::new(); apply_live_css(&dyn_prov);
        gtk4::style_context_add_provider_for_display(&display, &dyn_prov, gtk4::STYLE_PROVIDER_PRIORITY_USER + 1);

        let win = Window::builder().application(app).title("Niri Window Island").resizable(false).decorated(false).build();
        win.add_css_class("tb-win");
        win.init_layer_shell();
        win.set_layer(Layer::Overlay);
        win.set_namespace("niri-window-island");
        win.set_keyboard_mode(KeyboardMode::None);
        win.set_anchor(Edge::Top, true);
        win.set_exclusive_zone(-1);

        let root = GtkBox::new(Orientation::Vertical, 0);
        root.set_halign(Align::Center);
        let sensor = GtkBox::new(Orientation::Horizontal, 0);
        sensor.add_css_class("tb-sensor"); sensor.set_halign(Align::Center);
        root.append(&sensor);

        let fixed = Fixed::new();
        fixed.set_size_request(-1, 48);
        fixed.set_halign(Align::Center);

        let pill = GtkBox::new(Orientation::Horizontal, 0);
        pill.add_css_class("tb-pill");
        pill.set_opacity(0.0); pill.set_visible(false);

        let app_icon = GtkImage::from_icon_name("application-x-executable-symbolic");
        app_icon.set_pixel_size(15);
        app_icon.set_valign(Align::Center); app_icon.set_margin_end(8);
        pill.append(&app_icon);

        let mk_btn = |icons: &[&str], tip: &str, act: &'static str, danger: bool| -> Button {
            let b = Button::new(); b.add_css_class("tb-btn");
            if danger { b.add_css_class("tb-close"); }
            b.set_tooltip_text(Some(tip)); b.set_can_focus(false);
            let chosen = Display::default().map(|d| {
                let th = gtk4::IconTheme::for_display(&d);
                icons.iter().copied().find(|n| th.has_icon(n)).unwrap_or(icons[0])
            }).unwrap_or(icons[0]);
            let img = GtkImage::from_icon_name(chosen); img.set_pixel_size(11);
            b.set_child(Some(&img));
            b.connect_clicked(move |_| niri_action(act));
            b
        };

        pill.append(&mk_btn(&["window-restore-symbolic", "view-paged-symbolic"], "Toggle Floating", "toggle-window-floating", false));
        pill.append(&mk_btn(&["format-justify-center-symbolic", "zoom-fit-best-symbolic"], "Center Column", "center-column", false));
        pill.append(&mk_btn(&["window-maximize-symbolic", "view-fullscreen-symbolic"], "Maximize Column", "maximize-column", false));
        pill.append(&mk_btn(&["window-close-symbolic"], "Close Window", "close-window", true));

        fixed.put(&pill, 0.0, -40.0);
        root.append(&fixed);
        win.set_child(Some(&root));

        let scroll_ctrl = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
        scroll_ctrl.connect_scroll(move |_, _, dy| {
            niri_action(if dy < 0.0 { "focus-column-left" } else { "focus-column-right" });
            glib::Propagation::Stop
        });
        pill.add_controller(scroll_ctrl);

        let click_ctrl = GestureClick::new(); click_ctrl.set_button(0);
        click_ctrl.connect_pressed(move |g, n, _, _| {
            if g.current_button() == 2 { niri_action("close-window"); }
            else if g.current_button() == 1 && n == 2 { niri_action("maximize-column"); }
        });
        app_icon.add_controller(click_ctrl);

        let hovered = Rc::new(Cell::new(false));
        let anim_gen = Rc::new(Cell::new(0u64));
        let cur_y = Rc::new(Cell::new(-40.0f64));
        let motion = EventControllerMotion::new();
        {
            let (hov, ag, fx, cy, p_c, ai) = (hovered.clone(), anim_gen.clone(), fixed.clone(), cur_y.clone(), pill.clone(), app_icon.clone());
            motion.connect_enter(move |_, _, _| {
                hov.set(true);
                if let Some((_t, aid)) = focused_window_info() { ai.set_icon_name(Some(&resolve_app_icon(&aid))); }
                else { ai.set_icon_name(Some("user-desktop-symbolic")); }
                animate_pill(&fx, &p_c, &cy, true, &ag);
            });
        }
        {
            let (hov, ag, fx, cy, p_c) = (hovered.clone(), anim_gen.clone(), fixed.clone(), cur_y.clone(), pill.clone());
            motion.connect_leave(move |_| {
                hov.set(false);
                let (hc, agc, fxc, cyc, pc) = (hov.clone(), ag.clone(), fx.clone(), cy.clone(), p_c.clone());
                glib::timeout_add_local_once(Duration::from_millis(200), move || {
                    if !hc.get() { animate_pill(&fxc, &pc, &cyc, false, &agc); }
                });
            });
        }
        root.add_controller(motion);

        let init_en = is_enabled();
        win.set_visible(init_en);
        if init_en { win.present(); }

        let last_colors = Rc::new(RefCell::new(read_colors()));
        let enabled_state = Rc::new(Cell::new(init_en));
        let (win_w, pill_w, icon_w) = (win.clone(), pill.clone(), app_icon.clone());
        glib::timeout_add_local(Duration::from_millis(250), move || {
            let now_en = is_enabled();
            if now_en != enabled_state.get() {
                enabled_state.set(now_en);
                pill_w.set_visible(false);
                win_w.set_visible(now_en);
                if now_en { win_w.present(); }
            }
            if now_en {
                let cur_col = read_colors();
                if *last_colors.borrow() != cur_col { *last_colors.borrow_mut() = cur_col; apply_live_css(&dyn_prov); }
                if pill_w.is_visible() {
                    if let Some((_t, aid)) = focused_window_info() { icon_w.set_icon_name(Some(&resolve_app_icon(&aid))); }
                    else { icon_w.set_icon_name(Some("user-desktop-symbolic")); }
                }
            }
            glib::ControlFlow::Continue
        });
    });
    app.run();
}
