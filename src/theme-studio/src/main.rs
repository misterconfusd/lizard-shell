use gtk4::gdk::{self, Display, RGBA};
use gtk4::gdk_pixbuf::Pixbuf;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CheckButton, ColorDialog, ColorDialogButton,
    CssProvider, DropDown, EventControllerKey, FlowBox, FlowBoxChild, GestureClick, Grid,
    Justification, Label, Orientation, Overflow, Picture, ScrolledWindow, SelectionMode, Stack,
    StackSwitcher, StackTransitionType, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::RefCell,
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
window.ts-backdrop { background-color: rgba(0, 0, 0, 0.25); }
.ts-win { border-radius: 12px; }
.ts-pad { padding: 16px; }
.ts-title { font-weight: bold; font-size: 12pt; }
.ts-card { background-color: rgba(255, 255, 255, 0.06); border-radius: 10px; padding: 12px; }
.ts-btn { background-color: rgba(255, 255, 255, 0.09); border-radius: 8px; padding: 8px 14px; border: none; }
.ts-btn:hover { background-color: rgba(255, 255, 255, 0.16); }
.ts-btn.accent { font-weight: bold; }
.ts-wall-item { border-radius: 8px; padding: 4px; background-color: transparent; border: 2px solid transparent; }
.ts-wall-item picture { border-radius: 6px; }
.ts-wall-item:hover { background-color: rgba(255, 255, 255, 0.08); }
flowboxchild:selected .ts-wall-item label { font-weight: bold; }
colorbutton button, colorbutton button:hover { background: transparent; border: none; box-shadow: none; outline: none; padding: 0; }
colorbutton colorswatch, colorbutton colorswatch overlay { border-radius: 8px; border: 1px solid rgba(255, 255, 255, 0.25); }
stackswitcher { background: rgba(255, 255, 255, 0.06); border-radius: 10px; padding: 4px; }
stackswitcher button { border-radius: 7px; padding: 6px 14px; margin: 0; background: transparent; border: none; box-shadow: none; outline: none; }
stackswitcher button:checked { font-weight: bold; }
popover.background { background: transparent; border: none; box-shadow: none; padding: 0; }
popover.background > contents { border-radius: 10px; padding: 6px; }
popover listview, popover listview row { background: transparent; border-radius: 6px; padding: 4px 10px; }
scrollbar, scrollbar trough, scrollbar slider { min-width: 0; min-height: 0; opacity: 0; background: transparent; border: none; }
";

