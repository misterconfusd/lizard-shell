use gtk4::gdk_pixbuf::Pixbuf;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, CheckButton, DrawingArea, GestureDrag, Scale, ToggleButton,
    CssProvider, DropDown, Entry, FlowBox, FlowBoxChild, Grid, Label,
    Orientation, Picture, PolicyType, ScrolledWindow, SelectionMode, Stack, StackSwitcher, StackTransitionType,
};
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


const PRESETS: [(&str, &str, &str, &str, &str, &str); 8] = [
    ("Catppuccin Mocha", "#cba6f7", "#050608", "#0e0f13", "#e6e8f0", "#2a2836"),
    ("Emerald Forest",   "#34d399", "#050608", "#0d100f", "#e6f0ec", "#24302b"),
    ("Monochrome Noir",  "#e4e4e7", "#050608", "#0e0e10", "#f0f0f2", "#28282c"),
    ("Rosé Pine",        "#ebbcba", "#050608", "#0f0d10", "#f0eaec", "#30272b"),
    ("Tokyo Night",      "#7aa2f7", "#050608", "#0d0e13", "#e6ebfa", "#252938"),
    ("Gruvbox Dark",     "#fabd2f", "#050608", "#0f0e0c", "#f2ede2", "#302c22"),
    ("Nord Frost",       "#88c0d0", "#050608", "#0d0f12", "#e8eff5", "#252d34"),
    ("Dracula",          "#bd93f9", "#050608", "#0e0d12", "#eceaf5", "#2b2736"),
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
    if let Ok(content) = fs::read_to_string(format!("{}/.config/lizard-shell/colors.css", home)) {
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
        "window, window.background, .ms-win, .ms-root {{ background-color: {bg}; color: {txt}; }}
         .ms-side, .ms-card, .ms-row {{ background-color: {surf}; color: {txt}; border-color: {brd}; }}
         .ts-drawer {{ background-color: {bg}; color: {txt}; border: 2px solid {brd}; }}
         .ts-wall-item {{ border-radius: 14px; padding: 4px; }}
         .ts-wall-sq {{ border-radius: 12px; }}
         scale > trough {{ background-color: alpha({txt}, 0.18); min-height: 6px; border-radius: 99px; }}
         scale > trough > highlight {{ background-color: {pri}; min-height: 6px; border-radius: 99px; }}
         scale > trough > slider {{ opacity: 1; padding: 6px; min-width: 6px; min-height: 6px; background-image: none; background-color: {txt}; box-shadow: 0 1px 4px rgba(0, 0, 0, 0.55); border: 2px solid {pri}; border-radius: 99px; margin: -6px 0; }}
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

pub fn build_appearance_page(_p_dy: &CssProvider) -> GtkBox {
        let home = std::env::var("HOME").unwrap_or_default();
        let wall_dir = PathBuf::from(format!("{}/Pictures/Wallpapers", home));
        let thumb_dir = PathBuf::from(format!("{}/.cache/theme-studio-thumbs-sq", home));
        let _ = fs::create_dir_all(&wall_dir);
        let _ = fs::create_dir_all(&thumb_dir);
        let p_dy = CssProvider::new(); if let Some(d) = gtk4::gdk::Display::default() { gtk4::style_context_add_provider_for_display(&d, &p_dy, gtk4::STYLE_PROVIDER_PRIORITY_USER + 3); }
        let (pri, bg, surf, txt, brd) = read_waybar_colors();
        let drawer = GtkBox::new(Orientation::Vertical, 10);
        drawer.set_hexpand(true);
        drawer.set_vexpand(true);
        let header = GtkBox::new(Orientation::Horizontal, 8);
        let title_col = GtkBox::new(Orientation::Vertical, 4);
        title_col.set_hexpand(true);
        let title = Label::new(Some("Wallpapers & Color Grade")); title.add_css_class("ts-title"); title.set_xalign(0.0);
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
        let top_bar = GtkBox::new(Orientation::Horizontal, 6);
        let filter_entry = Entry::new(); filter_entry.add_css_class("ts-input"); filter_entry.set_placeholder_text(Some("Search wallpapers...")); filter_entry.set_hexpand(true);
        let btn_rand = Button::with_label("Random"); btn_rand.add_css_class("ts-btn");
        let btn_dir = Button::with_label("Folder"); btn_dir.add_css_class("ts-btn");
        {
            let wd = wall_dir.to_string_lossy().to_string();
            btn_dir.connect_clicked(move |_| { spawn_sh(&format!("setsid -f thunar \"{}\" >/dev/null 2>&1", wd)); });
        }
        top_bar.append(&filter_entry); top_bar.append(&btn_rand); top_bar.append(&btn_dir);
        w_box.append(&top_bar);

        let sc = ScrolledWindow::builder().vexpand(true).hexpand(false).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::Automatic).build();
        let flow = FlowBox::builder().valign(Align::Start).max_children_per_line(3).min_children_per_line(3).selection_mode(SelectionMode::Single).row_spacing(10).column_spacing(10).homogeneous(true).build();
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
        let tone_dd = DropDown::from_strings(&["Dark", "Light"]);
        tone_dd.set_selected(0);
        let mode_dd = DropDown::from_strings(&["Fill", "Fit", "Center", "Tile", "Stretch"]);
        mode_dd.set_selected(0);
        opts_row.append(&scheme_dd); opts_row.append(&tone_dd); opts_row.append(&mode_dd); ctrl_card.append(&opts_row);

        let act_row = GtkBox::new(Orientation::Horizontal, 8);
        let auto_matugen = CheckButton::with_label("Lizard Theme"); auto_matugen.set_active(true);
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
            let (sel_w, md, sd, td, am, dy_prov) = (selected_wall.clone(), mode_dd.clone(), scheme_dd.clone(), tone_dd.clone(), auto_matugen.clone(), p_dy.clone());
            move || {
                let Some(path) = sel_w.borrow().clone() else { return; };
                let p_str = path.to_string_lossy().to_string();
                let idx = md.selected() as usize;
                let smode = ["fill", "fit", "center", "tile", "stretch"].get(idx).unwrap_or(&"fill");
                let xmode = [5, 4, 1, 2, 3].get(idx).unwrap_or(&5);
                let sch = ["scheme-vibrant", "scheme-expressive", "scheme-tonal-spot", "scheme-fidelity", "scheme-neutral", "scheme-monochrome"].get(sd.selected() as usize).unwrap_or(&"scheme-vibrant");
                let tmode = if td.selected() == 1 { "light" } else { "dark" };
                spawn_sh(&format!("sed -i 's|^wallpaper =.*|wallpaper = {}|' ~/.config/waypaper/config.ini; pkill -9 swaybg 2>/dev/null || true; swaybg -i \"{}\" -m {} &", p_str, p_str, smode));
                spawn_sh(&format!("for p in $(xfconf-query -c xfce4-desktop -l 2>/dev/null | grep 'last-image'); do xfconf-query -c xfce4-desktop -p \"$p\" -s \"{}\"; done; for p in $(xfconf-query -c xfce4-desktop -l 2>/dev/null | grep 'image-style'); do xfconf-query -c xfce4-desktop -p \"$p\" -s {}; done", p_str, xmode));
                if am.is_active() {
                    let cmd = format!("lizard-theme image -m {} --type {} --source-color-index 0 \"{}\"", tmode, sch, p_str);
                    spawn_sh(&format!("{} && echo '{}' > ~/.config/matugen/last-theme.sh", cmd, cmd));
                    let d2 = dy_prov.clone();
                    glib::timeout_add_local_once(Duration::from_millis(900), move || {
                        let (p, b, s, t, r) = read_waybar_colors();
                        apply_live_css(&d2, &p, &b, &s, &t, &r);
                    });
                }
            }
        };
        let (_td_c, sd_c, sel_w_t, dy_t) = (tone_dd.clone(), scheme_dd.clone(), selected_wall.clone(), p_dy.clone());
        tone_dd.connect_selected_notify(move |dd| {
            let tmode = if dd.selected() == 1 { "light" } else { "dark" };
            let sch = ["scheme-vibrant", "scheme-expressive", "scheme-tonal-spot", "scheme-fidelity", "scheme-neutral", "scheme-monochrome"].get(sd_c.selected() as usize).unwrap_or(&"scheme-vibrant");
            let wall = sel_w_t.borrow().as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| {
                fs::read_to_string(format!("{}/.config/waypaper/config.ini", std::env::var("HOME").unwrap_or_default()))
                    .unwrap_or_default().lines().find_map(|l| l.strip_prefix("wallpaper = ").map(|v| v.trim().to_string())).unwrap_or_default()
            });
            let cmd = if !wall.is_empty() && Path::new(&wall).exists() {
                format!("lizard-theme image -m {} --type {} \"{}\"", tmode, sch, wall)
            } else {
                format!("lizard-theme color hex \"#cba6f7\" -m {} --type {}", tmode, sch)
            };
            spawn_sh(&format!("{} && echo '{}' > ~/.config/matugen/last-theme.sh", cmd, cmd));
            let d2 = dy_t.clone();
            glib::timeout_add_local_once(Duration::from_millis(850), move || {
                let (p, b, s, t, r) = read_waybar_colors();
                apply_live_css(&d2, &p, &b, &s, &t, &r);
            });
        });
        let daw1 = do_apply_wall.clone(); apply_wall_btn.connect_clicked(move |_| daw1());
        let daw2 = do_apply_wall.clone(); flow.connect_child_activated(move |_, _| daw2());
        {
            let (fl, idx_r, sel_r, lbl_r, daw_r) = (flow.clone(), idx_to_path.clone(), selected_wall.clone(), wall_lbl.clone(), do_apply_wall.clone());
            btn_rand.connect_clicked(move |_| {
                let len = idx_r.borrow().len();
                if len > 0 {
                    let pick = (glib::monotonic_time() as usize) % len;
                    if let Some(ch) = fl.child_at_index(pick as i32) { fl.select_child(&ch); }
                    if let Some(p) = idx_r.borrow().get(pick).cloned() {
                        lbl_r.set_text(&p.file_name().unwrap_or_default().to_string_lossy());
                        *sel_r.borrow_mut() = Some(p);
                        daw_r();
                    }
                }
            });
        }

        let (tx, rx) = mpsc::channel::<(PathBuf, PathBuf)>();
        let _ = thread::Builder::new().stack_size(256 * 1024).spawn(move || {
            for path in list_wallpapers(&wall_dir) {
                let thumb = thumb_dir.join(format!("{}.png", path.file_name().unwrap_or_default().to_string_lossy()));
                if !thumb.exists() {
                    if let Ok(pb) = Pixbuf::from_file(&path) {
                        let (w, h) = (pb.width(), pb.height());
                        let side = w.min(h).max(1);
                        let sub = pb.new_subpixbuf((w - side) / 2, (h - side) / 2, side, side);
                        if let Some(sq) = sub.scale_simple(300, 300, gtk4::gdk_pixbuf::InterpType::Bilinear) {
                            let _ = sq.savev(&thumb, "png", &[]);
                        }
                    }
                }
                if thumb.exists() { let _ = tx.send((path, thumb)); }
            }
        });

        let (flow_c, idx_add) = (flow.clone(), idx_to_path.clone());
        glib::timeout_add_local(Duration::from_millis(35), move || {
            for _ in 0..4 {
                let Ok((path, thumb)) = rx.try_recv() else { break; };
                let fname = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                idx_add.borrow_mut().push(path);
                let item = GtkBox::new(Orientation::Vertical, 6); item.add_css_class("ts-wall-item");
                let pic = Picture::for_filename(&thumb); pic.add_css_class("ts-wall-sq"); pic.set_can_shrink(true); pic.set_size_request(136, 136); pic.set_content_fit(gtk4::ContentFit::Cover);
                let lbl = Label::new(Some(&fname)); lbl.add_css_class("ts-sub"); lbl.set_width_chars(13); lbl.set_max_width_chars(13); lbl.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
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
        for (k, v) in [
            ("primary", pri.clone()), ("secondary", pri.clone()),
            ("background", bg.clone()), ("surface", surf.clone()), ("surface_hi", surf.clone()),
            ("text", txt.clone()), ("subtext", "#a6adc8".to_string()),
            ("border", brd.clone()), ("border_dim", surf.clone()), ("urgent", "#f38ba8".to_string()),
        ] { role_colors.borrow_mut().insert(k.to_string(), v); }

        if let Ok(raw) = fs::read_to_string(format!("{}/.config/matugen/custom-grade.json", std::env::var("HOME").unwrap_or_default())) {
            for l in raw.lines() {
                if let Some((k, v)) = l.split_once(':') {
                    let key = k.trim().trim_matches('"');
                    let val = v.trim().trim_end_matches(',').trim_matches('"');
                    if val.starts_with('#') && val.len() == 7 { role_colors.borrow_mut().insert(key.to_string(), val.to_string()); }
                }
            }
        }

        let active_role = Rc::new(RefCell::new("primary".to_string()));
        let init_rgb = hex_to_rgb_f64(&pri);
        let wheel_hsv = Rc::new(Cell::new(rgb_to_hsv(init_rgb.0, init_rgb.1, init_rgb.2)));
        let syncing = Rc::new(Cell::new(false));

        let roles_grid = Grid::builder().row_spacing(4).column_spacing(4).column_homogeneous(true).build();
        let hex_entry = Entry::builder().text(&pri).max_length(7).build();
        hex_entry.add_css_class("ts-input"); hex_entry.set_width_chars(9);
        let hue_scale = Scale::with_range(Orientation::Horizontal, 0.0, 360.0, 1.0); hue_scale.set_value(wheel_hsv.get().0); hue_scale.set_hexpand(true);
        let sat_scale = Scale::with_range(Orientation::Horizontal, 0.0, 1.0, 0.01); sat_scale.set_value(wheel_hsv.get().1); sat_scale.set_hexpand(true);
        let val_scale = Scale::with_range(Orientation::Horizontal, 0.0, 1.0, 0.01); val_scale.set_value(wheel_hsv.get().2); val_scale.set_hexpand(true);
        let wheel_area = DrawingArea::new(); wheel_area.set_content_width(172); wheel_area.set_content_height(172); wheel_area.set_halign(Align::Center);
        let prev_area = DrawingArea::new(); prev_area.set_content_height(36); prev_area.set_hexpand(true);

        let role_defs = [
            ("Accent", "primary"), ("Secondary", "secondary"), ("Bg", "background"), ("Card", "surface"), ("Card Hi", "surface_hi"),
            ("Text", "text"), ("Subtext", "subtext"), ("Border", "border"), ("Dim Edge", "border_dim"), ("Urgent", "urgent"),
        ];
        let mut grp: Option<ToggleButton> = None;
        for (idx, (lbl_txt, key)) in role_defs.iter().enumerate() {
            let tb = ToggleButton::with_label(lbl_txt); tb.add_css_class("ts-role-btn");
            if let Some(ref g) = grp { tb.set_group(Some(g)); } else { grp = Some(tb.clone()); tb.set_active(true); }
            let (ar, rc, wh, hs, ss, vs, he, wa, sy) = (active_role.clone(), role_colors.clone(), wheel_hsv.clone(), hue_scale.clone(), sat_scale.clone(), val_scale.clone(), hex_entry.clone(), wheel_area.clone(), syncing.clone());
            let k_str = key.to_string();
            tb.connect_toggled(move |b| {
                if b.is_active() {
                    *ar.borrow_mut() = k_str.clone();
                    if let Some(hx) = rc.borrow().get(&k_str).cloned() {
                        let (r, g, bl) = hex_to_rgb_f64(&hx); let hsv = rgb_to_hsv(r, g, bl);
                        wh.set(hsv); sy.set(true);
                        hs.set_value(hsv.0); ss.set_value(hsv.1); vs.set_value(hsv.2); he.set_text(&hx);
                        sy.set(false); wa.queue_draw();
                    }
                }
            });
            roles_grid.attach(&tb, (idx % 5) as i32, (idx / 5) as i32, 1, 1);
        }
        g_card.append(&roles_grid);
        {
            let rc = role_colors.clone();
            prev_area.set_draw_func(move |_, cr, w, h| {
                let (wf, hf, rad) = (w as f64, h as f64, 10.0);
                let pi = std::f64::consts::PI;
                cr.new_sub_path();
                cr.arc(wf - rad, rad, rad, -pi / 2.0, 0.0);
                cr.arc(wf - rad, hf - rad, rad, 0.0, pi / 2.0);
                cr.arc(rad, hf - rad, rad, pi / 2.0, pi);
                cr.arc(rad, rad, rad, pi, 1.5 * pi);
                cr.close_path();
                cr.save().ok();
                cr.clip();
                let m = rc.borrow();
                let keys = ["primary", "secondary", "background", "surface", "surface_hi", "text", "subtext", "border", "border_dim", "urgent"];
                let sw = wf / keys.len() as f64;
                for (i, k) in keys.iter().enumerate() {
                    let (r, g, b) = hex_to_rgb_f64(m.get(*k).map(|s| s.as_str()).unwrap_or("#1e1e2e"));
                    cr.set_source_rgb(r, g, b); cr.rectangle(i as f64 * sw, 0.0, sw + 0.6, hf); let _ = cr.fill();
                }
                cr.restore().ok();
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
                cr.set_line_width(1.0);
                let _ = cr.stroke();
            });
        }
        g_card.append(&prev_area); g_card.append(&wheel_area);

        let wheel_surf = build_wheel_surface(172);
        {
            let (wh, ws) = (wheel_hsv.clone(), wheel_surf);
            wheel_area.set_draw_func(move |_, cr, w, h| {
                let (cx, cy, rad) = (w as f64 / 2.0, h as f64 / 2.0, (w.min(h) as f64 / 2.0) - 4.0);
                let (hue, sat, val) = wh.get();
                if let Some(ref sf) = ws { let _ = cr.set_source_surface(sf, 0.0, 0.0); let _ = cr.paint(); }
                if val < 0.99 { cr.set_source_rgba(0.0, 0.0, 0.0, 1.0 - val); cr.arc(cx, cy, rad + 1.0, 0.0, std::f64::consts::TAU); let _ = cr.fill(); }
                let ang = hue.to_radians();
                let (mx, my) = (cx + sat * rad * ang.cos(), cy + sat * rad * ang.sin());
                cr.set_line_width(2.5); cr.set_source_rgba(0.0, 0.0, 0.0, 0.65); cr.arc(mx, my, 7.0, 0.0, std::f64::consts::TAU); let _ = cr.stroke();
                cr.set_line_width(2.0); cr.set_source_rgb(1.0, 1.0, 1.0); cr.arc(mx, my, 5.5, 0.0, std::f64::consts::TAU); let _ = cr.stroke();
            });
        }

        let update_from_hsv = {
            let (ar, rc, wh, hs, ss, vs, he, wa, pa, dy_p, sy) = (active_role.clone(), role_colors.clone(), wheel_hsv.clone(), hue_scale.clone(), sat_scale.clone(), val_scale.clone(), hex_entry.clone(), wheel_area.clone(), prev_area.clone(), p_dy.clone(), syncing.clone());
            Rc::new(move |h: f64, sat: f64, v: f64| {
                wh.set((h, sat, v));
                let (r, g, b) = hsv_to_rgb(h, sat, v);
                let hx = rgb_to_hex_f64(r, g, b);
                rc.borrow_mut().insert(ar.borrow().clone(), hx.clone());
                sy.set(true); hs.set_value(h); ss.set_value(sat); vs.set_value(v); he.set_text(&hx); sy.set(false);
                let m = rc.borrow();
                apply_live_css(&dy_p, &m["primary"], &m["background"], &m["surface"], &m["text"], &m["border"]);
                wa.queue_draw(); pa.queue_draw();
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
        for (idx, sc) in [&hue_scale, &sat_scale, &val_scale].iter().enumerate() {
            let (wh, upd, sy) = (wheel_hsv.clone(), update_from_hsv.clone(), syncing.clone());
            sc.connect_value_changed(move |s| {
                if sy.get() { return; }
                let (mut h, mut sat, mut v) = wh.get();
                if idx == 0 { h = s.value(); } else if idx == 1 { sat = s.value(); } else { v = s.value(); }
                upd(h, sat, v);
            });
        }
        {
            let (ar, rc, wh, hs, ss, vs, wa, pa, dy_p, sy) = (active_role.clone(), role_colors.clone(), wheel_hsv.clone(), hue_scale.clone(), sat_scale.clone(), val_scale.clone(), wheel_area.clone(), prev_area.clone(), p_dy.clone(), syncing.clone());
            hex_entry.connect_changed(move |en| {
                if sy.get() { return; }
                let clean = en.text().trim().trim_start_matches('#').to_string();
                if clean.len() == 6 && u32::from_str_radix(&clean, 16).is_ok() {
                    let hx = format!("#{}", clean.to_lowercase());
                    let (r, g, b) = hex_to_rgb_f64(&hx); let hsv = rgb_to_hsv(r, g, b);
                    wh.set(hsv); sy.set(true); hs.set_value(hsv.0); ss.set_value(hsv.1); vs.set_value(hsv.2); sy.set(false);
                    rc.borrow_mut().insert(ar.borrow().clone(), hx);
                    let m = rc.borrow();
                    apply_live_css(&dy_p, &m["primary"], &m["background"], &m["surface"], &m["text"], &m["border"]);
                    wa.queue_draw(); pa.queue_draw();
                }
            });
        }

        for (lbl_t, sc) in [("Hue", &hue_scale), ("Sat", &sat_scale), ("Val", &val_scale)] {
            let r = GtkBox::new(Orientation::Horizontal, 8);
            let l = Label::new(Some(lbl_t)); l.add_css_class("ts-sub"); l.set_width_chars(4);
            r.append(&l); r.append(sc); g_card.append(&r);
        }
        let hex_row = GtkBox::new(Orientation::Horizontal, 8);
        let btn_harm = Button::with_label("Auto-Harmonize From Accent"); btn_harm.add_css_class("ts-btn"); btn_harm.set_hexpand(true);
        {
            let (rc, ar, wh, hs, ss, vs, he, wa, pa, dy_p, sy) = (role_colors.clone(), active_role.clone(), wheel_hsv.clone(), hue_scale.clone(), sat_scale.clone(), val_scale.clone(), hex_entry.clone(), wheel_area.clone(), prev_area.clone(), p_dy.clone(), syncing.clone());
            btn_harm.connect_clicked(move |_| {
                let p_hex = rc.borrow().get("primary").cloned().unwrap_or("#cba6f7".into());
                let (r, g, b) = hex_to_rgb_f64(&p_hex); let (h, s, v) = rgb_to_hsv(r, g, b);
                let mk = |hh: f64, ss: f64, vv: f64| { let (rr, gg, bb) = hsv_to_rgb(hh.rem_euclid(360.0), ss.clamp(0.0, 1.0), vv.clamp(0.0, 1.0)); rgb_to_hex_f64(rr, gg, bb) };
                let mut m = rc.borrow_mut();
                m.insert("secondary".into(), mk(h + 28.0, s * 0.88, v));
                m.insert("background".into(), mk(h, (s * 0.42).min(0.45), 0.08));
                m.insert("surface".into(), mk(h, (s * 0.36).min(0.40), 0.13));
                m.insert("surface_hi".into(), mk(h, (s * 0.32).min(0.36), 0.19));
                m.insert("text".into(), mk(h, 0.10, 0.96));
                m.insert("subtext".into(), mk(h, 0.16, 0.78));
                m.insert("border".into(), p_hex.clone());
                m.insert("border_dim".into(), mk(h, (s * 0.35).min(0.38), 0.26));
                if let Some(cur_hx) = m.get(&*ar.borrow()).cloned() {
                    let (cr, cg, cb) = hex_to_rgb_f64(&cur_hx); let chsv = rgb_to_hsv(cr, cg, cb);
                    wh.set(chsv); sy.set(true); hs.set_value(chsv.0); ss.set_value(chsv.1); vs.set_value(chsv.2); he.set_text(&cur_hx); sy.set(false);
                }
                apply_live_css(&dy_p, &m["primary"], &m["background"], &m["surface"], &m["text"], &m["border"]);
                wa.queue_draw(); pa.queue_draw();
            });
        }
        hex_row.append(&hex_entry); hex_row.append(&btn_harm);
        g_card.append(&hex_row); c_box.append(&g_card);

        let apply_grade = {
            let (rc, dy_prov) = (role_colors.clone(), p_dy.clone());
            move || {
                let m = rc.borrow();
                apply_live_css(&dy_prov, &m["primary"], &m["background"], &m["surface"], &m["text"], &m["border"]);
                let home = std::env::var("HOME").unwrap_or_default();
                let json = format!(
                    "{{\n  \"primary\": \"{}\",\n  \"secondary\": \"{}\",\n  \"background\": \"{}\",\n  \"surface\": \"{}\",\n  \"surface_hi\": \"{}\",\n  \"text\": \"{}\",\n  \"subtext\": \"{}\",\n  \"border\": \"{}\",\n  \"border_dim\": \"{}\",\n  \"urgent\": \"{}\"\n}}\n",
                    m["primary"], m["secondary"], m["background"], m["surface"], m["surface_hi"], m["text"], m["subtext"], m["border"], m["border_dim"], m["urgent"]
                );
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
            let (rc, ar, wh, hs, ss, vs, he, wa, pa, sy, ag) = (role_colors.clone(), active_role.clone(), wheel_hsv.clone(), hue_scale.clone(), sat_scale.clone(), val_scale.clone(), hex_entry.clone(), wheel_area.clone(), prev_area.clone(), syncing.clone(), apply_grade.clone());
            btn.connect_clicked(move |_| {
                let mut m = rc.borrow_mut();
                m.insert("primary".into(), a.clone()); m.insert("secondary".into(), a.clone());
                m.insert("background".into(), b.clone()); m.insert("surface".into(), s_c.clone()); m.insert("surface_hi".into(), s_c.clone());
                m.insert("text".into(), t.clone()); m.insert("subtext".into(), "#a6adc8".into());
                m.insert("border".into(), d.clone()); m.insert("border_dim".into(), s_c.clone());
                if let Some(hx) = m.get(&*ar.borrow()).cloned() {
                    let (r, g, bl) = hex_to_rgb_f64(&hx); let hsv = rgb_to_hsv(r, g, bl);
                    wh.set(hsv); sy.set(true); hs.set_value(hsv.0); ss.set_value(hsv.1); vs.set_value(hsv.2); he.set_text(&hx); sy.set(false);
                    wa.queue_draw(); pa.queue_draw();
                }
                drop(m); ag();
            });
            p_grid.attach(&btn, (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        p_card.append(&p_grid); c_box.append(&p_card);

        let apply_col_btn = Button::with_label("Apply 10-Role Custom Grade"); apply_col_btn.add_css_class("ts-btn"); apply_col_btn.add_css_class("accent");
        let ag_btn = apply_grade.clone(); apply_col_btn.connect_clicked(move |_| ag_btn());
        c_box.append(&apply_col_btn);

        let c_sc = ScrolledWindow::builder().vexpand(true).hexpand(false).hscrollbar_policy(PolicyType::Never).vscrollbar_policy(PolicyType::Automatic).build();
        c_sc.set_child(Some(&c_box)); stack.add_titled(&c_sc, Some("colors"), "Colors");
        if std::env::var("TS_TAB").unwrap_or_default() == "colors" { stack.set_visible_child_name("colors"); }

        drawer.append(&stack);
        drawer
}
