mod glass;

use cairo::{Context, Format, ImageSurface};
use glass::{
    draw_chrome_tab, draw_rrect, draw_win11_cmd_icon, draw_win11_file, draw_win11_folder,
    draw_win11_place_icon, stroke_tab_rim, UiThemeConfig, BG_PRESET_NAMES, FOLDER_PALETTES,
};
use std::{
    cell::RefCell,
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Instant, SystemTime},
};

extern "C" {
    fn wl_run_app(init_w: i32, init_h: i32) -> i32;
    fn wl_request_redraw();
    fn wl_request_close();
}

#[derive(Clone, Debug)]
struct FileItem {
    name: String,
    path: PathBuf,
    is_dir: bool,
    size: u64,
}

#[derive(Clone, Debug)]
struct PlaceItem {
    label: String,
    sub_badge: String,
    path: Option<PathBuf>,
    dev_path: Option<String>,
    is_drive: bool,
    is_usb: bool,
}

#[derive(Clone, Debug)]
struct FolderTab {
    dir: PathBuf,
    history: Vec<PathBuf>,
    forward: Vec<PathBuf>,
}

#[derive(Clone, Copy, PartialEq)]
enum InputMode {
    None,
    Filter,
    NewFolder,
    Rename,
    AddressPath,
}

#[derive(Clone, Copy)]
enum CtxTarget {
    MainItem(Option<usize>),
    SidebarPlace(usize),
}

struct AppState {
    w: i32,
    h: i32,
    theme: UiThemeConfig,
    show_preview: bool,
    show_settings: bool,
    dragging_opacity: bool,
    tabs: Vec<FolderTab>,
    active_tab: usize,
    places: Vec<PlaceItem>,
    items: Vec<FileItem>,
    filtered_indices: Vec<usize>,
    selected: HashSet<usize>,
    clipboard: Option<(Vec<PathBuf>, bool)>,
    show_hidden: bool,
    grid_mode: bool,
    scroll_y: f64,
    max_scroll: f64,
    status_note: String,

    ptr_x: f64,
    ptr_y: f64,
    hover_item: Option<usize>,
    hover_place: Option<usize>,
    hover_nav: Option<usize>,
    hover_cmd: Option<usize>,
    hover_tab: Option<usize>,
    hover_crumb: Option<usize>,
    hover_dot: Option<usize>,

    dragging: bool,
    drag_moving: bool,
    drag_pending_item: Option<usize>,
    drag_start: (f64, f64),
    drag_cur: (f64, f64),
    drop_target_item: Option<usize>,
    drop_target_place: Option<usize>,
    drop_target_tab: Option<usize>,
    mods: u32,
    anchor_idx: Option<usize>,
    sort_col: usize,
    sort_asc: bool,

    ctx_menu: Option<(f64, f64, CtxTarget)>,
    hover_ctx: Option<usize>,

    input_mode: InputMode,
    input_buf: String,
    rename_idx: Option<usize>,
    rename_cursor: usize,
    rename_sel_all: bool,

    last_click_time: Option<Instant>,
    last_click_idx: Option<usize>,
    thumb_cache: Option<(PathBuf, ImageSurface)>,
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB { format!("{:.2} GB", b / GB) }
    else if b >= MB { format!("{:.1} MB", b / MB) }
    else if b >= KB { format!("{:.0} KB", b / KB) }
    else { format!("{} B", bytes) }
}

fn file_type_label(item: &FileItem) -> String {
    if item.is_dir {
        return "File folder".to_string();
    }
    match item.path.extension().and_then(|e| e.to_str()).map(|s| s.to_uppercase()) {
        Some(ext) if !ext.is_empty() => format!("{} File", ext),
        _ => "File".to_string(),
    }
}

fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        fs::create_dir_all(dst)?;
        for ent in fs::read_dir(src)? {
            let ent = ent?;
            copy_recursive(&ent.path(), &dst.join(ent.file_name()))?;
        }
    } else {
        fs::copy(src, dst)?;
    }
    Ok(())
}

fn trash_dirs() -> (PathBuf, PathBuf) {
    let home = env::var("HOME").unwrap_or_default();
    (
        PathBuf::from(format!("{}/.local/share/Trash/files", home)),
        PathBuf::from(format!("{}/.local/share/Trash/info", home)),
    )
}

fn trash_item_count() -> usize {
    let (tf, _) = trash_dirs();
    fs::read_dir(tf).map(|rd| rd.flatten().count()).unwrap_or(0)
}

fn move_to_trash(path: &Path) {
    let (trash_files, trash_info) = trash_dirs();
    let _ = fs::create_dir_all(&trash_files);
    let _ = fs::create_dir_all(&trash_info);
    if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
        let mut target = trash_files.join(fname);
        let mut final_name = fname.to_string();
        if target.exists() {
            let ts = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            final_name = format!("{}_{}", fname, ts);
            target = trash_files.join(&final_name);
        }
        if fs::rename(path, &target).is_ok() {
            let info = format!("[Trash Info]\nPath={}\nDeletionDate=2026-12-28T02:50:00\n", path.display());
            let _ = fs::write(trash_info.join(format!("{}.trashinfo", final_name)), info);
        }
    }
}

fn restore_from_trash(trashed_path: &Path) -> bool {
    let (_, ti_dir) = trash_dirs();
    let fname = match trashed_path.file_name().and_then(|n| n.to_str()) {
        Some(n) => n,
        None => return false,
    };
    let info_file = ti_dir.join(format!("{}.trashinfo", fname));
    let home = PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/".into()));
    let mut orig_path = home.join(fname);

    if let Ok(txt) = fs::read_to_string(&info_file) {
        for line in txt.lines() {
            if let Some(p) = line.strip_prefix("Path=") {
                let decoded = p.replace("%20", " ");
                if !decoded.is_empty() {
                    orig_path = PathBuf::from(decoded);
                }
            }
        }
    }
    if let Some(par) = orig_path.parent() {
        let _ = fs::create_dir_all(par);
    }
    let mut dest = orig_path.clone();
    if dest.exists() {
        let ts = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        dest = orig_path.with_file_name(format!("restored_{}_{}", ts, fname));
    }
    if fs::rename(trashed_path, &dest).is_ok() {
        let _ = fs::remove_file(info_file);
        return true;
    }
    false
}

fn delete_permanently_from_trash(trashed_path: &Path) -> bool {
    let (_, ti_dir) = trash_dirs();
    if let Some(fname) = trashed_path.file_name().and_then(|n| n.to_str()) {
        let _ = fs::remove_file(ti_dir.join(format!("{}.trashinfo", fname)));
    }
    if trashed_path.is_dir() {
        fs::remove_dir_all(trashed_path).is_ok()
    } else {
        fs::remove_file(trashed_path).is_ok()
    }
}

fn empty_recycle_bin() -> usize {
    let (tf, ti_dir) = trash_dirs();
    let mut removed = 0;
    if let Ok(rd) = fs::read_dir(&tf) {
        for ent in rd.flatten() {
            if delete_permanently_from_trash(&ent.path()) {
                removed += 1;
            }
        }
    }
    if let Ok(rd) = fs::read_dir(&ti_dir) {
        for ent in rd.flatten() {
            let _ = fs::remove_file(ent.path());
        }
    }
    removed
}