const PRESETS: [(&str, &str, &str, &str, &str, &str); 8] = [
    ("Catppuccin Mauve", "#cba6f7", "#11111b", "#1e1e2e", "#cdd6f4", "#cba6f7"),
    ("Catppuccin Blue",  "#89b4fa", "#11111b", "#1e1e2e", "#cdd6f4", "#89b4fa"),
    ("Matcha Emerald",   "#a6e3a1", "#0f1512", "#18221d", "#dce5df", "#a6e3a1"),
    ("Gruvbox Amber",    "#fabd2f", "#1d2021", "#282828", "#ebdbb2", "#d79921"),
    ("Rose Pine",        "#ebbcba", "#191724", "#1f1d2e", "#e0def4", "#ebbcba"),
    ("Nord Frost",       "#88c0d0", "#242933", "#2e3440", "#eceff4", "#81a1c1"),
    ("Tokyo Night",      "#7aa2f7", "#16161e", "#1a1b26", "#c0caf5", "#7aa2f7"),
    ("Crimson Mono",     "#f38ba8", "#121214", "#1c1c20", "#e4e4e7", "#f38ba8"),
];
fn spawn_sh(cmd: &str) {
    let _ = Command::new("bash").args(["-c", cmd]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn hex_to_rgba(hx: &str, a: f32) -> String {
    let h = hx.trim_start_matches('#');
    if h.len() >= 6 {
        let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(12);
        let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(14);
        let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(22);
        return format!("rgba({}, {}, {}, {})", r, g, b, a);
    }
    format!("rgba(12, 14, 22, {})", a)
}

fn rgba_to_hex(rgba: &RGBA) -> String {
    format!("#{:02x}{:02x}{:02x}", (rgba.red() * 255.0) as u8, (rgba.green() * 255.0) as u8, (rgba.blue() * 255.0) as u8)
}

fn extract_hex(s: &str) -> Option<String> {
    let idx = s.find('#')?;
    let hex: String = s[idx..].chars().take(7).collect();
    if hex.len() == 7 && hex[1..].chars().all(|c| c.is_ascii_hexdigit()) { Some(hex) } else { None }
}

fn read_waybar_colors() -> (String, String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let (mut pri, mut bg, mut surf, mut txt, mut brd) = ("#dbb8ff".into(), "#100d14".into(), "#221e25".into(), "#e8e0ea".into(), "#dbb8ff".into());
    if let Ok(content) = fs::read_to_string(format!("{}/.config/waybar/colors.css", home)) {
        for line in content.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                if let Some(hex) = extract_hex(line) {
                    match p[1] {
                        "blue" => pri = hex,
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
    (pri, bg, surf, txt, brd)
}

fn apply_live_css(display: &Display, pri: &str, bg: &str, txt: &str, brd: &str) {
    let live = format!(
        ".ts-win {{ background-color: {}; color: {}; border: 2px solid {}; }}
         .ts-btn {{ color: {}; }}
         .ts-btn.accent, stackswitcher button:checked {{ background-color: {}; color: {}; }}
         stackswitcher button:checked label {{ color: {}; }}
         flowboxchild:selected .ts-wall-item {{ background-color: {}; border: 2px solid {}; }}
         flowboxchild:selected .ts-wall-item label {{ color: {}; }}
         popover.background > contents {{ background-color: {}; color: {}; border: 2px solid {}; }}
         popover listview row:selected, popover listview row:hover {{ background-color: {}; color: {}; }}",
        hex_to_rgba(bg, 1.0), txt, brd,
        txt,
        pri, bg,
        bg,
        hex_to_rgba(pri, 0.18), brd,
        pri,
        hex_to_rgba(bg, 1.0), txt, brd,
        hex_to_rgba(pri, 0.25), pri
    );
    let p = CssProvider::new();
    p.load_from_data(&live);
    gtk4::style_context_add_provider_for_display(display, &p, gtk4::STYLE_PROVIDER_PRIORITY_USER + 2);
}

fn list_wallpapers(wall_dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(wall_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if let Some(ext) = p.extension().and_then(|s| s.to_str()).map(|s| s.to_lowercase()) {
                if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
                    files.push(p);
                }
            }
        }
    }
    files.sort_by_key(|p| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase());
    files
}
fn main() {
    if std::env::var("GSK_RENDERER").is_err() {
        unsafe { std::env::set_var("GSK_RENDERER", "cairo"); }
    }
    let app = Application::builder()
        .application_id("local.niri.themestudio")
        .flags(ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(|app| {
        let home = std::env::var("HOME").unwrap_or_default();
        let wall_dir = PathBuf::from(format!("{}/Pictures/Wallpapers", home));
        let thumb_dir = PathBuf::from(format!("{}/.cache/theme-studio-thumbs", home));
        let _ = fs::create_dir_all(&wall_dir);
        let _ = fs::create_dir_all(&thumb_dir);

        let display = Display::default().unwrap();
        let p_st = CssProvider::new();
        p_st.load_from_data(STATIC_CSS);
        gtk4::style_context_add_provider_for_display(&display, &p_st, gtk4::STYLE_PROVIDER_PRIORITY_USER);

        let (pri, bg, surf, txt, brd) = read_waybar_colors();
        apply_live_css(&display, &pri, &bg, &txt, &brd);

        let win = Window::builder().application(app).title("Theme Studio").build();
        win.add_css_class("ts-backdrop");
        win.init_layer_shell();
        win.set_layer(Layer::Overlay);
        win.set_namespace("theme-studio");
        win.set_keyboard_mode(KeyboardMode::OnDemand);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            win.set_anchor(edge, true);
        }
        win.set_exclusive_zone(-1);

        let app_k = app.clone();
        let kc = EventControllerKey::new();
        kc.connect_key_pressed(move |_, k, _, _| {
            if k == gdk::Key::Escape { app_k.quit(); glib::Propagation::Stop }
            else { glib::Propagation::Proceed }
        });
        win.add_controller(kc);

        let card = GtkBox::new(Orientation::Vertical, 12);
        card.add_css_class("ts-win");
        card.add_css_class("ts-pad");
        card.set_size_request(760, 520);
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
            .transition_duration(150)
            .build();
        let switcher = StackSwitcher::builder().stack(&stack).build();

        let top = GtkBox::new(Orientation::Horizontal, 10);
        let title = Label::new(Some("Appearance & Theme Studio"));
        title.add_css_class("ts-title");
        title.set_xalign(0.0);
        title.set_hexpand(true);
        top.append(&title);
        top.append(&switcher);
        card.append(&top);

        // --- TAB 1: WALLPAPERS ---
        let w_box = GtkBox::new(Orientation::Vertical, 10);
        let sc = ScrolledWindow::builder().vexpand(true).build();
        let flow = FlowBox::builder()
            .valign(Align::Start)
            .max_children_per_line(4)
            .min_children_per_line(3)
            .selection_mode(SelectionMode::Single)
            .row_spacing(8)
            .column_spacing(8)
            .build();
        sc.set_child(Some(&flow));
        w_box.append(&sc);

        let bar = GtkBox::new(Orientation::Horizontal, 10);
        bar.add_css_class("ts-card");
        let mode_dd = DropDown::from_strings(&["Fill (Zoom)", "Fit (Scaled)", "Center", "Tile", "Stretch"]);
        mode_dd.set_selected(0);
        let auto_matugen = CheckButton::with_label("Auto-Extract Colors");
        auto_matugen.set_active(true);
        let wall_lbl = Label::new(Some("Select a wallpaper..."));
        wall_lbl.set_xalign(0.0);
        wall_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        wall_lbl.set_hexpand(true);
        let apply_wall_btn = Button::with_label("Apply Wallpaper");
        apply_wall_btn.add_css_class("ts-btn");
        apply_wall_btn.add_css_class("accent");
        bar.append(&wall_lbl);
        bar.append(&mode_dd);
        bar.append(&auto_matugen);
        bar.append(&apply_wall_btn);
        w_box.append(&bar);

        let selected_wall: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));
        let idx_to_path: Rc<RefCell<Vec<PathBuf>>> = Rc::new(RefCell::new(Vec::new()));

        let (sel_c, idx_c, lbl_c) = (selected_wall.clone(), idx_to_path.clone(), wall_lbl.clone());
        flow.connect_selected_children_changed(move |fb| {
            if let Some(child) = fb.selected_children().first() {
                let i = child.index() as usize;
                if let Some(p) = idx_c.borrow().get(i) {
                    *sel_c.borrow_mut() = Some(p.clone());
                    lbl_c.set_text(&p.file_name().unwrap_or_default().to_string_lossy());
                }
            }
        });

        let do_apply_wall = {
            let (sel_w, md, am, disp) = (selected_wall.clone(), mode_dd.clone(), auto_matugen.clone(), display.clone());
            move || {
                let Some(path) = sel_w.borrow().clone() else { return; };
                let p_str = path.to_string_lossy().to_string();
                let idx = md.selected() as usize;
                let sway_modes = ["fill", "fit", "center", "tile", "stretch"];
                let xfce_modes = [5, 4, 1, 2, 3];
                let smode = sway_modes.get(idx).unwrap_or(&"fill");
                let xmode = xfce_modes.get(idx).unwrap_or(&5);

                spawn_sh(&format!("sed -i 's|^wallpaper =.*|wallpaper = {}|' ~/.config/waypaper/config.ini", p_str));
                spawn_sh(&format!("pkill -9 swaybg 2>/dev/null || true; swaybg -i \"{}\" -m {} &", p_str, smode));
                spawn_sh(&format!("for p in $(xfconf-query -c xfce4-desktop -l 2>/dev/null | grep 'last-image'); do xfconf-query -c xfce4-desktop -p \"$p\" -s \"{}\"; done; for p in $(xfconf-query -c xfce4-desktop -l 2>/dev/null | grep 'image-style'); do xfconf-query -c xfce4-desktop -p \"$p\" -s {}; done", p_str, xmode));

                if am.is_active() {
                    let cmd = format!("matugen image -m dark --type scheme-fidelity --source-color-index 0 \"{}\"", p_str);
                    spawn_sh(&format!("{} && echo '{}' > ~/.config/matugen/last-theme.sh", cmd, cmd));
                    let d2 = disp.clone();
                    glib::timeout_add_local_once(Duration::from_millis(950), move || {
                        let (p, b, _, t, r) = read_waybar_colors();
                        apply_live_css(&d2, &p, &b, &t, &r);
                    });
                }
            }
        };

        let daw1 = do_apply_wall.clone();
        apply_wall_btn.connect_clicked(move |_| daw1());
        let daw2 = do_apply_wall.clone();
        flow.connect_child_activated(move |_, _| daw2());

        let (tx, rx) = mpsc::channel::<(PathBuf, PathBuf)>();
        thread::spawn(move || {
            for path in list_wallpapers(&wall_dir) {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let thumb = thumb_dir.join(format!("{}.png", name));
                let need_gen = match (fs::metadata(&path), fs::metadata(&thumb)) {
                    (Ok(m1), Ok(m2)) => m1.modified().ok() > m2.modified().ok(),
                    _ => true,
                };
                if need_gen {
                    if let Ok(pb) = Pixbuf::from_file_at_scale(&path, 165, 100, true) {
                        let _ = pb.savev(&thumb, "png", &[]);
                    } else { continue; }
                }
                let _ = tx.send((path, thumb));
            }
        });

        let (flow_c, idx_add) = (flow.clone(), idx_to_path.clone());
        glib::timeout_add_local(Duration::from_millis(15), move || {
            let mut got = false;
            while let Ok((path, thumb)) = rx.try_recv() {
                got = true;
                idx_add.borrow_mut().push(path.clone());
                let item = GtkBox::new(Orientation::Vertical, 4);
                item.add_css_class("ts-wall-item");
                let pic = Picture::for_filename(&thumb);
                pic.set_overflow(Overflow::Hidden);
                pic.set_size_request(160, 96);
                pic.set_content_fit(gtk4::ContentFit::Cover);
                let lbl = Label::new(Some(&path.file_name().unwrap_or_default().to_string_lossy()));
                lbl.set_max_width_chars(18);
                lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                item.append(&pic);
                item.append(&lbl);
                let child = FlowBoxChild::new();
                child.set_child(Some(&item));
                flow_c.append(&child);
            }
            if got { glib::ControlFlow::Continue } else { glib::ControlFlow::Continue }
        });
        stack.add_titled(&w_box, Some("wall"), "  Wallpapers");
        // --- TAB 2: COLORS & GRADING ---
        let c_box = GtkBox::new(Orientation::Vertical, 12);

        let p_card = GtkBox::new(Orientation::Vertical, 8);
        p_card.add_css_class("ts-card");
        let p_hdr = Label::new(Some("Curated Presets"));
        p_hdr.set_xalign(0.0);
        p_card.append(&p_hdr);

        let p_grid = Grid::builder().row_spacing(6).column_spacing(6).column_homogeneous(true).build();
        p_card.append(&p_grid);
        c_box.append(&p_card);

        let g_card = GtkBox::new(Orientation::Vertical, 10);
        g_card.add_css_class("ts-card");
        let g_hdr = Label::new(Some("Manual Full Color Grading (Click any swatch to grade independently)"));
        g_hdr.set_xalign(0.0);
        g_card.append(&g_hdr);

        let roles = [
            ("Accent / Highlights", "primary", &pri),
            ("Window Background", "background", &bg),
            ("Cards / Pills / Surface", "surface", &surf),
            ("Foreground / Text", "text", &txt),
            ("Active Borders", "border", &brd),
        ];
        let pickers: Rc<RefCell<HashMap<String, ColorDialogButton>>> = Rc::new(RefCell::new(HashMap::new()));
        let row_box = GtkBox::new(Orientation::Horizontal, 8);
        row_box.set_homogeneous(true);

        for (title, key, default_hex) in roles {
            let col = GtkBox::new(Orientation::Vertical, 6);
            let lbl = Label::new(Some(title));
            lbl.set_wrap(true);
            lbl.set_justify(Justification::Center);
            let rgba = RGBA::parse(default_hex).unwrap_or(RGBA::BLACK);
            let cd = ColorDialog::new();
            let cb = ColorDialogButton::builder().dialog(&cd).rgba(&rgba).build();
            pickers.borrow_mut().insert(key.to_string(), cb.clone());
            col.append(&lbl);
            col.append(&cb);
            row_box.append(&col);
        }
        g_card.append(&row_box);
        c_box.append(&g_card);

        let apply_grade = {
            let (pk, disp) = (pickers.clone(), display.clone());
            move || {
                let map = pk.borrow();
                let get_h = |k: &str| map.get(k).map(|b| rgba_to_hex(&b.rgba())).unwrap_or_else(|| "#cba6f7".into());
                let (p, b, s, t, r) = (get_h("primary"), get_h("background"), get_h("surface"), get_h("text"), get_h("border"));
                apply_live_css(&disp, &p, &b, &t, &r);
                let home = std::env::var("HOME").unwrap_or_default();
                let json = format!(
                    "{{\n  \"primary\": \"{}\",\n  \"background\": \"{}\",\n  \"surface\": \"{}\",\n  \"text\": \"{}\",\n  \"border\": \"{}\"\n}}\n",
                    p, b, s, t, r
                );
                let _ = fs::write(format!("{}/.config/matugen/custom-grade.json", home), json);
                let cmd = format!("python3 \"{}/.config/matugen/apply-grade.py\"", home);
                spawn_sh(&format!("{} && echo '{}' > ~/.config/matugen/last-theme.sh", cmd, cmd));
            }
        };

        for (i, (name, acc, p_bg, p_surf, p_txt, p_brd)) in PRESETS.iter().enumerate() {
            let btn = Button::with_label(&format!("●  {}", name));
            btn.add_css_class("ts-btn");
            let (pk, ag) = (pickers.clone(), apply_grade.clone());
            let (a, b, s, t, d) = (acc.to_string(), p_bg.to_string(), p_surf.to_string(), p_txt.to_string(), p_brd.to_string());
            btn.connect_clicked(move |_| {
                {
                    let map = pk.borrow();
                    for (k, hx) in [("primary", &a), ("background", &b), ("surface", &s), ("text", &t), ("border", &d)] {
                        if let (Some(cb), Ok(rgba)) = (map.get(k), RGBA::parse(hx)) {
                            cb.set_rgba(&rgba);
                        }
                    }
                }
                ag();
            });
            p_grid.attach(&btn, (i % 4) as i32, (i / 4) as i32, 1, 1);
        }

        let bot = GtkBox::new(Orientation::Horizontal, 10);
        bot.set_vexpand(true);
        bot.set_valign(Align::End);
        let note = Label::new(Some("Updates Niri, Waybar, Rofi, Foot, GTK3/4, Qt5/6 & Control Center"));
        note.set_xalign(0.0);
        note.set_hexpand(true);
        let apply_col_btn = Button::with_label("Apply Custom Color Grade");
        apply_col_btn.add_css_class("ts-btn");
        apply_col_btn.add_css_class("accent");
        let ag_btn = apply_grade.clone();
        apply_col_btn.connect_clicked(move |_| ag_btn());
        bot.append(&note);
        bot.append(&apply_col_btn);
        c_box.append(&bot);

        stack.add_titled(&c_box, Some("colors"), "  Colors & Grading");
        if std::env::var("TS_TAB").unwrap_or_default() == "colors" {
            stack.set_visible_child_name("colors");
        }

        card.append(&stack);
        win.set_child(Some(&card));
        win.present();
    });

    app.run();
}
