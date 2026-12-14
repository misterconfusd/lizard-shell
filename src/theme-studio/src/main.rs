use gtk4::gdk_pixbuf::Pixbuf;
use gtk4::gdk::{self, Display};
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CheckButton, DrawingArea, GestureDrag, Scale, ToggleButton,
    CssProvider, DropDown, Entry, EventControllerKey, FlowBox, FlowBoxChild, Grid, Label,
    Orientation, Picture, PolicyType, ScrolledWindow, SelectionMode, Stack, StackSwitcher,
    GestureClick, StackTransitionType, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    rc::Rc,
    sync::mpsc,
    thread,
    time::Duration,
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
window.ts-win, window.ts-win.background { background: transparent; border: none; box-shadow: none; }
.ts-drawer { border-radius: 14px; padding: 14px; }
.ts-title { font-weight: 800; font-size: 9; }
.ts-sub { font-size: 9; opacity: 0.78; }
dropdown button { background: rgba(128,128,128,0.14); border: 1px solid rgba(128,128,128,0.22); border-radius: 8px; padding: 4px 8px; min-height: 28px; font-size: 9; }
.ts-card { background: rgba(128,128,128,0.10); border: 1px solid rgba(128,128,128,0.18); border-radius: 11px; padding: 10px 12px; }
.ts-input { border-radius: 9px; padding: 4px 10px; min-height: 30px; border: 1px solid rgba(128,128,128,0.22); outline: none; }
.ts-btn { background: rgba(128,128,128,0.15); border-radius: 8px; padding: 7px 10px; border: 1px solid rgba(128,128,128,0.14); font-weight: 600; font-size: 9; }
.ts-btn:hover { background: rgba(128,128,128,0.25); }
.ts-btn.accent { font-weight: 800; border: none; }
.ts-wall-item { border-radius: 9px; padding: 4px; background: rgba(128,128,128,0.08); border: 2px solid transparent; }
.ts-wall-item picture { border-radius: 6px; }
.ts-swatch-dot { min-width: 13px; min-height: 13px; border-radius: 999px; border: 1px solid rgba(128,128,128,0.35); }
.ts-role-btn { border-radius: 8px; padding: 5px 7px; background: rgba(128,128,128,0.12); border: 1.5px solid transparent; font-size: 9; font-weight: 700; }
.ts-role-btn:checked { background: rgba(128,128,128,0.26); border-color: currentColor; }
stackswitcher { background: rgba(128,128,128,0.12); border-radius: 9px; padding: 3px; }
stackswitcher button { border-radius: 7px; padding: 4px 10px; background: transparent; border: none; }
stackswitcher button:checked { font-weight: 800; }
popover.background > contents { border-radius: 10px; padding: 6px; }
scrollbar, scrollbar trough, scrollbar slider { min-width: 0; min-height: 0; opacity: 0; }
";