fn scan_places_and_drives() -> Vec<PlaceItem> {
    let home = PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/".into()));
    let mut places = vec![
        PlaceItem { label: "Home".into(), sub_badge: String::new(), path: Some(home.clone()), dev_path: None, is_drive: false, is_usb: false },
        PlaceItem { label: "Desktop".into(), sub_badge: String::new(), path: Some(home.join("Desktop")), dev_path: None, is_drive: false, is_usb: false },
        PlaceItem { label: "Downloads".into(), sub_badge: String::new(), path: Some(home.join("Downloads")), dev_path: None, is_drive: false, is_usb: false },
        PlaceItem { label: "Documents".into(), sub_badge: String::new(), path: Some(home.join("Documents")), dev_path: None, is_drive: false, is_usb: false },
        PlaceItem { label: "Pictures".into(), sub_badge: String::new(), path: Some(home.join("Pictures")), dev_path: None, is_drive: false, is_usb: false },
        PlaceItem { label: "Music".into(), sub_badge: String::new(), path: Some(home.join("Music")), dev_path: None, is_drive: false, is_usb: false },
        PlaceItem { label: "Videos".into(), sub_badge: String::new(), path: Some(home.join("Videos")), dev_path: None, is_drive: false, is_usb: false },
        PlaceItem { label: "Recycle Bin".into(), sub_badge: String::new(), path: Some(home.join(".local/share/Trash/files")), dev_path: None, is_drive: false, is_usb: false },
        PlaceItem { label: "File System (/)".into(), sub_badge: "SYS".into(), path: Some(PathBuf::from("/")), dev_path: None, is_drive: true, is_usb: false },
    ];

    if let Ok(out) = Command::new("lsblk")
        .args(["-P", "-o", "NAME,LABEL,FSTYPE,SIZE,MOUNTPOINT,RM,HOTPLUG,TYPE"])
        .output()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        let extract_field = |line: &str, key: &str| -> String {
            let needle = format!("{}=\"", key);
            if let Some(i) = line.find(&needle) {
                let rest = &line[i + needle.len()..];
                if let Some(end) = rest.find('"') {
                    return rest[..end].to_string();
                }
            }
            String::new()
        };

        for line in txt.lines() {
            let ptype = extract_field(line, "TYPE");
            let fstype = extract_field(line, "FSTYPE");
            let name = extract_field(line, "NAME");
            let mnt = extract_field(line, "MOUNTPOINT");
            if ptype != "part" && ptype != "disk" { continue; }
            if fstype.is_empty() || fstype == "swap" || mnt == "/boot" || mnt == "/boot/efi" {
                continue;
            }
            if mnt == "/" || mnt == "/home" { continue; }

            let label_raw = extract_field(line, "LABEL");
            let size = extract_field(line, "SIZE");
            let rm = extract_field(line, "RM") == "1";
let hotplug = extract_field(line, "HOTPLUG") == "1";
let is_usb = rm || hotplug;
let disp = if !label_raw.is_empty() {
format!("{} ({})", label_raw, size)
} else {
format!("{} ({})", name.to_uppercase(), size)
};
let badge = fstype.to_uppercase();
let mp = if mnt.is_empty() { None } else { Some(PathBuf::from(mnt)) };
places.push(PlaceItem {
label: disp,
sub_badge: badge,
path: mp,
dev_path: Some(format!("/dev/{}", name)),
is_drive: true,
is_usb,
});
}
}
places
}
fn mount_block_device(dev: &str) -> Option<PathBuf> {
if let Ok(out) = Command::new("udisksctl")
.args(["mount", "-b", dev, "--no-user-interaction"])
.output()
{
let s = String::from_utf8_lossy(&out.stdout);
if let Some(idx) = s.find(" at ") {
let p = s[idx + 4..].trim().trim_end_matches('.');
if !p.is_empty() {
return Some(PathBuf::from(p));
}
}
}
None
}
fn unmount_block_device(dev: &str) -> bool {
Command::new("udisksctl")
.args(["unmount", "-b", dev, "--no-user-interaction"])
.status()
.map(|s| s.success())
.unwrap_or(false)
}
impl AppState {
fn new(start_dir: PathBuf) -> Self {
let mut st = Self {
w: 1080,
h: 670,
theme: UiThemeConfig::load(),
show_preview: true,
show_settings: false,
dragging_opacity: false,
tabs: vec![FolderTab { dir: start_dir, history: Vec::new(), forward: Vec::new() }],
active_tab: 0,
places: scan_places_and_drives(),
items: Vec::new(),
filtered_indices: Vec::new(),
selected: HashSet::new(),
clipboard: None,
show_hidden: false,
grid_mode: true,
scroll_y: 0.0,
max_scroll: 0.0,
status_note: String::new(),
ptr_x: 0.0,
ptr_y: 0.0,
hover_item: None,
hover_place: None,
hover_nav: None,
hover_cmd: None,
hover_tab: None,
hover_crumb: None,
hover_dot: None,
dragging: false,
drag_moving: false,
drag_pending_item: None,
drag_start: (0.0, 0.0),
drag_cur: (0.0, 0.0),
drop_target_item: None,
drop_target_place: None,
drop_target_tab: None,
mods: 0,
anchor_idx: None,
sort_col: 0,
sort_asc: true,
ctx_menu: None,
hover_ctx: None,
input_mode: InputMode::None,
input_buf: String::new(),
rename_idx: None,
rename_cursor: 0,
rename_sel_all: false,
last_click_time: None,
last_click_idx: None,
thumb_cache: None,
};
st.reload();
st
}
fn cur_dir(&self) -> &PathBuf {
&self.tabs[self.active_tab].dir
}
fn is_in_trash(&self) -> bool {
let (tf, _) = trash_dirs();
self.cur_dir().starts_with(&tf)
}
fn folder_color_idx(&self, path: &Path) -> usize {
self.theme
.folder_colors
.get(&path.display().to_string())
.copied()
.unwrap_or(0)
}
fn settings_rect(&self) -> (f64, f64, f64, f64) {
let w = 276.0;
let h = 296.0;
let x = (self.w as f64 - w - 14.0).max(12.0);
let y = 124.0;
(x, y, w, h)
}
fn start_inline_rename(&mut self) {
if self.is_in_trash() { return; }
if let Some(&idx) = self.selected.iter().next() {
if let Some(it) = self.items.get(idx).cloned() {
self.input_mode = InputMode::Rename;
self.input_buf = it.name.clone();
self.rename_idx = Some(idx);
self.rename_sel_all = true;
if !it.is_dir {
if let Some(dot) = it.name.rfind('.') {
if dot > 0 {
self.rename_cursor = it.name[..dot].chars().count();
} else {
self.rename_cursor = it.name.chars().count();
}
} else {
self.rename_cursor = it.name.chars().count();
}
} else {
self.rename_cursor = it.name.chars().count();
}
}
}
}
fn commit_rename(&mut self) {
if self.input_mode != InputMode::Rename { return; }
let val = self.input_buf.trim().to_string();
let target_idx = self.rename_idx;
self.input_mode = InputMode::None;
self.input_buf.clear();
self.rename_idx = None;
self.rename_sel_all = false;
if val.is_empty() { return; }
if let Some(idx) = target_idx {
if let Some(it) = self.items.get(idx).cloned() {
if it.name == val { return; }
if let Some(par) = it.path.parent() {
let dst = par.join(&val);
if dst.exists() {
self.status_note = format!("'{}' already exists", val);
} else if fs::rename(&it.path, &dst).is_ok() {
self.reload();
if let Some(new_i) = self.items.iter().position(|x| x.name == val) {
self.selected.clear();
self.selected.insert(new_i);
}
self.status_note = format!("Renamed to '{}'", val);
}
}
}
}
}
fn reload(&mut self) {
self.items.clear();
self.selected.clear();
self.scroll_y = 0.0;
let dir = self.cur_dir().clone();
if let Ok(rd) = fs::read_dir(&dir) {
for ent in rd.flatten() {
let name = ent.file_name().to_string_lossy().to_string();
if !self.show_hidden && name.starts_with('.') {
continue;
}
let path = ent.path();
let meta = fs::metadata(&path).ok();
let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
self.items.push(FileItem { name, path, is_dir, size });
}
}
let sc = self.sort_col;
let asc = self.sort_asc;
self.items.sort_by(|a, b| {
let dir_ord = b.is_dir.cmp(&a.is_dir);
if dir_ord != std::cmp::Ordering::Equal { return dir_ord; }
let ord = match sc {
1 => file_type_label(a).to_lowercase().cmp(&file_type_label(b).to_lowercase()),
2 => a.size.cmp(&b.size),
_ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
};
if asc { ord } else { ord.reverse() }
});
self.apply_filter();
}
fn apply_filter(&mut self) {
let q = if self.input_mode == InputMode::Filter {
self.input_buf.trim().to_lowercase()
} else {
String::new()
};
self.filtered_indices.clear();
for (idx, it) in self.items.iter().enumerate() {
if q.is_empty() || it.name.to_lowercase().contains(&q) {
self.filtered_indices.push(idx);
}
}
}
fn navigate(&mut self, target: PathBuf, push_hist: bool) {
let dest = if target.exists() {
target
} else {
let _ = fs::create_dir_all(&target);
target
};
let tab = &mut self.tabs[self.active_tab];
if push_hist && tab.dir != dest {
tab.history.push(tab.dir.clone());
tab.forward.clear();
}
tab.dir = dest;
if self.input_mode == InputMode::Filter {
self.input_mode = InputMode::None;
self.input_buf.clear();
}
self.status_note.clear();
self.reload();
}
fn open_place(&mut self, idx: usize, in_new_tab: bool) {
if let Some(pl) = self.places.get(idx).cloned() {
let target_path = if let Some(p) = pl.path {
Some(p)
} else if let Some(ref dev) = pl.dev_path {
self.status_note = format!("Mounting {}...", dev);
let mounted = mount_block_device(dev);
self.places = scan_places_and_drives();
mounted
} else {
None
};
if let Some(dest) = target_path {
if in_new_tab && self.tabs.len() < 5 {
self.tabs.push(FolderTab { dir: dest, history: Vec::new(), forward: Vec::new() });
self.active_tab = self.tabs.len() - 1;
self.reload();
} else {
self.navigate(dest, true);
}
} else {
self.status_note = "Could not mount drive".into();
}
}
}
fn breadcrumbs(&self) -> Vec<(String, PathBuf)> {
let mut out = Vec::new();
let mut acc = PathBuf::new();
for comp in self.cur_dir().components() {
acc.push(comp);
let s = comp.as_os_str().to_string_lossy().to_string();
let label = if s == "/" { "Root".to_string() } else { s };
out.push((label, acc.clone()));
}
if out.len() > 5 {
out = out[out.len() - 5..].to_vec();
}
out
}
fn nav_buttons(&self) -> [(f64, f64, f64, f64, &'static str); 4] {
[
(10.0, 45.0, 32.0, 30.0, "back"),
(44.0, 45.0, 32.0, 30.0, "fwd"),
(78.0, 45.0, 32.0, 30.0, "up"),
(112.0, 45.0, 32.0, 30.0, "ref"),
]
}
fn cmd_buttons(&self) -> [(f64, f64, f64, f64, &'static str); 10] {
let specs = [
(68.0, "New"),
(56.0, "Cut"),
(62.0, "Copy"),
(66.0, "Paste"),
(78.0, "Rename"),
(66.0, "Trash"),
(64.0, "Term"),
(78.0, if self.grid_mode { "Details" } else { "Icons" }),
(78.0, "Preview"),
];
let mut x = 12.0;
let mut out = [(0.0, 0.0, 0.0, 0.0, ""); 10];
for (i, (w, lbl)) in specs.iter().enumerate() {
out[i] = (x, 86.0, *w, 30.0, *lbl);
x += *w + 4.0;
}
let sw = 82.0;
out[9] = ((self.w as f64 - sw - 12.0).max(x + 4.0), 86.0, sw, 30.0, "Settings");
out
}
fn main_rect(&self) -> (f64, f64, f64, f64) {
let side_w = 216.0;
let prev_w = if self.show_preview && self.w >= 760 { 256.0 } else { 0.0 };
let x = side_w;
let y = 122.0;
let w = (self.w as f64 - x - prev_w).max(200.0);
let h = (self.h as f64 - y - 26.0).max(160.0);
(x, y, w, h)
}
fn preview_rect(&self) -> Option<(f64, f64, f64, f64)> {
if !self.show_preview || self.w < 760 {
return None;
}
let prev_w = 256.0;
let x = self.w as f64 - prev_w;
let y = 122.0;
let h = (self.h as f64 - y - 26.0).max(160.0);
Some((x, y, prev_w, h))
}
fn item_rects(&self) -> Vec<(usize, f64, f64, f64, f64)> {
let (mx, my, mw, _) = self.main_rect();
let pad = 12.0;
let inner_w = (mw - pad * 2.0).max(100.0);
let mut out = Vec::with_capacity(self.filtered_indices.len());
if self.grid_mode {
let cell_w = 104.0;
let cell_h = 92.0;
let gap = 6.0;
let cols = ((inner_w + gap) / (cell_w + gap)).floor().max(1.0) as usize;
for (vis_i, &item_idx) in self.filtered_indices.iter().enumerate() {
let col = vis_i % cols;
let row = vis_i / cols;
let ix = mx + pad + (col as f64) * (cell_w + gap);
let iy = my + pad + (row as f64) * (cell_h + gap) - self.scroll_y;
out.push((item_idx, ix, iy, cell_w, cell_h));
}
} else {
let header_h = 28.0;
let row_h = 30.0;
let gap = 2.0;
for (vis_i, &item_idx) in self.filtered_indices.iter().enumerate() {
let ix = mx + 8.0;
let iy = my + 6.0 + header_h + (vis_i as f64) * (row_h + gap) - self.scroll_y;
out.push((item_idx, ix, iy, mw - 16.0, row_h));
}
}
out
}
fn ctx_items(&self) -> Vec<&'static str> {
let in_trash = self.is_in_trash();
match self.ctx_menu {
Some((_, _, CtxTarget::SidebarPlace(pi))) => {
if let Some(pl) = self.places.get(pi) {
if pl.label == "Recycle Bin" {
return vec![
"Side: Open Recycle Bin",
"Side: Open in New Tab",
"Side: Empty Recycle Bin",
];
}
if pl.dev_path.is_some() {
if pl.path.is_some() {
return vec![
"Side: Open Drive",
"Side: Open in New Tab",
"Side: Unmount / Safely Eject",
"Side: Open in Terminal",
"Side: Refresh Drives",
];
} else {
return vec![
"Side: Mount & Open Drive",
"Side: Refresh Drives",
];
}
}
return vec![
"Side: Open Folder",
"Side: Open in New Tab",
"Side: Cycle Folder Color",
"Side: Open in Terminal",
"Side: Refresh Drives",
];
}
vec!["Side: Refresh Drives"]
}
Some((_, _, CtxTarget::MainItem(Some(idx)))) => {
if in_trash {
return vec![
"Restore Selected",
"Delete Permanently",
"Empty Recycle Bin",
];
}
let is_dir = self.items.get(idx).map(|it| it.is_dir).unwrap_or(false);
if is_dir {
vec![
"Open",
"Open in New Tab",
"Cycle Folder Color",
"Copy",
"Cut",
"Paste",
"Rename (F2)",
"Open in Terminal",
"Move to Trash",
]
} else {
vec![
"Open",
"Copy",
"Cut",
"Paste",
"Rename (F2)",
"New Folder",
"Move to Trash",
]
}
}
_ => {
if in_trash {
return vec![
"Restore All Items",
"Empty Recycle Bin",
"Refresh",
];
}
vec![
"Paste",
"New Folder",
"Appearance Settings",
if self.show_preview { "Hide Preview Pane" } else { "Show Preview Pane" },
if self.show_hidden { "Hide Hidden Items" } else { "Show Hidden Items" },
"Open in Terminal",
"Refresh",
]
}
}
}
fn execute_action(&mut self, action: &str, target: CtxTarget) {
if let CtxTarget::SidebarPlace(pi) = target {
match action {
"Side: Open Drive" | "Side: Mount & Open Drive" | "Side: Open Folder" | "Side: Open Recycle Bin" => {
self.open_place(pi, false);
}
"Side: Open in New Tab" => {
self.open_place(pi, true);
}
"Side: Unmount / Safely Eject" => {
if let Some(pl) = self.places.get(pi).cloned() {
if let Some(ref dev) = pl.dev_path {
if let Some(ref mp) = pl.path {
if self.cur_dir().starts_with(mp) {
let home = PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/".into()));
self.navigate(home, false);
}
}
if unmount_block_device(dev) {
self.places = scan_places_and_drives();
self.status_note = format!("Safely ejected {}", pl.label);
} else {
self.status_note = format!("Device busy: {}", pl.label);
}
}
}
}
"Side: Cycle Folder Color" => {
if let Some(pl) = self.places.get(pi).cloned() {
if let Some(p) = pl.path {
let key = p.display().to_string();
let next = (self.theme.folder_colors.get(&key).copied().unwrap_or(0) + 1) % FOLDER_PALETTES.len();
self.theme.folder_colors.insert(key, next);
self.theme.save();
self.status_note = format!("Folder color: {}", FOLDER_PALETTES[next].0);
}
}
}
"Side: Open in Terminal" => {
if let Some(pl) = self.places.get(pi) {
if let Some(ref p) = pl.path {
let _ = Command::new("foot").current_dir(p).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}
}
}
"Side: Empty Recycle Bin" => {
let cnt = empty_recycle_bin();
if self.is_in_trash() { self.reload(); }
self.status_note = format!("Emptied Recycle Bin ({} item(s) deleted)", cnt);
}
"Side: Refresh Drives" => {
self.places = scan_places_and_drives();
self.status_note = "Drives & partitions refreshed".into();
}
_ => {}
}
return;
}
match action {
"Appearance Settings" => {
self.show_settings = !self.show_settings;
}
"Restore Selected" => {
let paths: Vec<PathBuf> = self.selected.iter()
.filter_map(|&i| self.items.get(i).map(|it| it.path.clone()))
.collect();
let mut restored = 0;
for p in paths {
if restore_from_trash(&p) { restored += 1; }
}
self.reload();
self.status_note = format!("Restored {} item(s)", restored);
}
"Restore All Items" => {
let paths: Vec<PathBuf> = self.items.iter().map(|it| it.path.clone()).collect();
let mut restored = 0;
for p in paths {
if restore_from_trash(&p) { restored += 1; }
}
self.reload();
self.status_note = format!("Restored all {} item(s)", restored);
}
"Delete Permanently" => {
let paths: Vec<PathBuf> = self.selected.iter()
.filter_map(|&i| self.items.get(i).map(|it| it.path.clone()))
.collect();
let mut deleted = 0;
for p in paths {
if delete_permanently_from_trash(&p) { deleted += 1; }
}
self.reload();
self.status_note = format!("Permanently deleted {} item(s)", deleted);
}
"Empty Recycle Bin" => {
let cnt = empty_recycle_bin();
self.reload();
self.status_note = format!("Emptied Recycle Bin ({} item(s) deleted)", cnt);
}
"Open" => {
if let Some(&idx) = self.selected.iter().next() {
if let Some(it) = self.items.get(idx).cloned() {
if it.is_dir {
self.navigate(it.path, true);
} else {
let _ = Command::new("xdg-open")
.arg(&it.path)
.stdin(Stdio::null())
.stdout(Stdio::null())
.stderr(Stdio::null())
.spawn();
self.status_note = format!("Opened {}", it.name);
}
}
}
}
"Open in New Tab" => {
if let Some(&idx) = self.selected.iter().next() {
if let Some(it) = self.items.get(idx).cloned() {
if it.is_dir && self.tabs.len() < 5 {
self.tabs.push(FolderTab { dir: it.path, history: Vec::new(), forward: Vec::new() });
self.active_tab = self.tabs.len() - 1;
self.reload();
}
}
}
}
"Cycle Folder Color" => {
let mut changed = None;
for &idx in &self.selected {
if let Some(it) = self.items.get(idx) {
if it.is_dir {
let key = it.path.display().to_string();
let next = (self.theme.folder_colors.get(&key).copied().unwrap_or(0) + 1) % FOLDER_PALETTES.len();
self.theme.folder_colors.insert(key, next);
changed = Some(FOLDER_PALETTES[next].0);
}
}
}
if let Some(cname) = changed {
self.theme.save();
self.status_note = format!("Folder color: {}", cname);
}
}
"Show Preview Pane" | "Hide Preview Pane" => {
self.show_preview = !self.show_preview;
}
"Copy" | "Cut" => {
let is_cut = action == "Cut";
let paths: Vec<PathBuf> = self.selected.iter()
.filter_map(|&i| self.items.get(i).map(|it| it.path.clone()))
.collect();
if !paths.is_empty() {
let cnt = paths.len();
self.clipboard = Some((paths, is_cut));
self.status_note = format!("{} {} item(s)", if is_cut { "Cut" } else { "Copied" }, cnt);
}
}
"Paste" => {
if let Some((srcs, is_cut)) = self.clipboard.clone() {
let mut done = 0;
let cur = self.cur_dir().clone();
for src in srcs {
if let Some(fname) = src.file_name().and_then(|n| n.to_str()) {
let mut dst = cur.join(fname);
if dst.exists() { dst = cur.join(format!("copy_{}", fname)); }
let ok = if is_cut { fs::rename(&src, &dst).is_ok() } else { copy_recursive(&src, &dst).is_ok() };
if ok { done += 1; }
}
}
if is_cut { self.clipboard = None; }
self.reload();
self.status_note = format!("Pasted {} item(s)", done);
}
}
"New Folder" => {
self.input_mode = InputMode::NewFolder;
self.input_buf = "New folder".into();
}
"Rename (F2)" => {
self.start_inline_rename();
}
"Open in Terminal" => {
let _ = Command::new("foot").current_dir(self.cur_dir()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}
"Move to Trash" => {
let paths: Vec<PathBuf> = self.selected.iter()
.filter_map(|&i| self.items.get(i).map(|it| it.path.clone()))
.collect();
let cnt = paths.len();
for p in paths { move_to_trash(&p); }
if cnt > 0 {
self.reload();
self.status_note = format!("Moved {} item(s) to Recycle Bin", cnt);
}
}
"Show Hidden Items" | "Hide Hidden Items" => {
self.show_hidden = !self.show_hidden;
self.reload();
}
"Refresh" => {
self.places = scan_places_and_drives();
self.reload();
}
_ => {}
}
}

    fn get_image_thumb(&mut self, path: &Path) -> Option<ImageSurface> {
        if let Some((ref cp, ref surf)) = self.thumb_cache {
            if cp == path {
                return Some(surf.clone());
            }
        }
        let img = image::open(path).ok()?.to_rgba8();
        let (iw, ih) = (img.width() as f64, img.height() as f64);
        if iw < 1.0 || ih < 1.0 { return None; }
        let scale = (224.0 / iw).min(148.0 / ih).min(1.0);
        let nw = (iw * scale).round().max(1.0) as u32;
        let nh = (ih * scale).round().max(1.0) as u32;
        let resized = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle);
        drop(img);

        let mut surf = ImageSurface::create(Format::ARgb32, nw as i32, nh as i32).ok()?;
        let stride = surf.stride() as usize;
        if let Ok(mut data) = surf.data() {
            let raw = resized.as_raw();
            for y in 0..nh as usize {
                for x in 0..nw as usize {
                    let si = (y * nw as usize + x) * 4;
                    let di = y * stride + x * 4;
                    let a = raw[si + 3] as f64 / 255.0;
                    data[di] = (raw[si + 2] as f64 * a).round() as u8;
                    data[di + 1] = (raw[si + 1] as f64 * a).round() as u8;
                    data[di + 2] = (raw[si] as f64 * a).round() as u8;
                    data[di + 3] = raw[si + 3];
                }
            }
        }
        self.thumb_cache = Some((path.to_path_buf(), surf.clone()));
        Some(surf)
    }

    fn render_preview_pane(&mut self, cr: &Context, px: f64, py: f64, pw: f64, ph: f64, fg: (f64, f64, f64), acc: (f64, f64, f64)) {
        let _ = cr.save();
        cr.rectangle(px, py, pw, ph);
        cr.clip();

        cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72);
        cr.set_font_size(10.5);
        cr.move_to(px + 14.0, py + 22.0);
        let _ = cr.show_text("Preview");

        if self.selected.is_empty() {
            let folder_nm = self.cur_dir().file_name().and_then(|n| n.to_str()).unwrap_or("Folder");
            draw_win11_folder(cr, px + (pw - 64.0) * 0.5, py + 52.0, 64.0, 50.0, self.folder_color_idx(self.cur_dir()));
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.94);
            cr.set_font_size(12.0);
            let nw = cr.text_extents(folder_nm).map(|e| e.x_advance()).unwrap_or(50.0);
            cr.move_to(px + ((pw - nw) * 0.5).max(12.0), py + 124.0);
            let _ = cr.show_text(folder_nm);

            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.60);
            cr.set_font_size(10.0);
            let sub = format!("{} items in folder", self.filtered_indices.len());
            let sw = cr.text_extents(&sub).map(|e| e.x_advance()).unwrap_or(60.0);
            cr.move_to(px + ((pw - sw) * 0.5).max(12.0), py + 142.0);
            let _ = cr.show_text(&sub);
            let _ = cr.restore();
            return;
        }

        if self.selected.len() > 1 {
            let cnt = self.selected.len();
            let total_sz: u64 = self.selected.iter().filter_map(|&i| self.items.get(i)).map(|it| it.size).sum();
            draw_win11_folder(cr, px + (pw - 60.0) * 0.5, py + 54.0, 60.0, 46.0, 1);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.95);
            cr.set_font_size(12.0);
            let t = format!("{} items selected", cnt);
            let tw = cr.text_extents(&t).map(|e| e.x_advance()).unwrap_or(60.0);
            cr.move_to(px + ((pw - tw) * 0.5).max(12.0), py + 122.0);
            let _ = cr.show_text(&t);

            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.65);
            cr.set_font_size(10.0);
            let s = format!("Total size: {}", format_size(total_sz));
            let sw = cr.text_extents(&s).map(|e| e.x_advance()).unwrap_or(60.0);
            cr.move_to(px + ((pw - sw) * 0.5).max(12.0), py + 140.0);
            let _ = cr.show_text(&s);
            let _ = cr.restore();
            return;
        }

        if let Some(&idx) = self.selected.iter().next() {
            if let Some(item) = self.items.get(idx).cloned() {
                let ext = item.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_uppercase();
                let is_img = matches!(ext.as_str(), "PNG" | "JPG" | "JPEG" | "WEBP" | "GIF" | "BMP");
                let is_audio = matches!(ext.as_str(), "MP3" | "FLAC" | "OGG" | "WAV" | "M4A" | "AAC" | "OPUS");
                let is_video = matches!(ext.as_str(), "MP4" | "MKV" | "WEBM" | "AVI" | "MOV");

                let mut bottom_of_hero = py + 118.0;

                if item.is_dir {
                    draw_win11_folder(cr, px + (pw - 64.0) * 0.5, py + 44.0, 64.0, 50.0, self.folder_color_idx(&item.path));
                } else if is_img {
                    if let Some(thumb) = self.get_image_thumb(&item.path) {
                        let tw = thumb.width() as f64;
                        let th = thumb.height() as f64;
                        let tx = px + (pw - tw) * 0.5;
                        let ty = py + 34.0;
                        let _ = cr.save();
                        draw_rrect(cr, tx, ty, tw, th, 8.0);
                        cr.clip();
                        let _ = cr.set_source_surface(&thumb, tx, ty);
                        let _ = cr.paint();
                        let _ = cr.restore();
                        draw_rrect(cr, tx, ty, tw, th, 8.0);
                        cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
                        cr.set_line_width(1.0);
                        let _ = cr.stroke();
                        bottom_of_hero = ty + th + 18.0;
                    } else {
                        draw_win11_file(cr, px + (pw - 52.0) * 0.5, py + 38.0, 52.0, 60.0, &ext, acc);
                    }
                } else if is_audio {
                    let bx = px + 14.0;
                    let by = py + 36.0;
                    let bw = pw - 28.0;
                    let bh = 96.0;
                    draw_rrect(cr, bx, by, bw, bh, 10.0);
                    cr.set_source_rgba(0.95, 0.42, 0.62, 0.16);
                    let _ = cr.fill_preserve();
                    cr.set_source_rgba(0.95, 0.42, 0.62, 0.45);
                    cr.set_line_width(1.0);
                    let _ = cr.stroke();

                    let mut wave_seed = [0.35_f64; 28];
                    if let Ok(mut f) = fs::File::open(&item.path) {
                        use std::io::Read;
                        let mut buf = [0u8; 2048];
                        if let Ok(n) = f.read(&mut buf) {
                            if n > 64 {
                                let step = (n / 28).max(1);
                                for (bi, slot) in wave_seed.iter_mut().enumerate() {
                                    let idx_b = (bi * step + 32).min(n - 1);
                                    let val = (buf[idx_b] as f64 / 255.0 - 0.5).abs() * 2.0;
                                    *slot = (0.18 + val * 0.82).clamp(0.18, 1.0);
                                }
                            }
                        }
                    }

                    let bar_w = 4.0;
                    let gap = 3.0;
                    let total_w = 28.0 * bar_w + 27.0 * gap;
                    let start_x = bx + (bw - total_w) * 0.5;
                    let mid_y = by + 44.0;
                    for (bi, &amp) in wave_seed.iter().enumerate() {
                        let bh_bar = (amp * 44.0).max(6.0);
                        let x_bar = start_x + (bi as f64) * (bar_w + gap);
                        draw_rrect(cr, x_bar, mid_y - bh_bar * 0.5, bar_w, bh_bar, 2.0);
                        cr.set_source_rgba(0.96, 0.46, 0.66, 0.92);
                        let _ = cr.fill();
                    }

                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.85);
                    cr.set_font_size(9.5);
                    let badge = format!("{} AUDIO · Double-click to play", ext);
                    let bw_t = cr.text_extents(&badge).map(|e| e.x_advance()).unwrap_or(100.0);
                    cr.move_to(bx + (bw - bw_t) * 0.5, by + 84.0);
                    let _ = cr.show_text(&badge);
                    bottom_of_hero = by + bh + 18.0;
                } else if is_video {
                    let bx = px + 14.0;
                    let by = py + 36.0;
                    let bw = pw - 28.0;
                    let bh = 92.0;
                    draw_rrect(cr, bx, by, bw, bh, 10.0);
                    cr.set_source_rgba(0.62, 0.44, 0.96, 0.18);
                    let _ = cr.fill_preserve();
                    cr.set_source_rgba(0.62, 0.44, 0.96, 0.45);
                    cr.set_line_width(1.0);
                    let _ = cr.stroke();

                    let cx = bx + bw * 0.5;
                    let cy = by + 40.0;
                    cr.new_sub_path();
                    cr.arc(cx, cy, 18.0, 0.0, std::f64::consts::TAU);
                    cr.set_source_rgba(0.62, 0.44, 0.96, 0.85);
                    let _ = cr.fill();
                    cr.new_sub_path();
                    cr.set_source_rgba(1.0, 1.0, 1.0, 0.98);
                    cr.move_to(cx - 5.0, cy - 7.0);
                    cr.line_to(cx + 8.0, cy);
                    cr.line_to(cx - 5.0, cy + 7.0);
                    cr.close_path();
                    let _ = cr.fill();

                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.85);
                    cr.set_font_size(9.5);
                    let badge = format!("{} VIDEO · Double-click to play", ext);
                    let bw_t = cr.text_extents(&badge).map(|e| e.x_advance()).unwrap_or(100.0);
                    cr.move_to(bx + (bw - bw_t) * 0.5, by + 80.0);
                    let _ = cr.show_text(&badge);
                    bottom_of_hero = by + bh + 18.0;
                } else {
                    draw_win11_file(cr, px + (pw - 52.0) * 0.5, py + 38.0, 52.0, 60.0, &ext, acc);
                }

