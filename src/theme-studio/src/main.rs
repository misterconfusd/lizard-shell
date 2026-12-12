use gtk4::gdk::{self, Display, RGBA};
use gtk4::gdk_pixbuf::Pixbuf;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CheckButton, ColorDialog, ColorDialogButton,
    CssProvider, DropDown, Entry, EventControllerKey, FlowBox, FlowBoxChild, GestureClick, Grid,
    Label, Orientation, Overflow, Picture, Revealer, RevealerTransitionType, ScrolledWindow,
    SelectionMode, Stack, StackSwitcher, StackTransitionType, Window,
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
window.ts-backdrop, window.ts-backdrop.background {
    background-color: rgba(0, 0, 0, 0.01);
    background-image: none;
    border: none;
    box-shadow: none;
}
.ts-drawer {
    border-radius: 14px;
    padding: 14px;
}
.ts-title {
    font-weight: bold;
    font-size: 11.5pt;
}
.ts-sub {
    font-size: 8pt;
    opacity: 0.65;
}
.ts-card {
    background-color: rgba(255, 255, 255, 0.06);
    border-radius: 11px;
    padding: 10px 12px;
}
.ts-pill-input {
    border-radius: 999px;
    padding: 4px 12px;
    min-height: 30px;
    border: none;
    outline: none;
    box-shadow: none;
}
.ts-btn {
    background-color: rgba(255, 255, 255, 0.09);
    border-radius: 9px;
    padding: 7px 12px;
    border: none;
    font-weight: 600;
    font-size: 8.8pt;
}
.ts-btn:hover {
    background-color: rgba(255, 255, 255, 0.16);
}
.ts-btn.accent {
    font-weight: bold;
}
.ts-wall-item {
    border-radius: 9px;
    padding: 4px;
    background-color: rgba(255, 255, 255, 0.04);
    border: 2px solid transparent;
}
.ts-wall-item picture {
    border-radius: 6px;
}
.ts-wall-item:hover {
    background-color: rgba(255, 255, 255, 0.10);
}
flowboxchild:selected .ts-wall-item label {
    font-weight: bold;
}
.ts-swatch-dot {
    min-width: 14px;
    min-height: 14px;
    border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.25);
}
colorbutton button, colorbutton button:hover {
    background: transparent;
    border: none;
    box-shadow: none;
    outline: none;
    padding: 0;
}
colorbutton colorswatch, colorbutton colorswatch overlay {
    border-radius: 8px;
    border: 1px solid rgba(255, 255, 255, 0.25);
}
stackswitcher {
    background: rgba(255, 255, 255, 0.06);
    border-radius: 9px;
    padding: 3px;
}
stackswitcher button {
    border-radius: 7px;
    padding: 5px 11px;
    margin: 0;
    background: transparent;
    border: none;
    box-shadow: none;
    outline: none;
}
stackswitcher button:checked {
    font-weight: bold;
}
popover.background {
    background: transparent;
    border: none;
    box-shadow: none;
    padding: 0;
}
popover.background > contents {
    border-radius: 10px;
    padding: 6px;
}
popover listview, popover listview row {
    background: transparent;
    border-radius: 6px;
    padding: 4px 10px;
}
scrollbar, scrollbar trough, scrollbar slider {
    min-width: 0;
    min-height: 0;
    opacity: 0;
    background: transparent;
    border: none;
}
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
    let _ = Command::new("bash")
        .args(["-c", cmd])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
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

fn rgba_to_hex(rgba: &RGBA) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (rgba.red() * 255.0) as u8,
        (rgba.green() * 255.0) as u8,
        (rgba.blue() * 255.0) as u8
    )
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