const PRESETS: [(&str, &str, &str, &str, &str, &str); 8] = [
    ("Catppuccin Mocha", "#cba6f7", "#11111b", "#1e1e2e", "#f4f6fb", "#cba6f7"),
    ("Emerald Forest",   "#34d399", "#0b1410", "#13221b", "#eefaf3", "#34d399"),
    ("Monochrome Noir",  "#e4e4e7", "#0d0d0f", "#1a1a1f", "#fafafa", "#a1a1aa"),
    ("Rosé Pine",        "#ebbcba", "#191724", "#26233a", "#f5f3ff", "#ebbcba"),
    ("Tokyo Night",      "#7aa2f7", "#13141c", "#1f2335", "#eff3ff", "#7aa2f7"),
    ("Gruvbox Dark",     "#fabd2f", "#1d2021", "#282828", "#fbf1c7", "#fabd2f"),
    ("Nord Frost",       "#88c0d0", "#1e222a", "#2e3440", "#f4f7fb", "#88c0d0"),
    ("Dracula",          "#bd93f9", "#1e1f29", "#282a36", "#f8f8f2", "#bd93f9"),
];
fn spawn_sh(cmd: &str) {
    let _ = Command::new("bash").args(["-c", cmd]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn hex_to_rgba(hx: &str, a: f32) -> String {
    let h = hx.trim_start_matches('#');
    if h.len() >= 6 {
        let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(18);
        let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(18);
        let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(28);
        return format!("rgba({}, {}, {}, {})", r, g, b, a);
    }
    format!("rgba(18, 18, 28, {})", a)
}

fn hex_to_rgb_f64(hx: &str) -> (f64, f64, f64) {
    let h = hx.trim().trim_start_matches('#');
    if h.len() >= 6 {
        let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(203) as f64 / 255.0;
        let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(166) as f64 / 255.0;
        let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(247) as f64 / 255.0;
        (r, g, b)
    } else { (0.8, 0.65, 0.97) }
}

fn rgb_to_hex_f64(r: f64, g: f64, b: f64) -> String {
    format!("#{:02x}{:02x}{:02x}", (r.clamp(0.0, 1.0) * 255.0).round() as u8, (g.clamp(0.0, 1.0) * 255.0).round() as u8, (b.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn hsv_to_rgb(h_deg: f64, s: f64, v: f64) -> (f64, f64, f64) {
    let c = v * s;
    let h = (h_deg.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r1, g1, b1) = match h as i32 {
        0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x),
        3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x),
    };
    let m = v - c;
    (r1 + m, g1 + m, b1 + m)
}

fn rgb_to_hsv(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-6 { 0.0 }
        else if (max - r).abs() < 1e-6 { 60.0 * (((g - b) / d).rem_euclid(6.0)) }
        else if (max - g).abs() < 1e-6 { 60.0 * (((b - r) / d) + 2.0) }
        else { 60.0 * (((r - g) / d) + 4.0) };
    let s = if max < 1e-6 { 0.0 } else { d / max };
    (h, s, max)
}

fn build_wheel_surface(size: i32) -> Option<gtk4::cairo::ImageSurface> {
    let mut surf = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, size, size).ok()?;
    let stride = surf.stride() as usize;
    let cx = size as f64 / 2.0;
    let rad = cx - 2.0;
    {
        let mut data = surf.data().ok()?;
        for y in 0..size {
            for x in 0..size {
                let dx = x as f64 - cx;
                let dy = y as f64 - cx;
                let dist = (dx * dx + dy * dy).sqrt();
                let idx = (y as usize) * stride + (x as usize) * 4;
                if dist <= rad + 1.0 {
                    let sat = (dist / rad).clamp(0.0, 1.0);
                    let hue = dy.atan2(dx).to_degrees().rem_euclid(360.0);
                    let (r, g, b) = hsv_to_rgb(hue, sat, 1.0);
                    let a = ((rad + 1.0 - dist).clamp(0.0, 1.0) * 255.0) as u8;
                    let af = a as f64 / 255.0;
                    data[idx] = ((b * af) * 255.0) as u8;
                    data[idx + 1] = ((g * af) * 255.0) as u8;
                    data[idx + 2] = ((r * af) * 255.0) as u8;
                    data[idx + 3] = a;
                }
            }
        }
    }
    surf.flush();
    Some(surf)
}

fn read_waybar_colors() -> (String, String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let (mut pri, mut bg, mut surf, mut txt, mut brd) = ("#cba6f7".into(), "#11111b".into(), "#1e1e2e".into(), "#f4f6fb".into(), "#cba6f7".into());
    if let Ok(content) = fs::read_to_string(format!("{}/.config/waybar/colors.css", home)) {
        for line in content.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                if let Some(idx) = line.find('#') {
                    let hex: String = line[idx..].chars().take(7).collect();
                    if hex.len() == 7 {
                        match p[1] {
                            "blue" | "mauve" => pri = hex,
                            "base" | "bg" => bg = hex,
                            "surface" => surf = hex,
                            "text" => txt = hex,
                            "border" => brd = hex,
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    (pri, bg, surf, txt, brd)
}

fn apply_live_css(prov: &CssProvider, pri: &str, bg: &str, surf: &str, txt: &str, brd: &str) {
    let live = format!(
        ".ts-drawer {{ background-color: {bg}; color: {txt}; border: 2px solid {brd}; }}
         .ts-btn {{ color: {txt}; }}
         .ts-input {{ background-color: {surf}; color: {txt}; }}
         .ts-btn.accent, stackswitcher button:checked {{ background-color: {pri}; color: {bg}; }}
         stackswitcher button:checked label {{ color: {bg}; }}
         flowboxchild:selected .ts-wall-item {{ background-color: {sel_bg}; border: 2px solid {brd}; }}
         flowboxchild:selected .ts-wall-item label {{ color: {pri}; font-weight: 700; }}
         .sw-pri {{ background-color: {pri}; }} .sw-bg {{ background-color: {bg}; }}
         .sw-surf {{ background-color: {surf}; }} .sw-txt {{ background-color: {txt}; }} .sw-brd {{ background-color: {brd}; }}
         popover.background > contents {{ background-color: {bg}; color: {txt}; border: 2px solid {brd}; }}",
        bg = bg, surf = surf, txt = txt, brd = brd, pri = pri, sel_bg = hex_to_rgba(pri, 0.22),
    );
    prov.load_from_data(&live);
}

fn list_wallpapers(wall_dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(wall_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if let Some(ext) = p.extension().and_then(|s| s.to_str()).map(|s| s.to_lowercase()) {
                if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") { files.push(p); }
            }
        }
    }
    files.sort_by_key(|p| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase());
    files
}

fn main() {
    let app = Application::builder().application_id("local.niri.themestudio").flags(ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(|app| {
        let home = std::env::var("HOME").unwrap_or_default();
        let wall_dir = PathBuf::from(format!("{}/Pictures/Wallpapers", home));
        let thumb_dir = PathBuf::from(format!("{}/.cache/theme-studio-thumbs", home));
        let _ = fs::create_dir_all(&wall_dir);
        let _ = fs::create_dir_all(&thumb_dir);

        let display = Display::default().unwrap();
        let p_st = CssProvider::new(); p_st.load_from_data(STATIC_CSS);
        gtk4::style_context_add_provider_for_display(&display, &p_st, gtk4::STYLE_PROVIDER_PRIORITY_USER);

        let p_dy = CssProvider::new();
        let (pri, bg, surf, txt, brd) = read_waybar_colors();
        apply_live_css(&p_dy, &pri, &bg, &surf, &txt, &brd);
        gtk4::style_context_add_provider_for_display(&display, &p_dy, gtk4::STYLE_PROVIDER_PRIORITY_USER + 2);

        let is_left = fs::read_to_string(format!("{}/.cache/cc.side", home)).unwrap_or_default().trim() == "left";
        let _side_edge = if is_left { Edge::Left } else { Edge::Right };

        // Matches Niri app window height exactly (Top + Bottom anchored with 5px gap)
        let win = Window::builder().application(app).title("Theme Studio").default_width(380).build();
        win.add_css_class("ts-win");
        win.init_layer_shell();
        win.set_layer(Layer::Top);
        win.set_namespace("theme-studio");
        win.set_keyboard_mode(KeyboardMode::OnDemand);
        for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            win.set_anchor(e, true);
        }

        let kc = EventControllerKey::new();
        let app_k = app.clone();
        kc.connect_key_pressed(move |_, k, _, _| {
            if k == gdk::Key::Escape { app_k.quit(); glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        win.add_controller(kc);

        let drawer = GtkBox::new(Orientation::Vertical, 10);
        drawer.add_css_class("ts-drawer");
        drawer.set_size_request(380, -1);
        drawer.set_hexpand(false);
        drawer.set_vexpand(true);
        let header = GtkBox::new(Orientation::Horizontal, 8);
        let title_col = GtkBox::new(Orientation::Vertical, 4);
        title_col.set_hexpand(true);
        let title = Label::new(Some("Theme Studio")); title.add_css_class("ts-title"); title.set_xalign(0.0);
        let swatch_row = GtkBox::new(Orientation::Horizontal, 5);
        for cls in ["sw-pri", "sw-bg", "sw-surf", "sw-txt", "sw-brd"] {
            let d = GtkBox::new(Orientation::Horizontal, 0);
            d.add_css_class("ts-swatch-dot"); d.add_css_class(cls);
            swatch_row.append(&d);
        }
        title_col.append(&title); title_col.append(&swatch_row);

        let stack = Stack::builder().transition_type(StackTransitionType::SlideLeftRight).transition_duration(180).vexpand(true).hexpand(false).build();
        let switcher = StackSwitcher::builder().stack(&stack).build(); switcher.set_valign(Align::Center);
        header.append(&title_col); header.append(&switcher); drawer.append(&header);

        let w_box = GtkBox::new(Orientation::Vertical, 8); w_box.set_hexpand(false);
        let filter_entry = Entry::new(); filter_entry.add_css_class("ts-input"); filter_entry.set_placeholder_text(Some("Filter wallpapers..."));
        w_box.append(&filter_entry);

        let sc = ScrolledWindow::builder().vexpand(true).hexpand(false).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::Automatic).build();
        let flow = FlowBox::builder().valign(Align::Start).max_children_per_line(2).min_children_per_line(2).selection_mode(SelectionMode::Single).row_spacing(8).column_spacing(8).homogeneous(true).build();
        sc.set_child(Some(&flow)); w_box.append(&sc);

        let filter_c = filter_entry.clone();
        flow.set_filter_func(move |child| {
            let q = filter_c.text().trim().to_lowercase();
            q.is_empty() || child.widget_name().to_string().to_lowercase().contains(&q)
        });
        let flow_f = flow.clone();
        filter_entry.connect_changed(move |_| flow_f.invalidate_filter());

        let ctrl_card = GtkBox::new(Orientation::Vertical, 8); ctrl_card.add_css_class("ts-card");
        let opts_row = GtkBox::new(Orientation::Horizontal, 6);
        let scheme_dd = DropDown::from_strings(&["Vibrant", "Expressive", "Tonal Spot", "Fidelity", "Neutral", "Monochrome"]);
        scheme_dd.set_selected(0); scheme_dd.set_hexpand(true);
        let mode_dd = DropDown::from_strings(&["Fill", "Fit", "Center", "Tile", "Stretch"]);
        mode_dd.set_selected(0);
        opts_row.append(&scheme_dd); opts_row.append(&mode_dd); ctrl_card.append(&opts_row);

        let act_row = GtkBox::new(Orientation::Horizontal, 8);
        let auto_matugen = CheckButton::with_label("Matugen"); auto_matugen.set_active(true);
        let wall_lbl = Label::new(Some("Pick a wallpaper")); wall_lbl.add_css_class("ts-sub");
        wall_lbl.set_xalign(0.0); wall_lbl.set_width_chars(14); wall_lbl.set_max_width_chars(14);
        wall_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::Middle); wall_lbl.set_hexpand(true);
        let apply_wall_btn = Button::with_label("Apply"); apply_wall_btn.add_css_class("ts-btn"); apply_wall_btn.add_css_class("accent");
        act_row.append(&wall_lbl); act_row.append(&auto_matugen); act_row.append(&apply_wall_btn);
        ctrl_card.append(&act_row); w_box.append(&ctrl_card);

        let selected_wall: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));
        let idx_to_path: Rc<RefCell<Vec<PathBuf>>> = Rc::new(RefCell::new(Vec::new()));
        let (sel_c, idx_c, lbl_c) = (selected_wall.clone(), idx_to_path.clone(), wall_lbl.clone());
        flow.connect_selected_children_changed(move |fb| {
            if let Some(child) = fb.selected_children().first() {
                if let Some(p) = idx_c.borrow().get(child.index() as usize) {
                    *sel_c.borrow_mut() = Some(p.clone());
                    lbl_c.set_text(&p.file_name().unwrap_or_default().to_string_lossy());
                }
            }
        });
        let do_apply_wall = {
            let (sel_w, md, sd, am, dy_prov) = (selected_wall.clone(), mode_dd.clone(), scheme_dd.clone(), auto_matugen.clone(), p_dy.clone());
            move || {
                let Some(path) = sel_w.borrow().clone() else { return; };
                let p_str = path.to_string_lossy().to_string();
                let idx = md.selected() as usize;
                let smode = ["fill", "fit", "center", "tile", "stretch"].get(idx).unwrap_or(&"fill");
                let xmode = [5, 4, 1, 2, 3].get(idx).unwrap_or(&5);
                let sch = ["scheme-vibrant", "scheme-expressive", "scheme-tonal-spot", "scheme-fidelity", "scheme-neutral", "scheme-monochrome"].get(sd.selected() as usize).unwrap_or(&"scheme-vibrant");
                spawn_sh(&format!("sed -i 's|^wallpaper =.*|wallpaper = {}|' ~/.config/waypaper/config.ini; pkill -9 swaybg 2>/dev/null || true; swaybg -i \"{}\" -m {} &", p_str, p_str, smode));
                spawn_sh(&format!("for p in $(xfconf-query -c xfce4-desktop -l 2>/dev/null | grep 'last-image'); do xfconf-query -c xfce4-desktop -p \"$p\" -s \"{}\"; done; for p in $(xfconf-query -c xfce4-desktop -l 2>/dev/null | grep 'image-style'); do xfconf-query -c xfce4-desktop -p \"$p\" -s {}; done", p_str, xmode));
                if am.is_active() {
                    let cmd = format!("matugen image -m dark --type {} --source-color-index 0 \"{}\"", sch, p_str);
                    spawn_sh(&format!("{} && echo '{}' > ~/.config/matugen/last-theme.sh", cmd, cmd));
                    let d2 = dy_prov.clone();
                    glib::timeout_add_local_once(Duration::from_millis(900), move || {
                        let (p, b, s, t, r) = read_waybar_colors();
                        apply_live_css(&d2, &p, &b, &s, &t, &r);
                    });
                }
            }
        };
        let daw1 = do_apply_wall.clone(); apply_wall_btn.connect_clicked(move |_| daw1());
        let daw2 = do_apply_wall.clone(); flow.connect_child_activated(move |_, _| daw2());

        let (tx, rx) = mpsc::channel::<(PathBuf, PathBuf)>();
        let _ = thread::Builder::new().stack_size(128 * 1024).spawn(move || {
            for path in list_wallpapers(&wall_dir) {
                let thumb = thumb_dir.join(format!("{}.png", path.file_name().unwrap_or_default().to_string_lossy()));
                if !thumb.exists() {
                    if let Ok(pb) = Pixbuf::from_file_at_scale(&path, 156, 88, true) { let _ = pb.savev(&thumb, "png", &[]); }
                }
                if thumb.exists() { let _ = tx.send((path, thumb)); }
            }
        });

        let (flow_c, idx_add) = (flow.clone(), idx_to_path.clone());
        glib::timeout_add_local(Duration::from_millis(40), move || {
            for _ in 0..4 {
                let Ok((path, thumb)) = rx.try_recv() else { break; };
                let fname = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                idx_add.borrow_mut().push(path);
                let item = GtkBox::new(Orientation::Vertical, 4); item.add_css_class("ts-wall-item");
                let pic = Picture::for_filename(&thumb); pic.set_can_shrink(true); pic.set_size_request(156, 88); pic.set_content_fit(gtk4::ContentFit::Cover);
                let lbl = Label::new(Some(&fname)); lbl.add_css_class("ts-sub"); lbl.set_width_chars(15); lbl.set_max_width_chars(15); lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                item.append(&pic); item.append(&lbl);
                let child = FlowBoxChild::new(); child.set_widget_name(&fname); child.set_child(Some(&item));
                flow_c.append(&child);
            }
            glib::ControlFlow::Continue
        });
        stack.add_titled(&w_box, Some("wall"), "Wallpapers");

        let c_box = GtkBox::new(Orientation::Vertical, 10);
        let g_card = GtkBox::new(Orientation::Vertical, 10); g_card.add_css_class("ts-card");
        let role_colors: Rc<RefCell<HashMap<String, String>>> = Rc::new(RefCell::new(HashMap::new()));
        for (k, v) in [("primary", &pri), ("background", &bg), ("surface", &surf), ("text", &txt), ("border", &brd)] {
            role_colors.borrow_mut().insert(k.to_string(), v.clone());
        }
        let active_role = Rc::new(RefCell::new("primary".to_string()));
        let init_rgb = hex_to_rgb_f64(&pri);
        let wheel_hsv = Rc::new(Cell::new(rgb_to_hsv(init_rgb.0, init_rgb.1, init_rgb.2)));
        let syncing = Rc::new(Cell::new(false));

        let roles_row = GtkBox::new(Orientation::Horizontal, 4); roles_row.set_homogeneous(true);
        let hex_entry = Entry::builder().text(&pri).max_length(7).build();
        hex_entry.add_css_class("ts-input"); hex_entry.set_width_chars(9);
        let val_scale = Scale::with_range(Orientation::Horizontal, 0.0, 1.0, 0.01);
        val_scale.set_value(wheel_hsv.get().2); val_scale.set_hexpand(true);
        let wheel_area = DrawingArea::new();
        wheel_area.set_content_width(184); wheel_area.set_content_height(184); wheel_area.set_halign(Align::Center);

        let mut grp: Option<ToggleButton> = None;
        for (lbl_txt, key) in [("Accent", "primary"), ("Bg", "background"), ("Card", "surface"), ("Text", "text"), ("Edge", "border")] {
            let tb = ToggleButton::new(); tb.add_css_class("ts-role-btn");
            if let Some(ref g) = grp { tb.set_group(Some(g)); } else { grp = Some(tb.clone()); tb.set_active(true); }
            let box_in = GtkBox::new(Orientation::Horizontal, 4); box_in.set_halign(Align::Center);
            let dot = GtkBox::new(Orientation::Horizontal, 0); dot.add_css_class("ts-swatch-dot");
            dot.add_css_class(match key { "primary" => "sw-pri", "background" => "sw-bg", "surface" => "sw-surf", "text" => "sw-txt", _ => "sw-brd" });
            box_in.append(&dot); box_in.append(&Label::new(Some(lbl_txt))); tb.set_child(Some(&box_in));

            let (ar, rc, wh, vs, he, wa, sy) = (active_role.clone(), role_colors.clone(), wheel_hsv.clone(), val_scale.clone(), hex_entry.clone(), wheel_area.clone(), syncing.clone());
            let k_str = key.to_string();
            tb.connect_toggled(move |b| {
                if b.is_active() {
                    *ar.borrow_mut() = k_str.clone();
                    if let Some(hx) = rc.borrow().get(&k_str).cloned() {
                        let (r, g, bl) = hex_to_rgb_f64(&hx);
                        let hsv = rgb_to_hsv(r, g, bl);
                        wh.set(hsv); sy.set(true);
                        vs.set_value(hsv.2); he.set_text(&hx); sy.set(false);
                        wa.queue_draw();
                    }
                }
            });
            roles_row.append(&tb);
        }
        g_card.append(&roles_row); g_card.append(&wheel_area);
        let wheel_surf = build_wheel_surface(184);
        {
            let (wh, ws) = (wheel_hsv.clone(), wheel_surf.clone());
            wheel_area.set_draw_func(move |_, cr, w, h| {
                let (cx, cy, rad) = (w as f64 / 2.0, h as f64 / 2.0, (w.min(h) as f64 / 2.0) - 4.0);
                let (hue, sat, val) = wh.get();
                if let Some(ref sf) = ws { let _ = cr.set_source_surface(sf, 0.0, 0.0); let _ = cr.paint(); }
                if val < 0.99 { cr.set_source_rgba(0.0, 0.0, 0.0, 1.0 - val); cr.arc(cx, cy, rad + 1.0, 0.0, std::f64::consts::TAU); let _ = cr.fill(); }
                let ang = hue.to_radians();
                let (mx, my) = (cx + sat * rad * ang.cos(), cy + sat * rad * ang.sin());
                cr.set_line_width(2.5); cr.set_source_rgba(0.0, 0.0, 0.0, 0.65); cr.arc(mx, my, 7.5, 0.0, std::f64::consts::TAU); let _ = cr.stroke();
                cr.set_line_width(2.0); cr.set_source_rgb(1.0, 1.0, 1.0); cr.arc(mx, my, 6.0, 0.0, std::f64::consts::TAU); let _ = cr.stroke();
            });
        }

        let update_from_hsv = {
            let (ar, rc, wh, he, wa, dy_p, sy) = (active_role.clone(), role_colors.clone(), wheel_hsv.clone(), hex_entry.clone(), wheel_area.clone(), p_dy.clone(), syncing.clone());
            Rc::new(move |h: f64, sat: f64, v: f64| {
                wh.set((h, sat, v));
                let (r, g, b) = hsv_to_rgb(h, sat, v);
                let hx = rgb_to_hex_f64(r, g, b);
                rc.borrow_mut().insert(ar.borrow().clone(), hx.clone());
                sy.set(true); he.set_text(&hx); sy.set(false);
                let m = rc.borrow();
                apply_live_css(&dy_p, m.get("primary").unwrap(), m.get("background").unwrap(), m.get("surface").unwrap(), m.get("text").unwrap(), m.get("border").unwrap());
                wa.queue_draw();
            })
        };

        {
            let (wh, upd, wa) = (wheel_hsv.clone(), update_from_hsv.clone(), wheel_area.clone());
            let pick_xy = Rc::new(move |x: f64, y: f64| {
                let (cx, cy) = (wa.width() as f64 / 2.0, wa.height() as f64 / 2.0);
                let rad = (cx.min(cy) - 4.0).max(1.0);
                let (dx, dy) = (x - cx, y - cy);
                upd(dy.atan2(dx).to_degrees().rem_euclid(360.0), ((dx * dx + dy * dy).sqrt() / rad).clamp(0.0, 1.0), wh.get().2);
            });
            let drag = GestureDrag::new();
            let p1 = pick_xy.clone(); drag.connect_drag_begin(move |_, x, y| p1(x, y));
            let p2 = pick_xy.clone(); drag.connect_drag_update(move |g, dx, dy| if let Some((sx, sy)) = g.start_point() { p2(sx + dx, sy + dy); });
            wheel_area.add_controller(drag);
        }
        {
            let (wh, upd, sy) = (wheel_hsv.clone(), update_from_hsv.clone(), syncing.clone());
            val_scale.connect_value_changed(move |sc| { if !sy.get() { let (h, sat, _) = wh.get(); upd(h, sat, sc.value()); } });
        }
        {
            let (ar, rc, wh, vs, wa, dy_p, sy) = (active_role.clone(), role_colors.clone(), wheel_hsv.clone(), val_scale.clone(), wheel_area.clone(), p_dy.clone(), syncing.clone());
            hex_entry.connect_changed(move |en| {
                if sy.get() { return; }
                let clean = en.text().trim().trim_start_matches('#').to_string();
                if clean.len() == 6 && u32::from_str_radix(&clean, 16).is_ok() {
                    let hx = format!("#{}", clean.to_lowercase());
                    let (r, g, b) = hex_to_rgb_f64(&hx);
                    let hsv = rgb_to_hsv(r, g, b);
                    wh.set(hsv); sy.set(true); vs.set_value(hsv.2); sy.set(false);
                    rc.borrow_mut().insert(ar.borrow().clone(), hx);
                    let m = rc.borrow();
                    apply_live_css(&dy_p, m.get("primary").unwrap(), m.get("background").unwrap(), m.get("surface").unwrap(), m.get("text").unwrap(), m.get("border").unwrap());
                    wa.queue_draw();
                }
            });
        }
        let ctrl_row = GtkBox::new(Orientation::Horizontal, 8);
        let b_lbl = Label::new(Some("Shade")); b_lbl.add_css_class("ts-sub");
        ctrl_row.append(&b_lbl); ctrl_row.append(&val_scale); ctrl_row.append(&hex_entry);
        g_card.append(&ctrl_row); c_box.append(&g_card);

        let apply_grade = {
            let (rc, dy_prov) = (role_colors.clone(), p_dy.clone());
            move || {
                let m = rc.borrow();
                let (p, b, s, t, r) = (m["primary"].clone(), m["background"].clone(), m["surface"].clone(), m["text"].clone(), m["border"].clone());
                apply_live_css(&dy_prov, &p, &b, &s, &t, &r);
                let home = std::env::var("HOME").unwrap_or_default();
                let json = format!("{{\n  \"primary\": \"{}\",\n  \"background\": \"{}\",\n  \"surface\": \"{}\",\n  \"text\": \"{}\",\n  \"border\": \"{}\"\n}}\n", p, b, s, t, r);
                let _ = fs::write(format!("{}/.config/matugen/custom-grade.json", home), json);
                let cmd = format!("python3 \"{}/.config/matugen/apply-grade.py\"", home);
                spawn_sh(&format!("{} && echo '{}' > ~/.config/matugen/last-theme.sh", cmd, cmd));
            }
        };

        let p_card = GtkBox::new(Orientation::Vertical, 8); p_card.add_css_class("ts-card");
        let p_hdr = Label::new(Some("Curated Dark Palettes")); p_hdr.set_xalign(0.0); p_card.append(&p_hdr);
        let p_grid = Grid::builder().row_spacing(6).column_spacing(6).column_homogeneous(true).build();
        for (i, (name, acc, p_bg, p_surf, p_txt, p_brd)) in PRESETS.iter().enumerate() {
            let btn = Button::with_label(name); btn.add_css_class("ts-btn");
            let (a, b, s_c, t, d) = (acc.to_string(), p_bg.to_string(), p_surf.to_string(), p_txt.to_string(), p_brd.to_string());
            let (rc, ar, wh, vs, he, wa, sy, ag) = (role_colors.clone(), active_role.clone(), wheel_hsv.clone(), val_scale.clone(), hex_entry.clone(), wheel_area.clone(), syncing.clone(), apply_grade.clone());
            btn.connect_clicked(move |_| {
                let mut m = rc.borrow_mut();
                m.insert("primary".into(), a.clone()); m.insert("background".into(), b.clone());
                m.insert("surface".into(), s_c.clone()); m.insert("text".into(), t.clone()); m.insert("border".into(), d.clone());
                if let Some(hx) = m.get(&*ar.borrow()).cloned() {
                    let (r, g, bl) = hex_to_rgb_f64(&hx); let hsv = rgb_to_hsv(r, g, bl);
                    wh.set(hsv); sy.set(true); vs.set_value(hsv.2); he.set_text(&hx); sy.set(false);
                    wa.queue_draw();
                }
                drop(m); ag();
            });
            p_grid.attach(&btn, (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        p_card.append(&p_grid); c_box.append(&p_card);

        let apply_col_btn = Button::with_label("Apply Custom Grade"); apply_col_btn.add_css_class("ts-btn"); apply_col_btn.add_css_class("accent");
        let ag_btn = apply_grade.clone(); apply_col_btn.connect_clicked(move |_| ag_btn());
        c_box.append(&apply_col_btn);

        let c_sc = ScrolledWindow::builder().vexpand(true).hexpand(false).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::Automatic).build();
        c_sc.set_child(Some(&c_box)); stack.add_titled(&c_sc, Some("colors"), "Colors");
        if std::env::var("TS_TAB").unwrap_or_default() == "colors" { stack.set_visible_child_name("colors"); }

        drawer.append(&stack); drawer.set_margin_top(5); drawer.set_margin_bottom(5); drawer.set_margin_start(5); drawer.set_margin_end(5);
        let root_row = GtkBox::new(Orientation::Horizontal, 0);
        let backdrop = GtkBox::new(Orientation::Horizontal, 0); backdrop.set_hexpand(true); backdrop.set_vexpand(true);
        if is_left { root_row.append(&drawer); root_row.append(&backdrop); } else { root_row.append(&backdrop); root_row.append(&drawer); }
        let bg_click = GestureClick::new();
        bg_click.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let (app_bg, dr_c, rr_c) = (app.clone(), drawer.clone(), root_row.clone());
        bg_click.connect_pressed(move |_, _, x, _y| {
            let dw = dr_c.width().max(380) as f64 + 12.0;
            let rw = rr_c.width() as f64;
            let outside = if is_left { x > dw } else { x < (rw - dw) };
            if outside {
                app_bg.quit();
            }
        });
        root_row.add_controller(bg_click);
        win.set_child(Some(&root_row)); win.present();
    });
    app.run();
}