let disp_name: String = if item.name.chars().count() > 24 {
format!("{}...", item.name.chars().take(21).collect::<String>())
} else {
item.name.clone()
};
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96);
cr.set_font_size(11.5);
let nw = cr.text_extents(&disp_name).map(|e| e.x_advance()).unwrap_or(60.0);
cr.move_to(px + ((pw - nw) * 0.5).max(10.0), bottom_of_hero);
let _ = cr.show_text(&disp_name);
cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
cr.rectangle(px + 14.0, bottom_of_hero + 12.0, pw - 28.0, 1.0);
let _ = cr.fill();
let mut iy = bottom_of_hero + 30.0;
let meta_rows = [
("Type", file_type_label(&item)),
("Size", if item.is_dir { "Folder".into() } else { format_size(item.size) }),
];
for (k, v) in meta_rows {
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.58);
cr.set_font_size(9.8);
cr.move_to(px + 14.0, iy);
let _ = cr.show_text(k);
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92);
cr.move_to(px + 68.0, iy);
let _ = cr.show_text(&v);
iy += 18.0;
}
if !item.is_dir && !is_img && !is_audio && !is_video && item.size > 0 && item.size < 256 * 1024 {
if let Ok(raw) = fs::read_to_string(&item.path) {
iy += 8.0;
let box_h = (ph - (iy - py) - 14.0).max(60.0);
if box_h > 64.0 {
draw_rrect(cr, px + 12.0, iy, pw - 24.0, box_h, 6.0);
cr.set_source_rgba(0.0, 0.0, 0.0, 0.24);
let _ = cr.fill();
cr.rectangle(px + 16.0, iy + 6.0, pw - 32.0, box_h - 12.0);
cr.clip();
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.84);
cr.set_font_size(9.2);
let mut ly = iy + 18.0;
for line in raw.lines().take(24) {
let clean: String = line.chars().take(34).collect::<String>();
cr.move_to(px + 18.0, ly);
let _ = cr.show_text(&clean);
ly += 13.5;
if ly > iy + box_h - 6.0 { break; }
}
}
}
}
}
}
let _ = cr.restore();
}
fn render(&mut self, cr: &Context) {
let (bg, fg, acc) = self.theme.colors();
let op = self.theme.opacity;
let wf = self.w as f64;
let hf = self.h as f64;
cr.set_operator(cairo::Operator::Source);
cr.set_source_rgba(bg.0 * 0.88, bg.1 * 0.88, bg.2 * 0.90, op);
let _ = cr.paint();
cr.set_operator(cairo::Operator::Over);
cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
cr.set_source_rgba(bg.0 * 0.62, bg.1 * 0.64, bg.2 * 0.70, (op + 0.03).min(1.0));
cr.rectangle(0.0, 0.0, wf, 38.0);
let _ = cr.fill();
cr.set_source_rgba(bg.0 * 1.15 + 0.02, bg.1 * 1.15 + 0.02, bg.2 * 1.18 + 0.03, (op + 0.02).min(1.0));
cr.rectangle(0.0, 38.0, wf, 42.0);
let _ = cr.fill();
cr.set_source_rgba(bg.0 * 1.02 + 0.01, bg.1 * 1.02 + 0.01, bg.2 * 1.05 + 0.02, (op + 0.01).min(1.0));
cr.rectangle(0.0, 80.0, wf, 42.0);
let _ = cr.fill();
cr.set_source_rgba(bg.0 * 0.95 + 0.01, bg.1 * 0.95 + 0.01, bg.2 * 0.98 + 0.01, op);
cr.rectangle(0.0, 122.0, 216.0, (hf - 148.0).max(100.0));
let _ = cr.fill();
if let Some((px, py, pw, ph)) = self.preview_rect() {
cr.set_source_rgba(bg.0 * 0.95 + 0.01, bg.1 * 0.95 + 0.01, bg.2 * 0.98 + 0.01, op);
cr.rectangle(px, py, pw, ph);
let _ = cr.fill();
}
cr.set_source_rgba(bg.0 * 0.78, bg.1 * 0.80, bg.2 * 0.86, (op + 0.02).min(1.0));
cr.rectangle(0.0, hf - 26.0, wf, 26.0);
let _ = cr.fill();
cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
cr.rectangle(0.0, 80.0, wf, 1.0);
cr.rectangle(0.0, 122.0, wf, 1.0);
cr.rectangle(216.0, 122.0, 1.0, (hf - 148.0).max(100.0));
if let Some((px, py, _, ph)) = self.preview_rect() {
cr.rectangle(px, py, 1.0, ph);
}
cr.rectangle(0.0, hf - 26.0, wf, 1.0);
let _ = cr.fill();
let mut tx = 14.0;
for (i, tab) in self.tabs.iter().enumerate() {
let tw = 180.0;
let is_act = i == self.active_tab;
let is_hov = self.hover_tab == Some(i) || self.drop_target_tab == Some(i);
if is_act {
draw_chrome_tab(cr, tx, 6.0, tw, 33.0);
cr.set_source_rgba(bg.0 * 1.15 + 0.02, bg.1 * 1.15 + 0.02, bg.2 * 1.18 + 0.03, (op + 0.02).min(1.0));
let _ = cr.fill();
stroke_tab_rim(cr, tx, 6.0, tw, 33.0);
} else {
if is_hov {
draw_rrect(cr, tx + 3.0, 7.0, tw - 6.0, 26.0, 7.0);
cr.set_source_rgba(1.0, 1.0, 1.0, 0.09);
let _ = cr.fill();
}
if i + 1 != self.active_tab {
cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
cr.rectangle(tx + tw + 1.0, 12.0, 1.0, 16.0);
let _ = cr.fill();
}
}
draw_win11_folder(cr, tx + 14.0, 14.5, 15.0, 12.0, self.folder_color_idx(&tab.dir));
let tname = tab.dir.file_name().and_then(|n| n.to_str()).unwrap_or("This PC");
let disp: String = if tname.chars().count() > 15 {
format!("{}...", tname.chars().take(13).collect::<String>())
} else {
tname.to_string()
};
cr.set_source_rgba(fg.0, fg.1, fg.2, if is_act { 1.0 } else { 0.80 });
cr.set_font_size(11.0);
cr.move_to(tx + 34.0, 25.0);
let _ = cr.show_text(&disp);
if self.tabs.len() > 1 {
if is_hov {
draw_rrect(cr, tx + tw - 24.0, 13.0, 16.0, 16.0, 8.0);
cr.set_source_rgba(1.0, 1.0, 1.0, 0.12);
let _ = cr.fill();
}
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.68);
cr.set_font_size(10.0);
cr.move_to(tx + tw - 19.0, 24.5);
let _ = cr.show_text("x");
}
tx += tw + 4.0;
}
if self.tabs.len() < 5 {
draw_rrect(cr, tx + 2.0, 8.0, 26.0, 24.0, 7.0);
cr.set_source_rgba(1.0, 1.0, 1.0, if self.hover_tab == Some(99) { 0.14 } else { 0.0 });
let _ = cr.fill();
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.88);
cr.set_font_size(13.0);
cr.move_to(tx + 10.5, 24.5);
let _ = cr.show_text("+");
}
let dots = [
(wf - 62.0, 19.0, (0.16, 0.78, 0.32), "+"),
(wf - 42.0, 19.0, (0.98, 0.74, 0.18), "-"),
(wf - 22.0, 19.0, (0.96, 0.32, 0.30), "x"),
];
for (di, &(dx, dy, col, sym)) in dots.iter().enumerate() {
cr.new_sub_path();
cr.arc(dx, dy, 6.5, 0.0, std::f64::consts::TAU);
cr.set_source_rgba(col.0, col.1, col.2, 0.96);
let _ = cr.fill();
if self.hover_dot == Some(di) {
cr.set_source_rgba(0.10, 0.08, 0.08, 0.88);
cr.set_font_size(9.5);
cr.move_to(dx - 2.8, dy + 3.0);
let _ = cr.show_text(sym);
}
}
for (i, &(bx, by, bw, bh, kind)) in self.nav_buttons().iter().enumerate() {
let is_hov = self.hover_nav == Some(i);
if is_hov {
draw_rrect(cr, bx, by, bw, bh, 6.0);
cr.set_source_rgba(1.0, 1.0, 1.0, 0.10);
let _ = cr.fill();
}
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90);
cr.set_line_width(1.5);
let cx = bx + bw * 0.5;
let cy = by + bh * 0.5;
match kind {
"back" => {
cr.new_sub_path();
cr.move_to(cx + 5.0, cy); cr.line_to(cx - 5.0, cy);
cr.move_to(cx - 1.0, cy - 4.0); cr.line_to(cx - 5.0, cy); cr.line_to(cx - 1.0, cy + 4.0);
let _ = cr.stroke();
}
"fwd" => {
cr.new_sub_path();
cr.move_to(cx - 5.0, cy); cr.line_to(cx + 5.0, cy);
cr.move_to(cx + 1.0, cy - 4.0); cr.line_to(cx + 5.0, cy); cr.line_to(cx + 1.0, cy + 4.0);
let _ = cr.stroke();
}
"up" => {
cr.new_sub_path();
cr.move_to(cx, cy + 5.0); cr.line_to(cx, cy - 5.0);
cr.move_to(cx - 4.0, cy - 1.0); cr.line_to(cx, cy - 5.0); cr.line_to(cx + 4.0, cy - 1.0);
let _ = cr.stroke();
}
_ => {
cr.new_sub_path();
cr.arc(cx, cy, 5.0, 0.5, 5.5);
cr.move_to(cx + 2.2, cy - 5.2);
cr.line_to(cx + 5.2, cy - 3.6);
cr.line_to(cx + 2.6, cy - 1.8);
let _ = cr.stroke();
}
}
}
let search_w = 210.0;
let search_x = wf - search_w - 12.0;
let addr_x = 152.0;
let addr_w = (search_x - addr_x - 8.0).max(160.0);
let _ = cr.save();
draw_rrect(cr, addr_x, 45.0, addr_w, 30.0, 6.0);
cr.set_source_rgba(0.0, 0.0, 0.0, 0.22);
let _ = cr.fill_preserve();
cr.set_source_rgba(1.0, 1.0, 1.0, 0.10);
cr.set_line_width(1.0);
let _ = cr.stroke();
draw_rrect(cr, addr_x + 4.0, 45.0, addr_w - 8.0, 30.0, 5.0);
cr.clip();
cr.new_path();
draw_win11_folder(cr, addr_x + 10.0, 53.0, 15.0, 12.0, self.folder_color_idx(self.cur_dir()));
if self.input_mode == InputMode::NewFolder || self.input_mode == InputMode::AddressPath {
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98);
cr.set_font_size(11.0);
let prompt = match self.input_mode {
InputMode::NewFolder => format!("New Folder Name: {}", self.input_buf),
InputMode::AddressPath => format!("Go to path: {}", self.input_buf),
_ => String::new(),
};
cr.move_to(addr_x + 30.0, 64.0);
let _ = cr.show_text(&prompt);
} else {
let crumbs = self.breadcrumbs();
let mut cx = addr_x + 30.0;
cr.set_font_size(11.0);
for (ci, (clbl, _)) in crumbs.iter().enumerate() {
let cw = cr.text_extents(clbl).map(|e| e.x_advance()).unwrap_or(30.0) + 12.0;
if self.hover_crumb == Some(ci) {
draw_rrect(cr, cx, 48.0, cw, 24.0, 5.0);
cr.set_source_rgba(1.0, 1.0, 1.0, 0.10);
let _ = cr.fill();
}
cr.set_source_rgba(fg.0, fg.1, fg.2, if ci + 1 == crumbs.len() { 0.98 } else { 0.78 });
cr.move_to(cx + 6.0, 64.0);
let _ = cr.show_text(clbl);
cx += cw;
if ci + 1 < crumbs.len() {
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.45);
cr.move_to(cx + 1.0, 64.0);
let _ = cr.show_text(">");
cx += 12.0;
}
}
}
let _ = cr.restore();
let _ = cr.save();
draw_rrect(cr, search_x, 45.0, search_w, 30.0, 6.0);
cr.set_source_rgba(0.0, 0.0, 0.0, 0.22);
let _ = cr.fill_preserve();
cr.set_source_rgba(
if self.input_mode == InputMode::Filter { acc.0 } else { 1.0 },
if self.input_mode == InputMode::Filter { acc.1 } else { 1.0 },
if self.input_mode == InputMode::Filter { acc.2 } else { 1.0 },
if self.input_mode == InputMode::Filter { 0.85 } else { 0.10 },
);
cr.set_line_width(1.0);
let _ = cr.stroke();
cr.new_sub_path();
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.65);
cr.set_line_width(1.4);
cr.arc(search_x + 15.0, 59.0, 4.5, 0.0, std::f64::consts::TAU);
let _ = cr.stroke();
cr.new_sub_path();
cr.move_to(search_x + 18.5, 62.5);
cr.line_to(search_x + 22.0, 66.0);
let _ = cr.stroke();
cr.set_source_rgba(fg.0, fg.1, fg.2, if self.input_mode == InputMode::Filter { 0.98 } else { 0.56 });
cr.set_font_size(11.0);
let stxt = if self.input_mode == InputMode::Filter {
format!("{}|", self.input_buf)
} else {
let folder_nm = self.cur_dir().file_name().and_then(|n| n.to_str()).unwrap_or("Files");
format!("Search {}", folder_nm)
};
cr.move_to(search_x + 28.0, 64.0);
let _ = cr.show_text(&stxt);
let _ = cr.restore();
for (i, &(bx, by, bw, bh, lbl)) in self.cmd_buttons().iter().enumerate() {
if bx + bw > wf - 6.0 { continue; }
let is_hov = self.hover_cmd == Some(i);
let is_act = (i == 8 && self.show_preview) || (i == 9 && self.show_settings);
if i == 0 || is_hov || is_act {
draw_rrect(cr, bx, by, bw, bh, 6.0);
if i == 0 {
cr.set_source_rgba(acc.0, acc.1, acc.2, if is_hov { 0.42 } else { 0.28 });
} else if is_act {
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.24);
} else {
cr.set_source_rgba(1.0, 1.0, 1.0, 0.10);
}
let _ = cr.fill();
}
draw_win11_cmd_icon(cr, i, bx + 7.0, by + 7.5, fg, acc);
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.94);
cr.set_font_size(10.4);
cr.move_to(bx + 25.0, by + 19.0);
let _ = cr.show_text(lbl);
}
let mut sy = 134.0;
let mut drew_pc_hdr = false;
for (i, pl) in self.places.iter().enumerate() {
if pl.is_drive && !drew_pc_hdr {
sy += 5.0;
cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
cr.rectangle(12.0, sy, 192.0, 1.0);
let _ = cr.fill();
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.55);
cr.set_font_size(9.5);
cr.move_to(16.0, sy + 13.0);
let _ = cr.show_text("This PC & Drives");
sy += 19.0;
drew_pc_hdr = true;
}
let is_cur = pl.path.as_ref().map(|p| p == self.cur_dir()).unwrap_or(false);
let is_hov = self.hover_place == Some(i) || self.drop_target_place == Some(i);
if is_cur || is_hov {
draw_rrect(cr, 8.0, sy, 200.0, 29.0, 6.0);
cr.set_source_rgba(
if is_cur { acc.0 } else { 1.0 },
if is_cur { acc.1 } else { 1.0 },
if is_cur { acc.2 } else { 1.0 },
if is_cur { 0.24 } else { 0.08 },
);
let _ = cr.fill();
if is_cur {
draw_rrect(cr, 8.0, sy + 6.5, 3.0, 16.0, 1.5);
cr.set_source_rgba(acc.0, acc.1, acc.2, 1.0);
let _ = cr.fill();
}
}
let is_mounted = pl.path.is_some();
let dyn_badge = if pl.label == "Recycle Bin" {
let tc = trash_item_count();
if tc > 0 { format!("{}", tc) } else { String::new() }
} else {
pl.sub_badge.clone()
};
draw_win11_place_icon(cr, &pl.label, pl.is_drive, pl.is_usb, is_mounted, 16.0, sy + 6.5, acc);
let max_chars = if dyn_badge.is_empty() { 18 } else { 13 };
let short_lbl: String = if pl.label.chars().count() > max_chars {
format!("{}...", pl.label.chars().take(max_chars - 2).collect::<String>())
} else {
pl.label.clone()
};
cr.set_source_rgba(fg.0, fg.1, fg.2, if is_cur { 1.0 } else if is_mounted { 0.90 } else { 0.65 });
cr.set_font_size(10.6);
cr.move_to(38.0, sy + 18.5);
let _ = cr.show_text(&short_lbl);
if !dyn_badge.is_empty() {
let bw = (dyn_badge.len() as f64) * 5.8 + 8.0;
let bx = 204.0 - bw;
draw_rrect(cr, bx, sy + 7.5, bw, 14.0, 3.5);
if is_mounted {
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.24);
} else {
cr.set_source_rgba(0.96, 0.66, 0.22, 0.24);
}
let _ = cr.fill();
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.85);
cr.set_font_size(7.8);
cr.move_to(bx + 4.0, sy + 17.2);
let _ = cr.show_text(&dyn_badge);
}
sy += 30.5;
}
let (mx, my, mw, mh) = self.main_rect();
let rects = self.item_rects();
if let Some(&(_, _, last_y, _, last_h)) = rects.last() {
let content_bottom = last_y + self.scroll_y + last_h + 14.0 - my;
self.max_scroll = (content_bottom - mh).max(0.0);
} else {
self.max_scroll = 0.0;
}
let _ = cr.save();
cr.rectangle(mx, my, mw, mh);
cr.clip();
if !self.grid_mode {
cr.set_source_rgba(1.0, 1.0, 1.0, 0.04);
cr.rectangle(mx, my, mw, 28.0);
let _ = cr.fill();
cr.set_source_rgba(1.0, 1.0, 1.0, 0.07);
cr.rectangle(mx, my + 28.0, mw, 1.0);
let _ = cr.fill();
let arrow = if self.sort_asc { " ^" } else { " v" };
let n_lbl = if self.sort_col == 0 { format!("Name{}", arrow) } else { "Name".into() };
let t_lbl = if self.sort_col == 1 { format!("Type{}", arrow) } else { "Type".into() };
let s_lbl = if self.sort_col == 2 { format!("Size{}", arrow) } else { "Size".into() };
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.78);
cr.set_font_size(10.5);
cr.move_to(mx + 42.0, my + 18.0);
let _ = cr.show_text(&n_lbl);
if mw > 380.0 {
cr.move_to(mx + mw - 210.0, my + 18.0);
let _ = cr.show_text(&t_lbl);
}
cr.move_to(mx + mw - 85.0, my + 18.0);
let _ = cr.show_text(&s_lbl);
}
for &(item_idx, ix, iy, iw, ih) in &rects {
if iy + ih < my || iy > my + mh { continue; }
if !self.grid_mode && iy < my + 30.0 { continue; }
let item = &self.items[item_idx];
let is_sel = self.selected.contains(&item_idx);
let is_hov = self.hover_item == Some(item_idx) || self.drop_target_item == Some(item_idx);
if is_sel || is_hov {
draw_rrect(cr, ix, iy, iw, ih, 6.0);
if is_sel {
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.28);
let _ = cr.fill_preserve();
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.72);
cr.set_line_width(1.0);
let _ = cr.stroke();
} else {
cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
let _ = cr.fill();
}
}
let is_renaming = self.input_mode == InputMode::Rename && self.rename_idx == Some(item_idx);
let ext = item.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_uppercase();
if self.grid_mode {
let ex = ix + (iw - 46.0) * 0.5;
let ey = iy + 10.0;
if item.is_dir {
draw_win11_folder(cr, ex, ey, 46.0, 36.0, self.folder_color_idx(&item.path));
} else {
draw_win11_file(cr, ex + 7.0, ey + 1.0, 32.0, 38.0, &ext, acc);
}
if is_renaming {
let bx = ix + 3.0;
let by = iy + 50.0;
let bw = iw - 6.0;
let bh = 21.0;
draw_rrect(cr, bx, by, bw, bh, 4.0);
cr.set_source_rgba(0.08, 0.10, 0.14, 0.96);
let _ = cr.fill_preserve();
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98);
cr.set_line_width(1.3);
let _ = cr.stroke();
let _ = cr.save();
cr.rectangle(bx + 3.0, by, bw - 6.0, bh);
cr.clip();
cr.set_font_size(10.2);
let chars: Vec<char> = self.input_buf.chars().collect();
let cur = self.rename_cursor.min(chars.len());
let pre: String = chars[..cur].iter().collect();
let pre_w = cr.text_extents(&pre).map(|e| e.x_advance()).unwrap_or(0.0);
let full_w = cr.text_extents(&self.input_buf).map(|e| e.x_advance()).unwrap_or(0.0);
let scroll_x = if pre_w > bw - 12.0 { pre_w - (bw - 12.0) } else { 0.0 };
if self.rename_sel_all && full_w > 0.0 {
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.36);
cr.rectangle(bx + 4.0 - scroll_x, by + 3.0, full_w.min(bw - 8.0), bh - 6.0);
let _ = cr.fill();
}
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.99);
cr.move_to(bx + 4.0 - scroll_x, by + 14.5);
let _ = cr.show_text(&self.input_buf);
cr.set_source_rgba(acc.0, acc.1, acc.2, 1.0);
cr.rectangle(bx + 4.0 + pre_w - scroll_x, by + 3.5, 1.3, bh - 7.0);
let _ = cr.fill();
let _ = cr.restore();
} else {
let short_name: String = if item.name.chars().count() > 13 {
format!("{}...", item.name.chars().take(11).collect::<String>())
} else {
item.name.clone()
};
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96);
cr.set_font_size(10.5);
let nw = cr.text_extents(&short_name).map(|e| e.x_advance()).unwrap_or(40.0);
cr.move_to(ix + ((iw - nw) * 0.5).max(4.0), iy + 63.0);
let _ = cr.show_text(&short_name);
let meta = if item.is_dir { "Folder".into() } else { format_size(item.size) };
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.58);
cr.set_font_size(8.6);
let mw_t = cr.text_extents(&meta).map(|e| e.x_advance()).unwrap_or(28.0);
cr.move_to(ix + ((iw - mw_t) * 0.5).max(4.0), iy + 79.0);
let _ = cr.show_text(&meta);
}
} else {
if item.is_dir {
draw_win11_folder(cr, ix + 10.0, iy + 7.0, 18.0, 15.0, self.folder_color_idx(&item.path));
} else {
draw_win11_file(cr, ix + 11.0, iy + 6.0, 15.0, 18.0, "", acc);
}
let name_max_w = if mw > 380.0 { (iw - 245.0).max(80.0) } else { (iw - 125.0).max(80.0) };
if is_renaming {
let bx = ix + 34.0;
let by = iy + 4.0;
let bw = name_max_w.min(280.0);
let bh = ih - 8.0;
draw_rrect(cr, bx, by, bw, bh, 4.0);
cr.set_source_rgba(0.08, 0.10, 0.14, 0.96);
let _ = cr.fill_preserve();
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98);
cr.set_line_width(1.3);
let _ = cr.stroke();
let _ = cr.save();
cr.rectangle(bx + 4.0, by, bw - 8.0, bh);
cr.clip();
cr.set_font_size(11.0);
let chars: Vec<char> = self.input_buf.chars().collect();
let cur = self.rename_cursor.min(chars.len());
let pre: String = chars[..cur].iter().collect();
let pre_w = cr.text_extents(&pre).map(|e| e.x_advance()).unwrap_or(0.0);
let full_w = cr.text_extents(&self.input_buf).map(|e| e.x_advance()).unwrap_or(0.0);
let scroll_x = if pre_w > bw - 14.0 { pre_w - (bw - 14.0) } else { 0.0 };
if self.rename_sel_all && full_w > 0.0 {
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.36);
cr.rectangle(bx + 5.0 - scroll_x, by + 3.0, full_w.min(bw - 10.0), bh - 6.0);
let _ = cr.fill();
}
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.99);
cr.move_to(bx + 5.0 - scroll_x, iy + 19.0);
let _ = cr.show_text(&self.input_buf);
cr.set_source_rgba(acc.0, acc.1, acc.2, 1.0);
cr.rectangle(bx + 5.0 + pre_w - scroll_x, by + 3.5, 1.4, bh - 7.0);
let _ = cr.fill();
let _ = cr.restore();
} else {
let _ = cr.save();
cr.rectangle(ix + 34.0, iy, name_max_w, ih);
cr.clip();
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96);
cr.set_font_size(11.0);
cr.move_to(ix + 36.0, iy + 19.0);
let _ = cr.show_text(&item.name);
let _ = cr.restore();
}
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.68);
cr.set_font_size(10.0);
if mw > 380.0 {
cr.move_to(ix + iw - 210.0, iy + 19.0);
let _ = cr.show_text(&file_type_label(item));
}
let sz_txt = if item.is_dir { String::new() } else { format_size(item.size) };
cr.move_to(ix + iw - 85.0, iy + 19.0);
let _ = cr.show_text(&sz_txt);
}
}
if self.drag_moving {
let badge = if let Some(di) = self.drop_target_item {
format!("Move {} item(s) -> {}", self.selected.len(), self.items[di].name)
} else if let Some(pi) = self.drop_target_place {
format!("Move {} item(s) -> {}", self.selected.len(), self.places[pi].label)
} else if let Some(ti) = self.drop_target_tab {
let tn = self.tabs[ti].dir.file_name().and_then(|n| n.to_str()).unwrap_or("Tab");
format!("Move {} item(s) -> {}", self.selected.len(), tn)
} else {
format!("Moving {} item(s)", self.selected.len())
};
cr.set_font_size(10.5);
let bw = cr.text_extents(&badge).map(|e| e.x_advance()).unwrap_or(110.0) + 20.0;
let bx = (self.drag_cur.0 + 14.0).min(wf - bw - 8.0);
let by = (self.drag_cur.1 + 14.0).min(hf - 34.0);
draw_rrect(cr, bx, by, bw, 24.0, 6.0);
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.94);
let _ = cr.fill();
cr.set_source_rgba(0.06, 0.08, 0.12, 0.98);
cr.move_to(bx + 10.0, by + 15.5);
let _ = cr.show_text(&badge);
}
if self.dragging {
let rx = self.drag_start.0.min(self.drag_cur.0);
let ry = self.drag_start.1.min(self.drag_cur.1);
let rw = (self.drag_start.0 - self.drag_cur.0).abs();
let rh = (self.drag_start.1 - self.drag_cur.1).abs();
if rw > 3.0 || rh > 3.0 {
cr.rectangle(rx, ry, rw, rh);
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.22);
let _ = cr.fill_preserve();
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.85);
cr.set_line_width(1.0);
let _ = cr.stroke();
}
}
let _ = cr.restore();
if let Some((px, py, pw, ph)) = self.preview_rect() {
self.render_preview_pane(cr, px, py, pw, ph, fg, acc);
}
let sel_cnt = self.selected.len();
let sel_bytes: u64 = self
.selected
.iter()
.filter_map(|&i| self.items.get(i))
.filter(|it| !it.is_dir)
.map(|it| it.size)
.sum();
let mut status_str = format!("{} items", self.filtered_indices.len());
if sel_cnt > 0 {
if sel_cnt == 1 {
if let Some(&idx) = self.selected.iter().next() {
if let Some(it) = self.items.get(idx) {
status_str.push_str(&format!(
"   |   1 item selected: {} ({})",
it.name,
if it.is_dir { "Folder".into() } else { format_size(it.size) }
));
}
}
} else {
status_str.push_str(&format!("   |   {} items selected ({})", sel_cnt, format_size(sel_bytes)));
}
}
if !self.status_note.is_empty() {
status_str.push_str(&format!("   |   {}", self.status_note));
}
let _ = cr.save();
cr.rectangle(10.0, hf - 26.0, wf - 200.0, 26.0);
cr.clip();
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.88);
cr.set_font_size(10.5);
cr.move_to(14.0, hf - 9.0);
let _ = cr.show_text(&status_str);
let _ = cr.restore();
let theme_badge = format!("{} · {:.0}%", BG_PRESET_NAMES[self.theme.bg_preset], self.theme.opacity * 100.0);
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.70);
cr.set_font_size(10.0);
let tbw = cr.text_extents(&theme_badge).map(|e| e.x_advance()).unwrap_or(90.0);
cr.move_to(wf - tbw - 14.0, hf - 9.0);
let _ = cr.show_text(&theme_badge);
// Dedicated Appearance & Settings Popover Menu
if self.show_settings {
let (sx, sy, sw, sh) = self.settings_rect();
let _ = cr.save();
draw_rrect(cr, sx, sy, sw, sh, 10.0);
cr.set_source_rgba(bg.0 * 1.16 + 0.02, bg.1 * 1.16 + 0.02, bg.2 * 1.22 + 0.03, 0.98);
let _ = cr.fill_preserve();
cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
cr.set_line_width(1.0);
let _ = cr.stroke();
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96);
cr.set_font_size(11.8);
cr.move_to(sx + 16.0, sy + 24.0);
let _ = cr.show_text("Explorer Appearance");
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72);
cr.set_font_size(10.0);
cr.move_to(sx + 16.0, sy + 48.0);
let _ = cr.show_text("Window Opacity");
let pct = format!("{:.0}%", self.theme.opacity * 100.0);
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98);
cr.move_to(sx + sw - 46.0, sy + 48.0);
let _ = cr.show_text(&pct);
let track_x = sx + 16.0;
let track_y = sy + 60.0;
let track_w = sw - 32.0;
let t_norm = ((self.theme.opacity - 0.45) / 0.55).clamp(0.0, 1.0);
draw_rrect(cr, track_x, track_y, track_w, 5.0, 2.5);
cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
let _ = cr.fill();
draw_rrect(cr, track_x, track_y, track_w * t_norm, 5.0, 2.5);
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.95);
let _ = cr.fill();
let knob_x = track_x + track_w * t_norm;
cr.new_sub_path();
cr.arc(knob_x, track_y + 2.5, 7.0, 0.0, std::f64::consts::TAU);
cr.set_source_rgba(1.0, 1.0, 1.0, 0.98);
let _ = cr.fill();
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72);
cr.set_font_size(10.0);
cr.move_to(sx + 16.0, sy + 92.0);
let _ = cr.show_text("Background Tint");
let tint_cols = [
(0.26, 0.34, 0.46),
(0.14, 0.14, 0.16),
(0.09, 0.12, 0.20),
(0.05, 0.05, 0.07),
(0.20, 0.15, 0.14),
];
for (ti, &tc) in tint_cols.iter().enumerate() {
let cx = sx + 28.0 + (ti as f64) * 46.0;
let cy = sy + 114.0;
cr.new_sub_path();
cr.arc(cx, cy, 12.0, 0.0, std::f64::consts::TAU);
cr.set_source_rgba(tc.0, tc.1, tc.2, 0.98);
let _ = cr.fill_preserve();
if self.theme.bg_preset == ti {
cr.set_source_rgba(acc.0, acc.1, acc.2, 1.0);
cr.set_line_width(2.2);
} else {
cr.set_source_rgba(1.0, 1.0, 1.0, 0.22);
cr.set_line_width(1.0);
}
let _ = cr.stroke();
}
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.62);
cr.set_font_size(9.5);
cr.move_to(sx + 16.0, sy + 140.0);
let _ = cr.show_text(BG_PRESET_NAMES[self.theme.bg_preset]);
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72);
cr.set_font_size(10.0);
cr.move_to(sx + 16.0, sy + 166.0);
let _ = cr.show_text("Folder Accent Color");
let active_fcol = if let Some(&idx) = self.selected.iter().next() {
if let Some(it) = self.items.get(idx) {
if it.is_dir { self.folder_color_idx(&it.path) } else { self.folder_color_idx(self.cur_dir()) }
} else {
self.folder_color_idx(self.cur_dir())
}
} else {
self.folder_color_idx(self.cur_dir())
};
for (fi, &(_, _, fc)) in FOLDER_PALETTES.iter().enumerate() {
let cx = sx + 26.0 + (fi as f64) * 39.0;
let cy = sy + 188.0;
cr.new_sub_path();
cr.arc(cx, cy, 11.0, 0.0, std::f64::consts::TAU);
cr.set_source_rgba(fc.0, fc.1, fc.2, 0.98);
let _ = cr.fill_preserve();
if active_fcol == fi {
cr.set_source_rgba(1.0, 1.0, 1.0, 0.98);
cr.set_line_width(2.0);
} else {
cr.set_source_rgba(0.0, 0.0, 0.0, 0.25);
cr.set_line_width(1.0);
}
let _ = cr.stroke();
}
let toggles = [
("Show Hidden Files (Ctrl+H)", self.show_hidden, sy + 216.0),
("Preview Pane (Ctrl+P)", self.show_preview, sy + 252.0),
];
for (tlbl, is_on, ty) in toggles {
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90);
cr.set_font_size(10.4);
cr.move_to(sx + 16.0, ty + 15.0);
let _ = cr.show_text(tlbl);
let pill_x = sx + sw - 52.0;
draw_rrect(cr, pill_x, ty + 2.0, 36.0, 18.0, 9.0);
if is_on {
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.92);
} else {
cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
}
let _ = cr.fill();
cr.new_sub_path();
cr.arc(if is_on { pill_x + 26.0 } else { pill_x + 10.0 }, ty + 11.0, 6.5, 0.0, std::f64::consts::TAU);
cr.set_source_rgba(1.0, 1.0, 1.0, 0.98);
let _ = cr.fill();
}
let _ = cr.restore();
}
// Floating Context Menu
if let Some((cx, cy, _)) = self.ctx_menu {
let citems = self.ctx_items();
let cw = 216.0;
let ch = (citems.len() as f64) * 29.0 + 10.0;
let px = cx.min(wf - cw - 8.0).max(8.0);
let py = cy.min(hf - ch - 8.0).max(8.0);
let _ = cr.save();
draw_rrect(cr, px, py, cw, ch, 8.0);
cr.set_source_rgba(bg.0 * 1.15 + 0.02, bg.1 * 1.15 + 0.02, bg.2 * 1.20 + 0.03, 0.98);
let _ = cr.fill_preserve();
cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
cr.set_line_width(1.0);
let _ = cr.stroke();
for (i, label) in citems.iter().enumerate() {
let iy = py + 5.0 + (i as f64) * 29.0;
if self.hover_ctx == Some(i) {
draw_rrect(cr, px + 5.0, iy, cw - 10.0, 25.0, 5.0);
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.30);
let _ = cr.fill();
}
let disp_lbl = label.strip_prefix("Side: ").unwrap_or(label);
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96);
cr.set_font_size(11.0);
cr.move_to(px + 14.0, iy + 16.5);
let _ = cr.show_text(disp_lbl);
}
let _ = cr.restore();
}
}
}
#[no_mangle]
pub extern "C" fn rs_render_frame(buf: *mut u8, width: i32, height: i32, stride: i32) {
if buf.is_null() || width <= 0 || height <= 0 { return; }
let len = (stride as usize) * (height as usize);
let slice = unsafe { std::slice::from_raw_parts_mut(buf, len) };
if let Ok(surf) = ImageSurface::create_for_data(slice, Format::ARgb32, width, height, stride) {
if let Ok(cr) = Context::new(&surf) {
STATE.with(|cell| {
if let Some(ref mut st) = *cell.borrow_mut() {
st.w = width;
st.h = height;
st.render(&cr);
}
});
}
}
}
#[no_mangle]
pub extern "C" fn rs_on_pointer_move(x: f64, y: f64) {
STATE.with(|cell| {
if let Some(ref mut st) = *cell.borrow_mut() {
st.ptr_x = x;
st.ptr_y = y;
if st.dragging_opacity {
let (sx, _, sw, _) = st.settings_rect();
let track_x = sx + 16.0;
let track_w = sw - 32.0;
let norm = ((x - track_x) / track_w).clamp(0.0, 1.0);
st.theme.opacity = 0.45 + norm * 0.55;
unsafe { wl_request_redraw(); }
return;
}
if let Some((cx, cy, _)) = st.ctx_menu {
let citems = st.ctx_items();
let cw = 216.0;
let ch = (citems.len() as f64) * 29.0 + 10.0;
let px = cx.min(st.w as f64 - cw - 8.0).max(8.0);
let py = cy.min(st.h as f64 - ch - 8.0).max(8.0);
st.hover_ctx = None;
if x >= px && x <= px + cw && y >= py + 5.0 && y <= py + ch - 5.0 {
let idx = ((y - (py + 5.0)) / 29.0).floor() as usize;
if idx < citems.len() { st.hover_ctx = Some(idx); }
}
unsafe { wl_request_redraw(); }
return;
}
if let Some(pidx) = st.drag_pending_item {
if (x - st.drag_start.0).hypot(y - st.drag_start.1) > 6.0 {
st.drag_moving = true;
st.drag_pending_item = None;
if !st.selected.contains(&pidx) {
st.selected.clear();
st.selected.insert(pidx);
}
}
}
if st.drag_moving {
st.drag_cur = (x, y);
st.drop_target_item = None;
st.drop_target_place = None;
st.drop_target_tab = None;
if y >= 6.0 && y <= 38.0 {
let mut tx = 14.0;
for i in 0..st.tabs.len() {
if x >= tx && x <= tx + 180.0 && i != st.active_tab {
st.drop_target_tab = Some(i);
break;
}
tx += 184.0;
}
}
if st.drop_target_tab.is_none() && x >= 8.0 && x <= 208.0 && y >= 134.0 {
let mut sy = 134.0;
let mut drew_pc = false;
for (i, pl) in st.places.iter().enumerate() {
if pl.is_drive && !drew_pc { sy += 24.0; drew_pc = true; }
if y >= sy && y <= sy + 29.0 {
if let Some(ref p) = pl.path {
if p != st.cur_dir() && p.is_dir() {
st.drop_target_place = Some(i);
}
}
break;
}
sy += 30.5;
}
}
let (mx, my, mw, mh) = st.main_rect();
if st.drop_target_tab.is_none() && st.drop_target_place.is_none()
&& x >= mx && x <= mx + mw && y >= my && y <= my + mh
{
for (item_idx, ix, iy, iw, ih) in st.item_rects() {
if !st.grid_mode && iy < my + 30.0 { continue; }
if x >= ix && x <= ix + iw && y >= iy && y <= iy + ih {
if st.items[item_idx].is_dir && !st.selected.contains(&item_idx) {
st.drop_target_item = Some(item_idx);
}
break;
}
}
}
unsafe { wl_request_redraw(); }
return;
}
if st.dragging {
st.drag_cur = (x, y);
let rx0 = st.drag_start.0.min(x);
let ry0 = st.drag_start.1.min(y);
let rx1 = st.drag_start.0.max(x);
let ry1 = st.drag_start.1.max(y);
st.selected.clear();
for (item_idx, ix, iy, iw, ih) in st.item_rects() {
if ix + iw >= rx0 && ix <= rx1 && iy + ih >= ry0 && iy <= ry1 {
st.selected.insert(item_idx);
}
}
unsafe { wl_request_redraw(); }
return;
}
let wf = st.w as f64;
let mut new_dot = None;
let dot_xs = [wf - 62.0, wf - 42.0, wf - 22.0];
for (di, &dx) in dot_xs.iter().enumerate() {
if (x - dx).hypot(y - 19.0) <= 8.5 { new_dot = Some(di); break; }
}
let mut new_tab = None;
if new_dot.is_none() && y >= 6.0 && y <= 38.0 {
let mut tx = 14.0;
for i in 0..st.tabs.len() {
if x >= tx && x <= tx + 180.0 { new_tab = Some(i); break; }
tx += 184.0;
}
if new_tab.is_none() && st.tabs.len() < 5 && x >= tx + 2.0 && x <= tx + 28.0 {
new_tab = Some(99);
}
}
let mut new_nav = None;
for (i, &(bx, by, bw, bh, _)) in st.nav_buttons().iter().enumerate() {
if x >= bx && x <= bx + bw && y >= by && y <= by + bh { new_nav = Some(i); break; }
}
let mut new_crumb = None;
let search_x = wf - 222.0;
let addr_x = 152.0;
let addr_w = (search_x - addr_x - 8.0).max(160.0);
if st.input_mode == InputMode::None && x >= addr_x && x <= addr_x + addr_w && y >= 45.0 && y <= 75.0 {
let crumbs = st.breadcrumbs();
let mut cx = addr_x + 30.0;
for (ci, (clbl, _)) in crumbs.iter().enumerate() {
let cw = (clbl.chars().count() as f64) * 6.8 + 14.0;
if x >= cx && x <= cx + cw { new_crumb = Some(ci); break; }
cx += cw + 12.0;
}
}
let mut new_cmd = None;
for (i, &(bx, by, bw, bh, _)) in st.cmd_buttons().iter().enumerate() {
if x >= bx && x <= bx + bw && y >= by && y <= by + bh { new_cmd = Some(i); break; }
}
let mut new_place = None;
if x >= 8.0 && x <= 208.0 && y >= 134.0 {
let mut sy = 134.0;
let mut drew_pc = false;
for (i, pl) in st.places.iter().enumerate() {
if pl.is_drive && !drew_pc { sy += 24.0; drew_pc = true; }
if y >= sy && y <= sy + 29.0 { new_place = Some(i); break; }
sy += 30.5;
}
}
let mut new_item = None;
let (mx, my, mw, mh) = st.main_rect();
if x >= mx && x <= mx + mw && y >= my && y <= my + mh {
for (item_idx, ix, iy, iw, ih) in st.item_rects() {
if !st.grid_mode && iy < my + 30.0 { continue; }
if x >= ix && x <= ix + iw && y >= iy && y <= iy + ih { new_item = Some(item_idx); break; }
}
}
if new_dot != st.hover_dot || new_tab != st.hover_tab || new_nav != st.hover_nav
|| new_crumb != st.hover_crumb || new_cmd != st.hover_cmd
|| new_place != st.hover_place || new_item != st.hover_item
{
st.hover_dot = new_dot;
st.hover_tab = new_tab;
st.hover_nav = new_nav;
st.hover_crumb = new_crumb;
st.hover_cmd = new_cmd;
st.hover_place = new_place;
st.hover_item = new_item;
unsafe { wl_request_redraw(); }
}
}
});
}
#[no_mangle]
pub extern "C" fn rs_on_pointer_button(button: u32, state: u32, x: f64, y: f64) {
const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;
const BTN_SIDE: u32 = 0x113;
const BTN_EXTRA: u32 = 0x114;
const PRESSED: u32 = 1;
STATE.with(|cell| {
if let Some(ref mut st) = *cell.borrow_mut() {
if state != PRESSED {
if button == BTN_LEFT {
if st.dragging_opacity {
st.dragging_opacity = false;
st.theme.save();
unsafe { wl_request_redraw(); }
return;
}
st.drag_pending_item = None;
if st.drag_moving {
let dest_dir = if let Some(di) = st.drop_target_item {
st.items.get(di).map(|it| it.path.clone())
} else if let Some(pi) = st.drop_target_place {
st.places.get(pi).and_then(|pl| pl.path.clone())
} else if let Some(ti) = st.drop_target_tab {
st.tabs.get(ti).map(|tb| tb.dir.clone())
} else {
None
};
st.drag_moving = false;
st.drop_target_item = None;
st.drop_target_place = None;
st.drop_target_tab = None;
if let Some(target_dir) = dest_dir {
let srcs: Vec<PathBuf> = st.selected.iter()
.filter_map(|&i| st.items.get(i).map(|it| it.path.clone()))
.collect();
let mut moved = 0;
for src in srcs {
if src == target_dir { continue; }
if let Some(fname) = src.file_name() {
let dst = target_dir.join(fname);
if !dst.exists() && fs::rename(&src, &dst).is_ok() { moved += 1; }
}
}
if moved > 0 {
let tname = target_dir.file_name().and_then(|n| n.to_str()).unwrap_or("folder").to_string();
st.reload();
st.status_note = format!("Moved {} item(s) to {}", moved, tname);
}
}
unsafe { wl_request_redraw(); }
} else if st.dragging {
st.dragging = false;
unsafe { wl_request_redraw(); }
}
}
return;
}
if button == BTN_SIDE {
if let Some(p) = st.tabs[st.active_tab].history.pop() {
let cur = st.cur_dir().clone();
st.tabs[st.active_tab].forward.push(cur);
st.navigate(p, false);
unsafe { wl_request_redraw(); }
}
return;
}
if button == BTN_EXTRA {
if let Some(n) = st.tabs[st.active_tab].forward.pop() {
let cur = st.cur_dir().clone();
st.tabs[st.active_tab].history.push(cur);
st.navigate(n, false);
unsafe { wl_request_redraw(); }
}
return;
}
if let Some((cx, cy, target)) = st.ctx_menu {
let citems = st.ctx_items();
let cw = 216.0;
let ch = (citems.len() as f64) * 29.0 + 10.0;
let px = cx.min(st.w as f64 - cw - 8.0).max(8.0);
let py = cy.min(st.h as f64 - ch - 8.0).max(8.0);
st.ctx_menu = None;
if button == BTN_LEFT && x >= px && x <= px + cw && y >= py + 5.0 && y <= py + ch - 5.0 {
let idx = ((y - (py + 5.0)) / 29.0).floor() as usize;
if let Some(&act) = citems.get(idx) { st.execute_action(act, target); }
}
unsafe { wl_request_redraw(); }
return;
}
if button == BTN_RIGHT && x >= 8.0 && x <= 212.0 && y >= 122.0 {
if let Some(pi) = st.hover_place {
st.ctx_menu = Some((x, y, CtxTarget::SidebarPlace(pi)));
st.hover_ctx = None;
unsafe { wl_request_redraw(); }
}
return;
}
if button == BTN_MIDDLE {
if let Some(ti) = st.hover_tab {
if ti < st.tabs.len() && st.tabs.len() > 1 {
st.tabs.remove(ti);
if st.active_tab >= st.tabs.len() { st.active_tab = st.tabs.len() - 1; }
st.reload();
unsafe { wl_request_redraw(); }
}
return;
}
if let Some(pi) = st.hover_place {
st.open_place(pi, true);
unsafe { wl_request_redraw(); }
return;
}
if let Some(hi) = st.hover_item {
st.selected.clear();
st.selected.insert(hi);
st.execute_action("Open in New Tab", CtxTarget::MainItem(Some(hi)));
unsafe { wl_request_redraw(); }
return;
}
}
if button == BTN_LEFT {
if st.input_mode == InputMode::Rename {
st.commit_rename();
}
if st.show_settings {
let (sx, sy, sw, sh) = st.settings_rect();
if x >= sx && x <= sx + sw && y >= sy && y <= sy + sh {
if y >= sy + 50.0 && y <= sy + 76.0 {
let track_x = sx + 16.0;
let track_w = sw - 32.0;
let norm = ((x - track_x) / track_w).clamp(0.0, 1.0);
st.theme.opacity = 0.45 + norm * 0.55;
st.dragging_opacity = true;
st.theme.save();
} else if y >= sy + 98.0 && y <= sy + 132.0 {
for ti in 0..5 {
let cx = sx + 28.0 + (ti as f64) * 46.0;
if (x - cx).abs() <= 16.0 {
st.theme.bg_preset = ti;
st.theme.save();
break;
}
}
} else if y >= sy + 172.0 && y <= sy + 206.0 {
for fi in 0..6 {
let cx = sx + 26.0 + (fi as f64) * 39.0;
if (x - cx).abs() <= 15.0 {
let mut applied = false;
let sel_ids: Vec<usize> = st.selected.iter().copied().collect();
for idx in sel_ids {
if let Some(it) = st.items.get(idx) {
if it.is_dir {
st.theme.folder_colors.insert(it.path.display().to_string(), fi);
applied = true;
}
}
}
if !applied {
st.theme.folder_colors.insert(st.cur_dir().display().to_string(), fi);
}
st.theme.save();
break;
}
}
} else if y >= sy + 214.0 && y <= sy + 244.0 {
st.show_hidden = !st.show_hidden;
st.reload();
} else if y >= sy + 248.0 && y <= sy + 280.0 {
st.show_preview = !st.show_preview;
}
unsafe { wl_request_redraw(); }
return;
} else if st.hover_cmd != Some(9) {
st.show_settings = false;
}
}
if let Some(di) = st.hover_dot {
match di {
0 => st.show_preview = !st.show_preview,
1 => { st.selected.clear(); st.status_note = "Selection cleared".into(); }
2 => { unsafe { wl_request_close(); } return; }
_ => {}
}
unsafe { wl_request_redraw(); }
return;
}
if let Some(ti) = st.hover_tab {
if ti == 99 && st.tabs.len() < 5 {
let cur = st.cur_dir().clone();
st.tabs.push(FolderTab { dir: cur, history: Vec::new(), forward: Vec::new() });
st.active_tab = st.tabs.len() - 1;
st.reload();
} else if ti < st.tabs.len() {
let tab_x = 14.0 + (ti as f64) * 184.0;
if st.tabs.len() > 1 && x >= tab_x + 150.0 {
st.tabs.remove(ti);
if st.active_tab >= st.tabs.len() { st.active_tab = st.tabs.len() - 1; }
st.reload();
} else {
st.active_tab = ti;
st.reload();
}
}
unsafe { wl_request_redraw(); }
return;
}
if let Some(ni) = st.hover_nav {
match ni {
0 => {
if let Some(p) = st.tabs[st.active_tab].history.pop() {
let cur = st.cur_dir().clone();
st.tabs[st.active_tab].forward.push(cur);
st.navigate(p, false);
}
}
1 => {
if let Some(n) = st.tabs[st.active_tab].forward.pop() {
let cur = st.cur_dir().clone();
st.tabs[st.active_tab].history.push(cur);
st.navigate(n, false);
}
}
2 => {
if let Some(par) = st.cur_dir().parent().map(|p| p.to_path_buf()) { st.navigate(par, true); }
}
3 => { st.places = scan_places_and_drives(); st.reload(); }
_ => {}
}
unsafe { wl_request_redraw(); }
return;
}
let wf = st.w as f64;
let search_x = wf - 222.0;
let addr_x = 152.0;
let addr_w = (search_x - addr_x - 8.0).max(160.0);
if x >= addr_x && x <= addr_x + addr_w && y >= 45.0 && y <= 75.0 {
if let Some(ci) = st.hover_crumb {
let crumbs = st.breadcrumbs();
if let Some((_, target_p)) = crumbs.get(ci).cloned() { st.navigate(target_p, true); }
} else {
st.input_mode = InputMode::AddressPath;
st.input_buf = st.cur_dir().display().to_string();
}
unsafe { wl_request_redraw(); }
return;
}
if x >= search_x && x <= search_x + 210.0 && y >= 45.0 && y <= 75.0 {
st.input_mode = InputMode::Filter;
st.input_buf.clear();
unsafe { wl_request_redraw(); }
return;
}
if let Some(ci) = st.hover_cmd {
let cur_sel = st.selected.iter().next().copied();
let t = CtxTarget::MainItem(cur_sel);
match ci {
0 => st.execute_action("New Folder", t),
1 => st.execute_action("Cut", t),
2 => st.execute_action("Copy", t),
3 => st.execute_action("Paste", t),
4 => st.execute_action("Rename (F2)", t),
5 => st.execute_action("Move to Trash", t),
6 => st.execute_action("Open in Terminal", t),
7 => { st.grid_mode = !st.grid_mode; st.scroll_y = 0.0; }
8 => st.show_preview = !st.show_preview,
9 => st.show_settings = !st.show_settings,
_ => {}
}
unsafe { wl_request_redraw(); }
return;
}
if let Some(pi) = st.hover_place {
st.open_place(pi, false);
unsafe { wl_request_redraw(); }
return;
}
}
let (mx, my, mw, mh) = st.main_rect();
if x >= mx && x <= mx + mw && y >= my && y <= my + mh {
if button == BTN_LEFT && !st.grid_mode && y <= my + 28.0 {
let new_col = if x >= mx + mw - 105.0 { 2 } else if x >= mx + mw - 230.0 && mw > 380.0 { 1 } else { 0 };
if st.sort_col == new_col { st.sort_asc = !st.sort_asc; } else { st.sort_col = new_col; st.sort_asc = true; }
st.reload();
unsafe { wl_request_redraw(); }
return;
}
if button == BTN_RIGHT {
if let Some(hi) = st.hover_item {
if !st.selected.contains(&hi) { st.selected.clear(); st.selected.insert(hi); }
} else {
st.selected.clear();
}
st.ctx_menu = Some((x, y, CtxTarget::MainItem(st.hover_item)));
st.hover_ctx = None;
unsafe { wl_request_redraw(); }
return;
}
if button == BTN_LEFT {
let ctrl = (st.mods & 1) != 0;
let shift = (st.mods & 2) != 0;
if let Some(hi) = st.hover_item {
let now = Instant::now();
let is_dbl = !ctrl && !shift && st.last_click_idx == Some(hi)
&& st.last_click_time.map(|t| now.duration_since(t).as_millis() < 420).unwrap_or(false);
st.last_click_idx = Some(hi);
st.last_click_time = Some(now);
if ctrl {
if st.selected.contains(&hi) { st.selected.remove(&hi); } else { st.selected.insert(hi); }
st.anchor_idx = Some(hi);
} else if shift {
if let Some(anc) = st.anchor_idx {
let pos_a = st.filtered_indices.iter().position(|&v| v == anc);
let pos_b = st.filtered_indices.iter().position(|&v| v == hi);
if let (Some(pa), Some(pb)) = (pos_a, pos_b) {
st.selected.clear();
let (lo, hi_p) = if pa <= pb { (pa, pb) } else { (pb, pa) };
for &idx in &st.filtered_indices[lo..=hi_p] { st.selected.insert(idx); }
}
} else {
st.selected.clear();
st.selected.insert(hi);
st.anchor_idx = Some(hi);
}
} else {
if !st.selected.contains(&hi) { st.selected.clear(); st.selected.insert(hi); }
st.anchor_idx = Some(hi);
st.drag_pending_item = Some(hi);
st.drag_start = (x, y);
st.drag_cur = (x, y);
}
if is_dbl {
st.drag_pending_item = None;
st.selected.clear();
st.selected.insert(hi);
st.execute_action("Open", CtxTarget::MainItem(Some(hi)));
}
} else {
if !ctrl && !shift { st.selected.clear(); }
st.dragging = true;
st.drag_start = (x, y);
st.drag_cur = (x, y);
}
unsafe { wl_request_redraw(); }
}
}
}
});
}
#[no_mangle]
pub extern "C" fn rs_on_scroll(dy: f64) {
STATE.with(|cell| {
if let Some(ref mut st) = *cell.borrow_mut() {
st.scroll_y = (st.scroll_y + dy * 2.8).clamp(0.0, st.max_scroll);
unsafe { wl_request_redraw(); }
}
});
}
#[no_mangle]
pub extern "C" fn rs_on_key(keysym: u32, utf32: u32, mods: u32) {
let ctrl = (mods & 1) != 0;
STATE.with(|cell| {
if let Some(ref mut st) = *cell.borrow_mut() {
st.mods = mods;
if st.input_mode != InputMode::None {
if st.input_mode == InputMode::Rename {
let mut chars: Vec<char> = st.input_buf.chars().collect();
match keysym {
0xff1b => {
st.input_mode = InputMode::None;
st.input_buf.clear();
st.rename_idx = None;
st.rename_sel_all = false;
}
0xff0d => {
st.commit_rename();
}
0xff51 => {
if st.rename_sel_all {
st.rename_sel_all = false;
st.rename_cursor = 0;
} else if st.rename_cursor > 0 {
st.rename_cursor -= 1;
}
}
0xff53 => {
if st.rename_sel_all {
st.rename_sel_all = false;
st.rename_cursor = chars.len();
} else if st.rename_cursor < chars.len() {
st.rename_cursor += 1;
}
}
0xff50 => { st.rename_sel_all = false; st.rename_cursor = 0; }
0xff57 => { st.rename_sel_all = false; st.rename_cursor = chars.len(); }
0xff08 => {
if st.rename_sel_all {
chars.clear();
st.rename_cursor = 0;
st.rename_sel_all = false;
} else if st.rename_cursor > 0 && st.rename_cursor <= chars.len() {
chars.remove(st.rename_cursor - 1);
st.rename_cursor -= 1;
}
st.input_buf = chars.into_iter().collect();
}
0xffff => {
if st.rename_sel_all {
chars.clear();
st.rename_cursor = 0;
st.rename_sel_all = false;
} else if st.rename_cursor < chars.len() {
chars.remove(st.rename_cursor);
}
st.input_buf = chars.into_iter().collect();
}
0x0061 | 0x0041 if ctrl => {
st.rename_sel_all = true;
st.rename_cursor = chars.len();
}
_ => {
if !ctrl && utf32 >= 0x20 {
if let Some(ch) = char::from_u32(utf32) {
if ch != '/' {
if st.rename_sel_all {
chars.clear();
st.rename_cursor = 0;
st.rename_sel_all = false;
}
let pos = st.rename_cursor.min(chars.len());
chars.insert(pos, ch);
st.rename_cursor = pos + 1;
st.input_buf = chars.into_iter().collect();
}
}
}
}
}
unsafe { wl_request_redraw(); }
return;
}
match keysym {
0xff1b => { st.input_mode = InputMode::None; st.input_buf.clear(); st.apply_filter(); }
0xff08 => { st.input_buf.pop(); if st.input_mode == InputMode::Filter { st.apply_filter(); } }
0xff0d => {
let mode = st.input_mode;
let val = st.input_buf.trim().to_string();
st.input_mode = InputMode::None;
st.input_buf.clear();
if mode == InputMode::AddressPath && !val.is_empty() {
let expanded = if let Some(rest) = val.strip_prefix("~/") {
PathBuf::from(env::var("HOME").unwrap_or_default()).join(rest)
} else if val == "~" {
PathBuf::from(env::var("HOME").unwrap_or_default())
} else {
PathBuf::from(&val)
};
if expanded.is_dir() { st.navigate(expanded, true); } else { st.status_note = format!("Path not found: {}", val); }
} else if mode == InputMode::NewFolder && !val.is_empty() {
let _ = fs::create_dir_all(st.cur_dir().join(&val));
st.reload();
st.status_note = format!("Created folder: {}", val);
}
}
_ => {
if !ctrl && utf32 >= 0x20 {
if let Some(ch) = char::from_u32(utf32) {
st.input_buf.push(ch);
if st.input_mode == InputMode::Filter { st.apply_filter(); }
}
}
}
}
unsafe { wl_request_redraw(); }
return;
}
let cur_sel = st.selected.iter().next().copied();
let t = CtxTarget::MainItem(cur_sel);
if ctrl {
match keysym {
0x0066 | 0x0046 => { st.input_mode = InputMode::Filter; st.input_buf.clear(); }
0x006c | 0x004c => { st.input_mode = InputMode::AddressPath; st.input_buf = st.cur_dir().display().to_string(); }
0x0068 | 0x0048 => { st.show_hidden = !st.show_hidden; st.reload(); }
0x0070 | 0x0050 => { st.show_preview = !st.show_preview; }
0x0063 | 0x0043 => st.execute_action("Copy", t),
0x0078 | 0x0058 => st.execute_action("Cut", t),
0x0076 | 0x0056 => st.execute_action("Paste", t),
0x0074 | 0x0054 => {
if st.tabs.len() < 5 {
let cur = st.cur_dir().clone();
st.tabs.push(FolderTab { dir: cur, history: Vec::new(), forward: Vec::new() });
st.active_tab = st.tabs.len() - 1;
st.reload();
}
}
0x0077 | 0x0057 => {
if st.tabs.len() > 1 {
st.tabs.remove(st.active_tab);
if st.active_tab >= st.tabs.len() { st.active_tab = st.tabs.len() - 1; }
st.reload();
}
}
0x0061 | 0x0041 => { st.selected = st.filtered_indices.iter().copied().collect(); }
0x0071 | 0x0051 => unsafe { wl_request_close(); },
_ => {}
}
} else {
match keysym {
0xff1b => { st.show_settings = false; st.ctx_menu = None; st.selected.clear(); }
0xff0d => st.execute_action("Open", t),
0xffbf => st.execute_action("Rename (F2)", t),
0xffc1 => st.execute_action("Open in Terminal", t),
0xffc2 => { st.places = scan_places_and_drives(); st.reload(); }
0xffff => st.execute_action("Move to Trash", t),
0xff08 => if let Some(par) = st.cur_dir().parent().map(|p| p.to_path_buf()) { st.navigate(par, true); },
_ => {}
}
}
unsafe { wl_request_redraw(); }
}
});
}
fn main() {
let start_dir = env::args()
.nth(1)
.map(PathBuf::from)
.filter(|p| p.is_dir())
.unwrap_or_else(|| PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/".into())));
STATE.with(|cell| {
*cell.borrow_mut() = Some(AppState::new(start_dir));
});
unsafe {
wl_run_app(1080, 670);
}
}
