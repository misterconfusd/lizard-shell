use gtk4::gdk::Display;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CssProvider, EventControllerMotion,
    EventControllerScroll, EventControllerScrollFlags, GestureClick, Image as GtkImage, Label,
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

const STATIC_CSS: &str = "
window.island-win, window.island-win.background {
    background: transparent;
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
}
.island-sensor {
    min-width: 360px;
    min-height: 6px;
    background-color: rgba(0, 0, 0, 0.01);
}
.island-pill {
    border-radius: 999px;
    padding: 5px 8px 5px 12px;
    margin-top: 6px;
    margin-bottom: 8px;
    margin-left: 12px;
    margin-right: 12px;
}
.island-title {
    font-size: 9.2pt;
    font-weight: 600;
    margin-left: 8px;
    margin-right: 12px;
}
.island-sep {
    min-width: 1px;
    min-height: 16px;
    margin-right: 8px;
}
button.island-btn {
    min-width: 26px; max-width: 26px;
    min-height: 26px; max-height: 26px;
    border-radius: 999px;
    padding: 0; margin: 0 2px;
    border: none; outline: none;
    box-shadow: none; background-image: none;
}
button.island-btn image { -gtk-icon-style: symbolic; }
button.island-close:hover { background-color: #f38ba8; color: #11111b; }
";

fn niri_action(action: &str) {
    let _ = Command::new("niri")
        .args(["msg", "action", action])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn read_colors() -> (String, String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let (mut bg, mut surf, mut fg, mut acc, mut brd) = (
        "#1e1e2e".into(),
        "#313244".into(),
        "#cdd6f4".into(),
        "#cba6f7".into(),
        "#45475a".into(),
    );
    if let Ok(txt) = fs::read_to_string(format!("{}/.config/waybar/colors.css", home)) {
        for line in txt.lines() {
            let p: Vec<&str> = line.trim().trim_end_matches(';').split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                let val = p[2].to_string();
                match p[1] {
                    "base" | "bg" => bg = val,
                    "surface" | "surface-hi" => surf = val,
                    "text" => fg = val,
                    "mauve" | "blue" => acc = val,
                    "border" => brd = val,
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
                if k.trim() == "titlebars" {
                    return v.trim() == "true";
                }
            }
        }
    }
    true
}

fn focused_window_info() -> Option<(String, String)> {
    let out = Command::new("niri")
        .args(["msg", "-j", "focused-window"])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    if val.is_null() {
        return None;
    }
    let title = val.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let app_id = val.get("app_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if title.is_empty() && app_id.is_empty() {
        None
    } else {
        let display_title = if title.is_empty() { app_id.clone() } else { title };
        Some((display_title, app_id))
    }
}

fn resolve_app_icon(app_id: &str) -> String {
    if app_id.is_empty() {
        return "application-x-executable-symbolic".to_string();
    }
    let lower = app_id.to_lowercase();
    if let Some(disp) = Display::default() {
        let theme = gtk4::IconTheme::for_display(&disp);
        for candidate in [app_id, &lower] {
            if theme.has_icon(candidate) {
                return candidate.to_string();
            }
        }
    }
    "application-x-executable-symbolic".to_string()
}

fn apply_live_css(provider: &CssProvider) {
    let (bg, surf, fg, acc, brd) = read_colors();
    let css = format!(
        "
        .island-pill {{
            background-color: {bg};
            color: {fg};
            border: 2px solid {acc};
        }}
        .island-title {{ color: {fg}; }}
        .island-sep {{ background-color: {brd}; }}
        button.island-btn {{
            background-color: {surf};
            color: {fg};
        }}
        button.island-btn:hover {{
            background-color: {acc};
            color: {bg};
        }}
        ",
        bg = bg,
        surf = surf,
        fg = fg,
        acc = acc,
        brd = brd,
    );
    provider.load_from_data(&css);
}

fn main() {
    let app = Application::builder()
        .application_id("local.niri.windowisland")
        .flags(ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(|app| {
        let display = Display::default().expect("No display");

        let static_prov = CssProvider::new();
        static_prov.load_from_data(STATIC_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &static_prov,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );

        let dyn_prov = CssProvider::new();
        apply_live_css(&dyn_prov);
        gtk4::style_context_add_provider_for_display(
            &display,
            &dyn_prov,
            gtk4::STYLE_PROVIDER_PRIORITY_USER + 1,
        );

        let win = Window::builder()
            .application(app)
            .title("Niri Window Island")
            .resizable(false)
            .decorated(false)
            .build();
        win.add_css_class("island-win");

        win.init_layer_shell();
        win.set_layer(Layer::Overlay);
        win.set_namespace("niri-window-island");
        win.set_keyboard_mode(KeyboardMode::None);
        win.set_anchor(Edge::Top, true);
        win.set_exclusive_zone(-1);

        let root = GtkBox::new(Orientation::Vertical, 0);
        root.set_halign(Align::Center);

        // 3px invisible magnetic hover strip at topmost center
        let sensor = GtkBox::new(Orientation::Horizontal, 0);
        sensor.add_css_class("island-sensor");
        sensor.set_halign(Align::Center);
        root.append(&sensor);

        let rev = Revealer::builder()
            .transition_type(RevealerTransitionType::SlideDown)
            .transition_duration(160)
            .reveal_child(false)
            .build();

        let pill = GtkBox::new(Orientation::Horizontal, 0);
        pill.add_css_class("island-pill");
        pill.set_halign(Align::Center);
        pill.set_valign(Align::Center);

        let app_icon = GtkImage::from_icon_name("application-x-executable-symbolic");
        app_icon.set_pixel_size(18);
        pill.append(&app_icon);

        let title_lbl = Label::new(Some("Desktop"));
        title_lbl.add_css_class("island-title");
        title_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        title_lbl.set_max_width_chars(34);
        pill.append(&title_lbl);

        let sep = GtkBox::new(Orientation::Vertical, 0);
        sep.add_css_class("island-sep");
        sep.set_valign(Align::Center);
        pill.append(&sep);

        let mk_btn = |icons: &[&str], tip: &str, extra_cls: Option<&str>| -> Button {
            let b = Button::new();
            b.add_css_class("island-btn");
            if let Some(c) = extra_cls {
                b.add_css_class(c);
            }
            b.set_tooltip_text(Some(tip));
            b.set_valign(Align::Center);
            b.set_halign(Align::Center);

            let chosen = if let Some(disp) = Display::default() {
                let theme = gtk4::IconTheme::for_display(&disp);
                icons.iter().copied().find(|n| theme.has_icon(n)).unwrap_or(icons[0])
            } else {
                icons[0]
            };

            let center = GtkBox::new(Orientation::Horizontal, 0);
            center.set_hexpand(true);
            center.set_vexpand(true);
            center.set_halign(Align::Center);
            center.set_valign(Align::Center);
            let img = GtkImage::from_icon_name(chosen);
            img.set_pixel_size(14);
            center.append(&img);
            b.set_child(Some(&center));
            b
        };

        let b_float = mk_btn(&["window-restore-symbolic", "view-paged-symbolic"], "Toggle Floating", None);
        b_float.connect_clicked(move |_btn| niri_action("toggle-window-floating"));

        let b_center = mk_btn(&["format-justify-center-symbolic", "zoom-fit-best-symbolic"], "Center Column", None);
        b_center.connect_clicked(move |_btn| niri_action("center-column"));

        let b_max = mk_btn(&["window-maximize-symbolic", "view-fullscreen-symbolic"], "Maximize Column", None);
        b_max.connect_clicked(move |_btn| niri_action("maximize-column"));

        let b_full = mk_btn(&["view-fullscreen-symbolic"], "Fullscreen Window", None);
        b_full.connect_clicked(move |_btn| niri_action("fullscreen-window"));

        let b_close = mk_btn(&["window-close-symbolic"], "Close Window", Some("island-close"));
        b_close.connect_clicked(move |_btn| niri_action("close-window"));

        pill.append(&b_float);
        pill.append(&b_center);
        pill.append(&b_max);
        pill.append(&b_full);
        pill.append(&b_close);

        rev.set_child(Some(&pill));
        root.append(&rev);
        win.set_child(Some(&root));

        // Scroll up/down on pill to cycle Niri columns
        let scroll_ctrl = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
        scroll_ctrl.connect_scroll(move |_, _, dy| {
            if dy < 0.0 {
                niri_action("focus-column-left");
            } else if dy > 0.0 {
                niri_action("focus-column-right");
            }
            glib::Propagation::Stop
        });
        pill.add_controller(scroll_ctrl);

        // Middle-click closes window; double-click toggles maximize
        let click_ctrl = GestureClick::new();
        click_ctrl.set_button(0);
        click_ctrl.connect_pressed(move |gesture, n_press, _, _| {
            let btn = gesture.current_button();
            if btn == 2 {
                niri_action("close-window");
            } else if btn == 1 && n_press == 2 {
                niri_action("maximize-column");
            }
        });
        title_lbl.add_controller(click_ctrl);

        // Magnetic hover show / delayed hide on root container
        let hovered = Rc::new(Cell::new(false));
        let hide_gen = Rc::new(Cell::new(0u64));
        let motion = EventControllerMotion::new();

        {
            let hovered = hovered.clone();
            let hide_gen = hide_gen.clone();
            let rev = rev.clone();
            let title_lbl = title_lbl.clone();
            let app_icon = app_icon.clone();
            motion.connect_enter(move |_, _, _| {
                hovered.set(true);
                hide_gen.set(hide_gen.get().wrapping_add(1));
                if let Some((t, aid)) = focused_window_info() {
                    title_lbl.set_text(&t);
                    app_icon.set_icon_name(Some(&resolve_app_icon(&aid)));
                } else {
                    title_lbl.set_text("Empty Workspace");
                    app_icon.set_icon_name(Some("user-desktop-symbolic"));
                }
                rev.set_reveal_child(true);
            });
        }

        {
            let hovered = hovered.clone();
            let hide_gen = hide_gen.clone();
            let rev = rev.clone();
            motion.connect_leave(move |_| {
                hovered.set(false);
                let gen = hide_gen.get().wrapping_add(1);
                hide_gen.set(gen);
                let hovered_c = hovered.clone();
                let hide_gen_c = hide_gen.clone();
                let rev_c = rev.clone();
                glib::timeout_add_local(Duration::from_millis(240), move || {
                    if !hovered_c.get() && hide_gen_c.get() == gen {
                        rev_c.set_reveal_child(false);
                    }
                    glib::ControlFlow::Break
                });
            });
        }
        root.add_controller(motion);

        let init_en = is_enabled();
        win.set_visible(init_en);
        if init_en {
            win.present();
        }

        let last_colors = Rc::new(RefCell::new(read_colors()));
        let enabled_state = Rc::new(Cell::new(init_en));
        let win_w = win.clone();
        let rev_w = rev.clone();
        let title_w = title_lbl.clone();
        let icon_w = app_icon.clone();

        glib::timeout_add_local(Duration::from_millis(250), move || {
            let now_en = is_enabled();
            if now_en != enabled_state.get() {
                enabled_state.set(now_en);
                rev_w.set_reveal_child(false);
                win_w.set_visible(now_en);
                if now_en {
                    win_w.present();
                }
            }
            if now_en {
                let cur_col = read_colors();
                if *last_colors.borrow() != cur_col {
                    *last_colors.borrow_mut() = cur_col;
                    apply_live_css(&dyn_prov);
                }
                if rev_w.reveals_child() {
                    if let Some((t, aid)) = focused_window_info() {
                        title_w.set_text(&t);
                        icon_w.set_icon_name(Some(&resolve_app_icon(&aid)));
                    } else {
                        title_w.set_text("Empty Workspace");
                        icon_w.set_icon_name(Some("user-desktop-symbolic"));
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    });

    app.run();
}