fn read_waybar_colors() -> (String, String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let (mut pri, mut bg, mut surf, mut txt, mut brd) = (
        "#cba6f7".into(),
        "#1e1e2e".into(),
        "#313244".into(),
        "#cdd6f4".into(),
        "#cba6f7".into(),
    );
    if let Ok(content) = fs::read_to_string(format!("{}/.config/waybar/colors.css", home)) {
        for line in content.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                if let Some(hex) = extract_hex(line) {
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
    (pri, bg, surf, txt, brd)
}

fn read_cc_side() -> Edge {
    let home = std::env::var("HOME").unwrap_or_default();
    let side = fs::read_to_string(format!("{}/.cache/cc.side", home)).unwrap_or_default();
    if side.trim() == "left" {
        Edge::Left
    } else {
        Edge::Right
    }
}

fn apply_live_css(prov: &CssProvider, pri: &str, bg: &str, surf: &str, txt: &str, brd: &str) {
    let live = format!(
        "
        * {{ font-family: 'JetBrainsMono Nerd Font', 'DejaVu Sans Mono'; }}
        .ts-drawer {{ background-color: {bg}; color: {txt}; border: 2px solid {brd}; }}
        .ts-btn {{ color: {txt}; }}
        .ts-pill-input {{ background-color: {surf}; color: {txt}; }}
        .ts-btn.accent, stackswitcher button:checked {{ background-color: {pri}; color: {bg}; }}
        stackswitcher button:checked label {{ color: {bg}; }}
        flowboxchild:selected .ts-wall-item {{ background-color: {sel_bg}; border: 2px solid {brd}; }}
        flowboxchild:selected .ts-wall-item label {{ color: {pri}; }}
        .sw-pri {{ background-color: {pri}; }}
        .sw-bg {{ background-color: {bg}; }}
        .sw-surf {{ background-color: {surf}; }}
        .sw-txt {{ background-color: {txt}; }}
        .sw-brd {{ background-color: {brd}; }}
        popover.background > contents {{ background-color: {bg}; color: {txt}; border: 2px solid {brd}; }}
        popover listview row:selected, popover listview row:hover {{ background-color: {hov_bg}; color: {pri}; }}
        ",
        bg = bg,
        surf = surf,
        txt = txt,
        pri = pri,
        brd = brd,
        sel_bg = hex_to_rgba(pri, 0.18),
        hov_bg = hex_to_rgba(pri, 0.25),
    );
    prov.load_from_data(&live);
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
        unsafe {
            std::env::set_var("GSK_RENDERER", "cairo");
        }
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
        gtk4::style_context_add_provider_for_display(
            &display,
            &p_st,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );

let p_dy = CssProvider::new();
let (pri, bg, surf, txt, brd) = read_waybar_colors();
apply_live_css(&p_dy, &pri, &bg, &surf, &txt, &brd);
gtk4::style_context_add_provider_for_display(
&display,
&p_dy,
gtk4::STYLE_PROVIDER_PRIORITY_USER + 2,
);
let side_edge = read_cc_side();
let win = Window::builder()
.application(app)
.title("Theme Studio")
.build();
win.add_css_class("ts-backdrop");
win.init_layer_shell();
win.set_layer(Layer::Overlay);
win.set_namespace("theme-studio");
win.set_keyboard_mode(KeyboardMode::OnDemand);
for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
win.set_anchor(edge, true);
}
win.set_exclusive_zone(-1);
let rev = Revealer::builder()
.transition_type(RevealerTransitionType::Crossfade)
.transition_duration(140)
.reveal_child(false)
.build();
rev.set_halign(if side_edge == Edge::Left {
Align::Start
} else {
Align::End
});
rev.set_valign(Align::Fill);
let close_drawer = {
let rev_c = rev.clone();
let app_c = app.clone();
Rc::new(move || {
rev_c.set_reveal_child(false);
let a2 = app_c.clone();
glib::timeout_add_local_once(Duration::from_millis(145), move || {
a2.quit();
});
})
};
let kc = EventControllerKey::new();
let cd_k = close_drawer.clone();
kc.connect_key_pressed(move |_, k, _, _| {
if k == gdk::Key::Escape {
cd_k();
glib::Propagation::Stop
} else {
glib::Propagation::Proceed
}
});
win.add_controller(kc);
let drawer = GtkBox::new(Orientation::Vertical, 10);
drawer.add_css_class("ts-drawer");
drawer.set_size_request(380, -1);
drawer.set_margin_top(6);
drawer.set_margin_bottom(5);
drawer.set_margin_start(6);
drawer.set_margin_end(6);
let bg_click = GestureClick::new();
let (dr_c, win_c, cd_bg) = (drawer.clone(), win.clone(), close_drawer.clone());
bg_click.connect_pressed(move |_, _, x, y| {
if let Some(bounds) = dr_c.compute_bounds(&win_c) {
if !bounds.contains_point(&gtk4::graphene::Point::new(x as f32, y as f32)) {
cd_bg();
}
}
});
win.add_controller(bg_click);
// Header + Live Swatch Dots + Switcher
let header = GtkBox::new(Orientation::Horizontal, 8);
let title_col = GtkBox::new(Orientation::Vertical, 2);
title_col.set_hexpand(true);
let title = Label::new(Some("Theme Studio"));
title.add_css_class("ts-title");
title.set_xalign(0.0);
let swatch_row = GtkBox::new(Orientation::Horizontal, 5);
for cls in ["sw-pri", "sw-bg", "sw-surf", "sw-txt", "sw-brd"] {
let d = GtkBox::new(Orientation::Horizontal, 0);
d.add_css_class("ts-swatch-dot");
d.add_css_class(cls);
swatch_row.append(&d);
}
title_col.append(&title);
title_col.append(&swatch_row);
let stack = Stack::builder()
.transition_type(StackTransitionType::SlideLeftRight)
.transition_duration(140)
.vexpand(true)
.build();
let switcher = StackSwitcher::builder().stack(&stack).build();
switcher.set_valign(Align::Center);
header.append(&title_col);
header.append(&switcher);
drawer.append(&header);
// ================= TAB 1: WALLPAPERS =================
let w_box = GtkBox::new(Orientation::Vertical, 8);
let filter_entry = Entry::new();
filter_entry.add_css_class("ts-pill-input");
filter_entry.set_placeholder_text(Some("Filter wallpapers..."));
w_box.append(&filter_entry);
let sc = ScrolledWindow::builder().vexpand(true).build();
let flow = FlowBox::builder()
.valign(Align::Start)
.max_children_per_line(2)
.min_children_per_line(2)
.selection_mode(SelectionMode::Single)
.row_spacing(8)
.column_spacing(8)
.homogeneous(true)
.build();
sc.set_child(Some(&flow));
w_box.append(&sc);
let filter_c = filter_entry.clone();
flow.set_filter_func(move |child| {
let q = filter_c.text().trim().to_lowercase();
if q.is_empty() {
return true;
}
child
.widget_name()
.to_string()
.to_lowercase()
.contains(&q)
});
let flow_f = flow.clone();
filter_entry.connect_changed(move |_| {
flow_f.invalidate_filter();
});
let ctrl_card = GtkBox::new(Orientation::Vertical, 8);
ctrl_card.add_css_class("ts-card");
let opts_row = GtkBox::new(Orientation::Horizontal, 6);
let scheme_dd = DropDown::from_strings(&[
"Fidelity",
"Tonal Spot",
"Vibrant",
"Expressive",
"Neutral",
"Monochrome",
]);
scheme_dd.set_selected(0);
scheme_dd.set_hexpand(true);
let tone_dd = DropDown::from_strings(&["Dark", "Light"]);
tone_dd.set_selected(0);
let mode_dd = DropDown::from_strings(&["Fill", "Fit", "Center", "Tile", "Stretch"]);
mode_dd.set_selected(0);
opts_row.append(&scheme_dd);
opts_row.append(&tone_dd);
opts_row.append(&mode_dd);
ctrl_card.append(&opts_row);
let act_row = GtkBox::new(Orientation::Horizontal, 8);
let auto_matugen = CheckButton::with_label("Matugen");
auto_matugen.set_active(true);
let wall_lbl = Label::new(Some("Pick a wallpaper"));
wall_lbl.add_css_class("ts-sub");
wall_lbl.set_xalign(0.0);
wall_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
wall_lbl.set_hexpand(true);
let apply_wall_btn = Button::with_label("Apply");
apply_wall_btn.add_css_class("ts-btn");
apply_wall_btn.add_css_class("accent");
act_row.append(&wall_lbl);
act_row.append(&auto_matugen);
act_row.append(&apply_wall_btn);
ctrl_card.append(&act_row);
w_box.append(&ctrl_card);
let selected_wall: Rc<RefCell<Option>> = Rc::new(RefCell::new(None));
let idx_to_path: Rc<RefCell<Vec>> = Rc::new(RefCell::new(Vec::new()));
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
let (sel_w, md, sd, td, am, dy_prov) = (
selected_wall.clone(),
mode_dd.clone(),
scheme_dd.clone(),
tone_dd.clone(),
auto_matugen.clone(),
p_dy.clone(),
);
move || {
let Some(path) = sel_w.borrow().clone() else { return; };
let p_str = path.to_string_lossy().to_string();
let idx = md.selected() as usize;
let sway_modes = ["fill", "fit", "center", "tile", "stretch"];
let xfce_modes = [5, 4, 1, 2, 3];
let smode = sway_modes.get(idx).unwrap_or(&"fill");
let xmode = xfce_modes.get(idx).unwrap_or(&5);
let schemes = [
"scheme-fidelity",
"scheme-tonal-spot",
"scheme-vibrant",
"scheme-expressive",
"scheme-neutral",
"scheme-monochrome",
];
let sch = schemes.get(sd.selected() as usize).unwrap_or(&"scheme-fidelity");
let tone = if td.selected() == 1 { "light" } else { "dark" };
spawn_sh(&format!(
"sed -i 's|^wallpaper =.*|wallpaper = {}|' ~/.config/waypaper/config.ini",
p_str
));
spawn_sh(&format!(
"pkill -9 swaybg 2>/dev/null || true; swaybg -i "{}" -m {} &",
p_str, smode
));
spawn_sh(&format!(
"for p in $(xfconf-query -c xfce4-desktop -l 2>/dev/null | grep 'last-image'); do xfconf-query -c xfce4-desktop -p "$p" -s "{}"; done; for p in $(xfconf-query -c xfce4-desktop -l 2>/dev/null | grep 'image-style'); do xfconf-query -c xfce4-desktop -p "$p" -s {}; done",
p_str, xmode
));
if am.is_active() {
let cmd = format!(
"matugen image -m {} --type {} --source-color-index 0 "{}"",
tone, sch, p_str
);
spawn_sh(&format!(
"{} && echo '{}' > ~/.config/matugen/last-theme.sh",
cmd, cmd
));
let d2 = dy_prov.clone();
glib::timeout_add_local_once(Duration::from_millis(950), move || {
let (p, b, s, t, r) = read_waybar_colors();
apply_live_css(&d2, &p, &b, &s, &t, &r);
});
}
}
};
let daw1 = do_apply_wall.clone();
apply_wall_btn.connect_clicked(move || daw1());
let daw2 = do_apply_wall.clone();
flow.connect_child_activated(move |, _| daw2());
// Low-RAM background thumbnail decoder (152x86 scaled decode + 128KB thread stack)
let (tx, rx) = mpsc::channel::<(PathBuf, PathBuf)>();
let _ = thread::Builder::new()
.stack_size(128 * 1024)
.spawn(move || {
for path in list_wallpapers(&wall_dir) {
let name = path.file_name().unwrap_or_default().to_string_lossy();
let thumb = thumb_dir.join(format!("{}.png", name));
if !thumb.exists() {
if let Ok(pb) = Pixbuf::from_file_at_scale(&path, 152, 86, true) {
let _ = pb.savev(&thumb, "png", &[]);
}
}
if thumb.exists() {
let _ = tx.send((path, thumb));
}
}
});
let (flow_c, idx_add) = (flow.clone(), idx_to_path.clone());
let mut loaded_any = false;
glib::timeout_add_local(Duration::from_millis(45), move || {
let mut batch = 0;
while batch < 4 {
if let Ok((path, thumb)) = rx.try_recv() {
batch += 1;
loaded_any = true;
let fname = path.file_name().unwrap_or_default().to_string_lossy().to_string();
idx_add.borrow_mut().push(path);
let item = GtkBox::new(Orientation::Vertical, 4);
item.add_css_class("ts-wall-item");
let pic = Picture::for_filename(&thumb);
pic.set_overflow(Overflow::Hidden);
pic.set_size_request(152, 86);
pic.set_content_fit(gtk4::ContentFit::Cover);
let lbl = Label::new(Some(&fname));
lbl.add_css_class("ts-sub");
lbl.set_max_width_chars(16);
lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
item.append(&pic);
item.append(&lbl);
let child = FlowBoxChild::new();
child.set_widget_name(&fname);
child.set_child(Some(&item));
flow_c.append(&child);
} else {
break;
}
}
if loaded_any && batch == 0 {
unsafe {
libc::malloc_trim(0);
}
}
glib::ControlFlow::Continue
});
stack.add_titled(&w_box, Some("wall"), "Wallpapers");
// ================= TAB 2: COLORS & GRADING =================
let c_box = GtkBox::new(Orientation::Vertical, 10);
let p_card = GtkBox::new(Orientation::Vertical, 8);
p_card.add_css_class("ts-card");
let p_hdr = Label::new(Some("Curated Palettes"));
p_hdr.set_xalign(0.0);
p_card.append(&p_hdr);
let p_grid = Grid::builder()
.row_spacing(6)
.column_spacing(6)
.column_homogeneous(true)
.build();
p_card.append(&p_grid);
c_box.append(&p_card);
let g_card = GtkBox::new(Orientation::Vertical, 8);
g_card.add_css_class("ts-card");
let g_hdr = Label::new(Some("Manual Color Roles"));
g_hdr.set_xalign(0.0);
g_card.append(&g_hdr);
let roles = [
("Accent", "primary", &pri),
("Base Bg", "background", &bg),
("Surface", "surface", &surf),
("Text", "text", &txt),
("Border", "border", &brd),
];
let pickers: Rc<RefCell<HashMap<String, ColorDialogButton>>> =
Rc::new(RefCell::new(HashMap::new()));
for (role_title, key, default_hex) in roles {
let row = GtkBox::new(Orientation::Horizontal, 8);
let lbl = Label::new(Some(role_title));
lbl.set_xalign(0.0);
lbl.set_hexpand(true);
let rgba = RGBA::parse(default_hex).unwrap_or(RGBA::BLACK);
let cd = ColorDialog::new();
let cb = ColorDialogButton::builder().dialog(&cd).rgba(&rgba).build();
pickers.borrow_mut().insert(key.to_string(), cb.clone());
row.append(&lbl);
row.append(&cb);
g_card.append(&row);
}
c_box.append(&g_card);
let apply_grade = {
let (pk, dy_prov) = (pickers.clone(), p_dy.clone());
move || {
let map = pk.borrow();
let get_h = |k: &str| {
map.get(k)
.map(|b| rgba_to_hex(&b.rgba()))
.unwrap_or_else(|| "#cba6f7".into())
};
let (p, b, s, t, r) = (
get_h("primary"),
get_h("background"),
get_h("surface"),
get_h("text"),
get_h("border"),
);
apply_live_css(&dy_prov, &p, &b, &s, &t, &r);
let home = std::env::var("HOME").unwrap_or_default();
let json = format!(
"{{\n  "primary": "{}",\n  "background": "{}",\n  "surface": "{}",\n  "text": "{}",\n  "border": "{}"\n}}\n",
p, b, s, t, r
);
let _ = fs::write(format!("{}/.config/matugen/custom-grade.json", home), json);
let cmd = format!("python3 "{}/.config/matugen/apply-grade.py"", home);
spawn_sh(&format!(
"{} && echo '{}' > ~/.config/matugen/last-theme.sh",
cmd, cmd
));
}
};
for (i, (name, acc, p_bg, p_surf, p_txt, p_brd)) in PRESETS.iter().enumerate() {
let btn = Button::with_label(name);
btn.add_css_class("ts-btn");
let (pk, ag) = (pickers.clone(), apply_grade.clone());
let (a, b, s, t, d) = (
acc.to_string(),
p_bg.to_string(),
p_surf.to_string(),
p_txt.to_string(),
p_brd.to_string(),
);
btn.connect_clicked(move |_| {
{
let map = pk.borrow();
for (k, hx) in [
("primary", &a),
("background", &b),
("surface", &s),
("text", &t),
("border", &d),
] {
if let (Some(cb), Ok(rgba)) = (map.get(k), RGBA::parse(hx)) {
cb.set_rgba(&rgba);
}
}
}
ag();
});
p_grid.attach(&btn, (i % 2) as i32, (i / 2) as i32, 1, 1);
}
let bot = GtkBox::new(Orientation::Horizontal, 8);
bot.set_vexpand(true);
bot.set_valign(Align::End);
let apply_col_btn = Button::with_label("Apply Custom Grade");
apply_col_btn.add_css_class("ts-btn");
apply_col_btn.add_css_class("accent");
apply_col_btn.set_hexpand(true);
let ag_btn = apply_grade.clone();
apply_col_btn.connect_clicked(move |_| ag_btn());
bot.append(&apply_col_btn);
c_box.append(&bot);
stack.add_titled(&c_box, Some("colors"), "Colors");
if std::env::var("TS_TAB").unwrap_or_default() == "colors" {
stack.set_visible_child_name("colors");
}
drawer.append(&stack);
rev.set_child(Some(&drawer));
win.set_child(Some(&rev));
win.present();
let rev_open = rev.clone();
glib::timeout_add_local_once(Duration::from_millis(12), move || {
rev_open.set_reveal_child(true);
unsafe {
libc::malloc_trim(0);
}
});
});
app.run();
}
