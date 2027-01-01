mod file_ops;
mod glass;

use cairo::{Context, Format, ImageSurface};
use glass::{
    draw_rrect, draw_win11_cmd_icon, draw_win11_file, draw_win11_folder,
    draw_win11_place_icon, UiThemeConfig, FOLDER_PALETTES,
};
use std::{
    cell::RefCell, collections::HashSet, env, fs,
    path::{Path, PathBuf}, process::{Command, Stdio}, time::{Instant, SystemTime},
};

extern "C" {
    fn wl_run_app(init_w: i32, init_h: i32) -> i32;
    fn wl_request_redraw();
    fn wl_start_external_drag(uri_list: *const std::os::raw::c_char) -> i32;
    fn wl_request_close();
    fn malloc_trim(pad: usize) -> i32;
}

#[derive(Clone, Debug)]
struct FileItem { name: String, path: PathBuf, is_dir: bool, size: u64 }

#[derive(Clone, Debug)]
struct PlaceItem { label: String, sub_badge: String, path: Option<PathBuf>, dev_path: Option<String>, is_drive: bool, is_usb: bool }

#[derive(Clone, Debug)]
struct FolderTab { dir: PathBuf, history: Vec<PathBuf>, forward: Vec<PathBuf> }

#[derive(Clone, Copy, PartialEq)]
enum InputMode { None, Filter, NewFolder, Rename, AddressPath, PickerFilename, ArchivePassword, RootPassword, OpenWithCmd }

#[derive(Clone, Copy)]
enum CtxTarget { MainItem(Option<usize>), SidebarPlace(usize) }

#[derive(Clone, Debug)]
struct ChooserConfig {
    active: bool, save_mode: bool, multiple: bool, directory: bool,
    out_file: Option<PathBuf>, filename_buf: String, 
}

#[allow(dead_code)]
struct AppState {
    this_pc_view: bool, quick_access_view: bool, sidebar_mode: usize, modal_alert: Option<(String, String)>, pending_sudo_cmd: Option<String>, open_with_path: Option<PathBuf>, open_with_apps: Vec<(String, String, String)>, cached_desktop_apps: Vec<(String, String, String, String)>, open_with_scroll: usize, open_with_default: bool, trash_count: usize, undo_stack: Vec<Vec<file_ops::OpEntry>>, redo_stack: Vec<Vec<file_ops::OpEntry>>, drag_press_time: Option<Instant>, zoom: f64, show_thumbs: bool, thumbs: std::collections::HashMap<PathBuf, Option<ImageSurface>>, thumb_dir: PathBuf, thumb_busy: bool, button_fade: [f64; 10], tile_fade: std::collections::HashMap<usize, f64>, typed: String, typed_at: Option<Instant>, scroll_left: f64,
    hover_tab_close: Option<usize>, drag_rects_cache: Vec<(usize, f64, f64, f64, f64)>,
    installed_terms: Vec<String>, show_term_menu: bool, hover_term: Option<usize>,
    w: i32, h: i32, sys_font: String, theme: UiThemeConfig, show_preview: bool, show_settings: bool, dragging_opacity: bool, dragging_scrollbar: bool,
    show_properties: bool, type_filter: usize, chooser: ChooserConfig, tabs: Vec<FolderTab>, active_tab: usize,
    places: Vec<PlaceItem>, items: Vec<FileItem>, filtered_indices: Vec<usize>, selected: HashSet<usize>,
    clipboard: Option<(Vec<PathBuf>, bool)>, show_hidden: bool, grid_mode: bool,
    scroll_y: f64, max_scroll: f64, status_note: String, ptr_x: f64, ptr_y: f64,
    hover_item: Option<usize>, hover_place: Option<usize>, hover_nav: Option<usize>,
    hover_cmd: Option<usize>, hover_tab: Option<usize>, hover_dot: Option<usize>,
    dragging: bool, drag_moving: bool, drag_pending_item: Option<usize>,
    last_frame: Instant, dt: f64, drag_start: (f64, f64), drag_cur: (f64, f64), drag_vis: (f64, f64),
    drop_target_item: Option<usize>, drop_target_place: Option<usize>, drop_target_tab: Option<usize>,
    mods: u32, anchor_idx: Option<usize>, sort_col: usize, sort_asc: bool,
    ctx_menu: Option<(f64, f64, CtxTarget)>, hover_ctx: Option<usize>,
    input_mode: InputMode, input_buf: String, rename_idx: Option<usize>, rename_cursor: usize, rename_sel_all: bool,
    last_click_time: Option<Instant>, last_click_idx: Option<usize>, thumb_cache: Option<(PathBuf, ImageSurface)>, last_dev_sig: String,
}


static DIR_SIZES: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<PathBuf, u64>>> = std::sync::OnceLock::new();
static DIR_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn dir_size_map() -> &'static std::sync::Mutex<std::collections::HashMap<PathBuf, u64>> {
    DIR_SIZES.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn fast_folder_size(root: &Path, gen: u64) -> Option<u64> {
    let mut total: u64 = 0;
    let mut stack = vec![root.to_path_buf()];
    let mut seen: usize = 0;
    while let Some(dir) = stack.pop() {
        if DIR_GEN.load(Relaxed) != gen { return None; }
        let s = dir.to_string_lossy();
        if s == "/proc" || s == "/sys" || s == "/dev" || s == "/run" { continue; }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for ent in rd.flatten() {
            seen += 1;
            if seen > 120_000 { return Some(total); }
            if seen & 2047 == 0 && DIR_GEN.load(Relaxed) != gen { return None; }
            let Ok(ft) = ent.file_type() else { continue };
            if ft.is_symlink() { continue; }
            if ft.is_dir() {
                stack.push(ent.path());
            } else if let Ok(meta) = ent.metadata() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    Some(total)
}

thread_local! { static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) }; }

fn is_archive_name(name: &str) -> bool {
    let low = name.to_lowercase();
    [".zip", ".7z", ".rar", ".tar", ".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.zst", ".tzst", ".tar.bz2", ".tbz2", ".gz", ".xz", ".zst", ".bz2", ".iso"]
        .iter()
        .any(|ext| low.ends_with(ext))
}

fn extract_archive_file(archive: &Path, dest_dir: &Path, password: Option<&str>) -> Result<(), String> {
    let low = archive.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
    let pw = password.unwrap_or("");
    let _ = fs::create_dir_all(dest_dir);

    // Prefer 7z / 7zz for universal support (zip, 7z, rar, tar, iso, password-protected)
    for bin7 in ["7z", "7zz", "7za"] {
        let mut cmd = Command::new(bin7);
        cmd.arg("x").arg("-y").arg(format!("-o{}", dest_dir.display()));
        if !pw.is_empty() {
            cmd.arg(format!("-p{}", pw));
        } else {
            cmd.arg("-p");
        }
        cmd.arg(archive).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        if let Ok(out) = cmd.output() {
            if out.status.success() { return Ok(()); }
            let err = String::from_utf8_lossy(&out.stderr);
            if err.to_lowercase().contains("wrong password") || err.to_lowercase().contains("encrypted") {
                return Err("Wrong or missing password".into());
            }
        }
    }

    if low.ends_with(".zip") {
        let mut cmd = Command::new("unzip");
        cmd.arg("-o");
        if !pw.is_empty() { cmd.arg("-P").arg(pw); }
        cmd.arg(archive).arg("-d").arg(dest_dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        if cmd.status().map(|s| s.success()).unwrap_or(false) { return Ok(()); }
    }

    if low.contains(".tar") || low.ends_with(".tgz") || low.ends_with(".txz") || low.ends_with(".tzst") || low.ends_with(".tbz2") {
        if Command::new("tar").arg("-xf").arg(archive).arg("-C").arg(dest_dir).status().map(|s| s.success()).unwrap_or(false) {
            return Ok(());
        }
    }
    Err("Install '7zip' or 'unzip' to extract this archive".into())
}

fn detect_system_font() -> String {
    for pat in ["sans-serif:weight=light", "sans-serif:light", "sans-serif"] {
        if let Ok(out) = Command::new("fc-match").args(["-f", "%{family}", pat]).output() {
            let fam = String::from_utf8_lossy(&out.stdout);
            let first = fam.split(',').next().unwrap_or("").trim();
            if !first.is_empty() { return first.to_string(); }
        }
    }
    "Sans".to_string()
}

fn detect_installed_terminals() -> Vec<String> {
    let candidates = ["foot", "kitty", "alacritty", "wezterm", "ghostty", "konsole", "gnome-terminal", "xfce4-terminal", "tilix", "terminator", "urxvt", "xterm"];
    let path_env = env::var("PATH").unwrap_or_default();
    let mut found = Vec::new();
    for t in candidates {
        if path_env.split(':').any(|dir| Path::new(dir).join(t).is_file()) { found.push(t.to_string()); }
    }
    if found.is_empty() { found.push("xterm".into()); }
    found
}

fn spawn_terminal_in(dir: &Path, preferred: &str, installed: &[String]) {
    let term = if !preferred.is_empty() && installed.iter().any(|x| x == preferred) { preferred } else { installed.first().map(|s| s.as_str()).unwrap_or("foot") };
    let mut cmd = Command::new(term);
    if term == "wezterm" { cmd.args(["start", "--cwd"]).arg(dir); }
    else if term == "gnome-terminal" { cmd.arg("--working-directory").arg(dir); }
    else { cmd.current_dir(dir); }
    let _ = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn drive_usage_ratio(path: &Path) -> Option<f64> {
    let out = Command::new("df").args(["-P", "-k"]).arg(path).output().ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    let line = txt.lines().nth(1)?;
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() < 5 { return None; }
    let pct = cols[4].trim_end_matches('%').parse::<f64>().ok()?;
    Some((pct / 100.0).clamp(0.0, 1.0))
}

fn encode_file_uri(p: &Path) -> String {
    let s = p.to_string_lossy();
    let mut out = String::from("file://");
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            x => out.push_str(&format!("%{:02X}", x)),
        }
    }
    out
}

fn decode_file_uri(uri: &str) -> Option<PathBuf> {
    let raw = uri.trim().strip_prefix("file://")?;
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) { out.push(v); i += 3; continue; }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let p = PathBuf::from(String::from_utf8_lossy(&out).to_string());
    if p.exists() { Some(p) } else { None }
}

fn export_clipboard_files(paths: &[PathBuf], cut: bool) {
    let uris: Vec<String> = paths.iter().map(|p| encode_file_uri(p)).collect();
    let uri_list = uris.join("\r\n") + "\r\n";
    let gnome_payload = format!("{}\n{}", if cut { "cut" } else { "copy" }, uris.join("\n"));
    let plain_paths: String = paths.iter().map(|p| {
        let s = p.display().to_string();
        if s.contains(' ') || s.contains('\'') || s.contains('"') || s.contains('(') || s.contains(')') {
            format!("'{}'", s.replace('\'', "'\\''"))
        } else {
            s
        }
    }).collect::<Vec<_>>().join(" ");

    if let (Ok(c_uri), Ok(c_plain), Ok(c_gnome)) = (
        std::ffi::CString::new(uri_list),
        std::ffi::CString::new(plain_paths.clone()),
        std::ffi::CString::new(gnome_payload),
    ) {
        unsafe { wl_set_clipboard_files(c_uri.as_ptr(), c_plain.as_ptr(), c_gnome.as_ptr()); }
    }
}
fn import_clipboard_files() -> Option<(Vec<PathBuf>, bool)> {
    if let Ok(out) = Command::new("wl-paste").args(["--no-newline", "--type", "x-special/gnome-copied-files"]).output() {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            let mut lines = txt.lines();
            let cut = lines.next().map(|l| l.trim() == "cut").unwrap_or(false);
            let ps: Vec<PathBuf> = lines.filter_map(decode_file_uri).collect();
            if !ps.is_empty() { return Some((ps, cut)); }
        }
    }
    if let Ok(out) = Command::new("wl-paste").args(["--no-newline", "--type", "text/uri-list"]).output() {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            let ps: Vec<PathBuf> = txt.lines().filter(|l| !l.starts_with('#')).filter_map(decode_file_uri).collect();
            if !ps.is_empty() { return Some((ps, false)); }
        }
    }
    None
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
    if item.is_dir { return "File folder".to_string(); }
    match item.path.extension().and_then(|e| e.to_str()).map(|s| s.to_uppercase()) {
        Some(ext) if !ext.is_empty() => format!("{} File", ext),
        _ => "File".to_string(),
    }
}


fn trash_dirs() -> (PathBuf, PathBuf) {
    let home = env::var("HOME").unwrap_or_default();
    (PathBuf::from(format!("{}/.local/share/Trash/files", home)), PathBuf::from(format!("{}/.local/share/Trash/info", home)))
}

fn trash_item_count() -> usize { fs::read_dir(trash_dirs().0).map(|rd| rd.flatten().count()).unwrap_or(0) }


fn decode_percent(s: &str) -> std::ffi::OsString {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let hex = if b[i] == b'%' { s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) } else { None };
        match hex { Some(v) => { out.push(v); i += 3; } None => { out.push(b[i]); i += 1; } }
    }
    std::os::unix::ffi::OsStringExt::from_vec(out)
}

fn restore_from_trash(trashed: &Path) -> bool {
    let (_, ti) = trash_dirs();
    let fname = match trashed.file_name().and_then(|n| n.to_str()) { Some(n) => n, None => return false };
    let info_file = ti.join(format!("{}.trashinfo", fname));
    let mut orig = PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/".into())).join(fname);
    if let Ok(txt) = fs::read_to_string(&info_file) {
        for l in txt.lines() { if let Some(p) = l.strip_prefix("Path=") { let d = decode_percent(p); if !d.is_empty() { orig = PathBuf::from(d); } } }
    }
    if let Some(par) = orig.parent() { let _ = fs::create_dir_all(par); }
    let mut dest = orig.clone();
    if dest.exists() {
        let ts = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        dest = orig.with_file_name(format!("restored_{}_{}", ts, fname));
    }
    if fs::rename(trashed, &dest).is_ok() { let _ = fs::remove_file(info_file); return true; }
    false
}

fn delete_permanently_from_trash(trashed: &Path) -> bool {
    let (_, ti) = trash_dirs();
    if let Some(fname) = trashed.file_name().and_then(|n| n.to_str()) { let _ = fs::remove_file(ti.join(format!("{}.trashinfo", fname))); }
    if trashed.is_dir() { fs::remove_dir_all(trashed).is_ok() } else { fs::remove_file(trashed).is_ok() }
}

fn empty_recycle_bin() -> usize {
    let (tf, ti) = trash_dirs();
    let mut n = 0;
    if let Ok(rd) = fs::read_dir(&tf) { for e in rd.flatten() { if delete_permanently_from_trash(&e.path()) { n += 1; } } }
    if let Ok(rd) = fs::read_dir(&ti) { for e in rd.flatten() { let _ = fs::remove_file(e.path()); } }
    n
}

fn scan_places_and_drives(pinned: &[String], bookmarks: &[String]) -> Vec<PlaceItem> {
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
    ];
    for p_str in pinned {
        let pb = PathBuf::from(p_str);
        if pb.is_dir() { places.push(PlaceItem { label: pb.file_name().and_then(|n| n.to_str()).unwrap_or("Pinned").into(), sub_badge: "PIN".into(), path: Some(pb), dev_path: None, is_drive: false, is_usb: false }); }
    }
    for b_str in bookmarks {
        let pb = PathBuf::from(b_str);
        if pb.is_dir() { places.push(PlaceItem { label: pb.file_name().and_then(|n| n.to_str()).unwrap_or("Bookmark").into(), sub_badge: "BMK".into(), path: Some(pb), dev_path: None, is_drive: false, is_usb: false }); }
    }
    places.push(PlaceItem { label: "File System (/)".into(), sub_badge: "SYS".into(), path: Some(PathBuf::from("/")), dev_path: None, is_drive: true, is_usb: false });

    if let Ok(out) = Command::new("lsblk").args(["-P", "-o", "NAME,LABEL,FSTYPE,SIZE,MOUNTPOINT,RM,HOTPLUG,TYPE"]).output() {
        let txt = String::from_utf8_lossy(&out.stdout);
        let get_k = |line: &str, k: &str| -> String {
            let pat = format!("{}=\"", k);
            if let Some(i) = line.find(&pat) {
                let r = &line[i + pat.len()..];
                if let Some(e) = r.find('"') { return r[..e].to_string(); }
            }
            String::new()
        };
        for line in txt.lines() {
            let (name, label_raw, fstype, size, mnt, ptype) = (
                get_k(line, "NAME"), get_k(line, "LABEL"), get_k(line, "FSTYPE"),
                get_k(line, "SIZE"), get_k(line, "MOUNTPOINT"), get_k(line, "TYPE"),
            );
            let is_usb = get_k(line, "RM") == "1" || get_k(line, "HOTPLUG") == "1";
            if (ptype != "part" && ptype != "disk") || fstype.is_empty() || fstype == "swap" || fstype == "crypto_LUKS" { continue; }
            if mnt == "/" || mnt == "/home" || mnt == "/boot" || mnt == "/boot/efi" { continue; }
            let dev_node = format!("/dev/{}", name);
            if !Path::new(&dev_node).exists() { continue; }
            if !mnt.is_empty() && !Path::new(&mnt).exists() { continue; }
            let disp = if !label_raw.is_empty() { format!("{} ({})", label_raw, size) } else { format!("{} ({})", name.to_uppercase(), size) };
            places.push(PlaceItem { label: disp, sub_badge: fstype.to_uppercase(), path: if mnt.is_empty() { None } else { Some(PathBuf::from(mnt)) }, dev_path: Some(dev_node), is_drive: true, is_usb });
        }
    }
    places
}

fn mount_block_device(dev: &str) -> Option<PathBuf> {
    let out = Command::new("udisksctl").args(["mount", "-b", dev, "--no-user-interaction"]).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let idx = s.find(" at ")?;
    let p = s[idx + 4..].trim().trim_end_matches('.');
    if p.is_empty() { None } else { Some(PathBuf::from(p)) }
}

fn device_topology_sig() -> String {
    let blk = fs::read_dir("/sys/class/block").map(|rd| {
        let mut names: Vec<String> = rd.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
        names.sort();
        names.join(",")
    }).unwrap_or_default();
    let mnt_len = fs::read_to_string("/proc/mounts").map(|s| s.len()).unwrap_or(0);
    format!("{}:{}", blk, mnt_len)
}

fn unmount_block_device(dev: &str, mp: Option<&Path>, is_usb: bool) -> Result<String, String> {
    let mut unmounted = Command::new("udisksctl")
        .args(["unmount", "-b", dev, "--no-user-interaction"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if !unmounted {
        if let Some(p) = mp {
            unmounted = Command::new("umount").arg(p).status().map(|s| s.success()).unwrap_or(false);
        }
    }
    if !unmounted {
        unmounted = Command::new("umount").arg(dev).status().map(|s| s.success()).unwrap_or(false);
    }
    if !unmounted {
        return Err(format!("Cannot unmount {} (close open files first)", dev));
    }

    if is_usb {
        let parent_disk = dev.trim_end_matches(|c: char| c.is_ascii_digit());
        let target_disk = if parent_disk.ends_with('p') && parent_disk.contains("mmcblk") {
            parent_disk.trim_end_matches('p')
        } else if parent_disk != "/dev/" {
            parent_disk
        } else {
            dev
        };
        let _ = Command::new("udisksctl")
            .args(["power-off", "-b", target_disk, "--no-user-interaction"])
            .status();
        return Ok(format!("Safely ejected {} (ready to unplug)", dev));
    }
    Ok(format!("Unmounted {}", dev))
}

impl AppState {
    fn new(start_dir: PathBuf, chooser: ChooserConfig) -> Self {
        let mut st = Self {
            this_pc_view: false, quick_access_view: false, sidebar_mode: 0, modal_alert: None, pending_sudo_cmd: None, open_with_path: None, open_with_apps: Vec::new(), cached_desktop_apps: Vec::new(), open_with_scroll: 0, open_with_default: false, trash_count: trash_item_count(), undo_stack: Vec::new(), redo_stack: Vec::new(), drag_press_time: None, zoom: fs::read_to_string(zoom_file()).ok().and_then(|s| s.trim().parse::<f64>().ok()).unwrap_or(1.0).clamp(0.8, 2.6), show_thumbs: thumb_flag().exists(), thumbs: Default::default(), thumb_dir: PathBuf::new(), thumb_busy: false, button_fade: [0.0; 10], tile_fade: Default::default(), typed: String::new(), typed_at: None, scroll_left: 0.0,
            w: 1220, h: 760, sys_font: detect_system_font(), theme: UiThemeConfig::load(), show_preview: true, show_settings: false, dragging_opacity: false, dragging_scrollbar: false,
            show_properties: false, type_filter: 0, installed_terms: detect_installed_terminals(), show_term_menu: false, hover_term: None, chooser, tabs: vec![FolderTab { dir: start_dir, history: Vec::new(), forward: Vec::new() }], active_tab: 0,
            places: Vec::new(), items: Vec::new(), filtered_indices: Vec::new(), selected: HashSet::new(),
            clipboard: None, show_hidden: false, grid_mode: true, scroll_y: 0.0, max_scroll: 0.0, status_note: String::new(),
            ptr_x: 0.0, ptr_y: 0.0, hover_item: None, hover_place: None, hover_nav: None, hover_cmd: None,
            hover_tab: None, hover_tab_close: None, hover_dot: None, drag_rects_cache: Vec::new(), dragging: false, drag_moving: false,
            last_frame: Instant::now(), dt: 1.0 / 60.0, drag_pending_item: None, drag_start: (0.0, 0.0), drag_cur: (0.0, 0.0), drag_vis: (0.0, 0.0), drop_target_item: None,
            drop_target_place: None, drop_target_tab: None, mods: 0, anchor_idx: None, sort_col: 0, sort_asc: true,
            ctx_menu: None, hover_ctx: None, input_mode: InputMode::None, input_buf: String::new(),
            rename_idx: None, rename_cursor: 0, rename_sel_all: false, last_click_time: None, last_click_idx: None, thumb_cache: None, last_dev_sig: String::new(),
        };
        st.places = scan_places_and_drives(&st.theme.pinned_folders, &st.theme.bookmarks);
        st.last_dev_sig = device_topology_sig();
        st.reload(); st
    }

    fn cur_dir(&self) -> &PathBuf { &self.tabs[self.active_tab].dir }
    fn is_in_trash(&self) -> bool { self.cur_dir().starts_with(&trash_dirs().0) }
    fn folder_color_idx(&self, path: &Path) -> usize { self.theme.get_folder_color(path) }
    fn settings_rect(&self) -> (f64, f64, f64, f64) { ((self.w as f64 - 290.0).max(12.0), 123.0, 276.0, 454.0) }

    fn chooser_cancel(&self) {
        if let Some(ref out_p) = self.chooser.out_file { let _ = fs::write(out_p, ""); }
        unsafe { wl_request_close(); }
    }

    fn chooser_confirm(&mut self) {
        let mut chosen: Vec<PathBuf> = Vec::new();
        if self.chooser.save_mode {
            let fname = self.chooser.filename_buf.trim();
            if fname.is_empty() { self.status_note = "Enter a file name first".into(); return; }
            let p = PathBuf::from(fname);
            chosen.push(if p.is_absolute() { p } else { self.cur_dir().join(fname) });
        } else if self.chooser.directory {
            for &idx in &self.filtered_indices {
                if self.selected.contains(&idx) { if let Some(it) = self.items.get(idx) { if it.is_dir { chosen.push(it.path.clone()); if !self.chooser.multiple { break; } } } }
            }
            if chosen.is_empty() { chosen.push(self.cur_dir().clone()); }
        } else {
            for &idx in &self.filtered_indices {
                if self.selected.contains(&idx) { if let Some(it) = self.items.get(idx) { if !it.is_dir { chosen.push(it.path.clone()); if !self.chooser.multiple { break; } } } }
            }
            if chosen.is_empty() && !self.chooser.filename_buf.trim().is_empty() {
                let cand = self.cur_dir().join(self.chooser.filename_buf.trim());
                if cand.exists() && !cand.is_dir() { chosen.push(cand); }
            }
            if chosen.is_empty() {
                if self.selected.len() == 1 {
                    if let Some(&idx) = self.selected.iter().next() {
                        if let Some(it) = self.items.get(idx).cloned() { if it.is_dir { self.navigate(it.path, true); return; } }
                    }
                }
                self.status_note = "Select a file to open".into(); return;
            }
        }
        let payload = chosen.iter().map(|p| p.display().to_string()).collect::<Vec<String>>().join("\n");
        if let Some(ref out_p) = self.chooser.out_file { let _ = fs::write(out_p, &payload); }
        else { println!("{}", payload); }
        unsafe { wl_request_close(); }
    }

    fn start_inline_rename(&mut self) {
        if self.is_in_trash() { return; }
        if let Some(&idx) = self.selected.iter().next() {
            if let Some(it) = self.items.get(idx).cloned() {
                self.input_mode = InputMode::Rename; self.input_buf = it.name.clone();
                self.rename_idx = Some(idx); self.rename_sel_all = true;
                self.rename_cursor = if !it.is_dir {
                    it.name.rfind('.').filter(|&d| d > 0).map(|d| it.name[..d].chars().count()).unwrap_or_else(|| it.name.chars().count())
                } else { it.name.chars().count() };
            }
        }
    }

    fn commit_rename(&mut self) {
        if let Some(idx) = self.rename_idx {
            let new_n = self.input_buf.trim().to_string();
            if let Some(it) = self.items.get(idx).cloned() {
                if !new_n.is_empty() && new_n != it.name {
                    match file_ops::safe_rename(&it.path, &new_n) {
                        Ok(op) => { self.undo_stack.push(vec![op]); self.redo_stack.clear(); self.reload(); }
                        Err(e) => self.status_note = e,
                    }
                }
            }
        }
        self.input_mode = InputMode::None;
        self.input_buf.clear();
        self.rename_idx = None;
        self.rename_sel_all = false;
    }

    fn reload(&mut self) {
        self.this_pc_view = false; self.quick_access_view = false;
        if self.input_mode == InputMode::AddressPath { self.input_mode = InputMode::None; self.input_buf.clear(); }
        self.thumb_cache = None;
        self.items.clear(); self.tile_fade.clear(); self.selected.clear(); self.scroll_y = 0.0; self.scroll_left = 0.0;
        let dir = self.cur_dir().clone();
        if let Ok(rd) = fs::read_dir(&dir) {
            let entries: Vec<_> = rd.flatten().collect();
            let fast_mode = entries.len() > 1200;
            for ent in entries {
                let name = ent.file_name().to_string_lossy().to_string();
                if !self.show_hidden && name.starts_with('.') { continue; }
                let path = ent.path();
                let ft = ent.file_type().ok();
                let (is_dir, size) = if fast_mode {
                    let d = ft.map(|t| if t.is_symlink() { path.is_dir() } else { t.is_dir() }).unwrap_or(false);
                    (d, 0)
                } else {
                    let meta = ent.metadata().ok();
                    (meta.as_ref().map(|m| m.is_dir()).unwrap_or(false), meta.as_ref().map(|m| m.len()).unwrap_or(0))
                };
                let final_size = if is_dir {
                    dir_size_map().lock().ok().and_then(|map| map.get(&path).copied()).unwrap_or(0)
                } else {
                    size
                };
                self.items.push(FileItem { name, path, is_dir, size: final_size });
            }
        }
        let gen = DIR_GEN.fetch_add(1, Relaxed) + 1;
        let missing_dirs: Vec<PathBuf> = self.items.iter()
            .filter(|it| it.is_dir && it.size == 0)
            .map(|it| it.path.clone())
            .collect();
        if !missing_dirs.is_empty() {
            std::thread::spawn(move || {
                for d in missing_dirs {
                    if DIR_GEN.load(Relaxed) != gen { break; }
                    if let Some(sz) = fast_folder_size(&d, gen) {
                        if let Ok(mut map) = dir_size_map().lock() { map.insert(d, sz); }
                        unsafe { wl_wake(); }
                    }
                }
            });
        }
        let (sc, asc) = (self.sort_col, self.sort_asc);
        self.items.sort_by(|a, b| {
            let d = b.is_dir.cmp(&a.is_dir);
            if d != std::cmp::Ordering::Equal { return d; }
            let o = match sc { 1 => file_type_label(a).to_lowercase().cmp(&file_type_label(b).to_lowercase()), 2 => a.size.cmp(&b.size), _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()) };
            if asc { o } else { o.reverse() }
        });
        self.apply_filter();
        self.trash_count = trash_item_count();
        self.drag_rects_cache = self.item_rects();
        unsafe { malloc_trim(0); }
    }

    fn apply_filter(&mut self) {
        let q = if self.input_mode == InputMode::Filter { self.input_buf.trim().to_lowercase() } else { String::new() };
        self.filtered_indices.clear();
        for (idx, it) in self.items.iter().enumerate() {
            if !q.is_empty() && !it.name.to_lowercase().contains(&q) { continue; }
            let ext = it.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_uppercase();
            let ok = match self.type_filter {
                1 => it.is_dir,
                2 => !it.is_dir && matches!(ext.as_str(), "PNG" | "JPG" | "JPEG" | "WEBP" | "GIF" | "SVG" | "BMP"),
                3 => !it.is_dir && matches!(ext.as_str(), "PDF" | "MD" | "TXT" | "DOC" | "DOCX" | "RS" | "PY" | "SH" | "TOML" | "JSON" | "KDL"),
                4 => !it.is_dir && matches!(ext.as_str(), "MP3" | "FLAC" | "OGG" | "WAV" | "M4A" | "MP4" | "MKV" | "WEBM" | "MOV"),
                _ => true,
            };
            if ok { self.filtered_indices.push(idx); }
        }
    }

    fn navigate(&mut self, target: PathBuf, push_hist: bool) {
        let dest = if target.exists() { target } else { let _ = fs::create_dir_all(&target); target };
        let tab = &mut self.tabs[self.active_tab];
        if push_hist && tab.dir != dest { tab.history.push(tab.dir.clone()); tab.forward.clear(); }
        tab.dir = dest;
        if self.input_mode == InputMode::Filter { self.input_mode = InputMode::None; self.input_buf.clear(); }
        self.status_note.clear(); self.reload();
    }

    fn open_place(&mut self, idx: usize, in_new_tab: bool) {
        if let Some(pl) = self.places.get(idx).cloned() {
            let target = pl.path.or_else(|| pl.dev_path.as_ref().and_then(|d| { let m = mount_block_device(d); self.places = scan_places_and_drives(&self.theme.pinned_folders, &self.theme.bookmarks); m }));
            if let Some(dest) = target {
                if in_new_tab && self.tabs.len() < 5 {
                    self.tabs.push(FolderTab { dir: dest, history: Vec::new(), forward: Vec::new() });
                    self.active_tab = self.tabs.len() - 1; self.reload();
                } else { self.navigate(dest, true); }
            } else { self.status_note = "Could not mount drive".into(); }
        }
    }

    fn breadcrumbs(&self) -> Vec<(String, PathBuf)> {
        let (mut out, mut acc) = (Vec::new(), PathBuf::new());
        for comp in self.cur_dir().components() {
            acc.push(comp);
            let s = comp.as_os_str().to_string_lossy().to_string();
            out.push((if s == "/" { "Root".into() } else { s }, acc.clone()));
        }
        if out.len() > 5 { out = out[out.len() - 5..].to_vec(); }
        out
    }

    fn nav_buttons(&self) -> [(f64, f64, f64, f64, &'static str); 4] {
        [(20.0, 56.0, 30.0, 30.0, "back"), (56.0, 56.0, 30.0, 30.0, "fwd"), (92.0, 56.0, 30.0, 30.0, "up"), (128.0, 56.0, 30.0, 30.0, "ref")]
    }

    fn cmd_buttons(&self) -> [(f64, f64, f64, f64, &'static str); 10] {
        let specs = [(28.0, "New Folder"), (28.0, "Cut"), (28.0, "Copy"), (28.0, "Paste"), (28.0, "Rename"), (28.0, "Trash"), (28.0, "Terminal"), (28.0, if self.grid_mode { "Details view" } else { "Icon view" }), (28.0, "Preview pane")];
        let mut x = 20.0;
        let mut out = [(0.0, 0.0, 0.0, 0.0, ""); 10];
        for (i, (w, lbl)) in specs.iter().enumerate() {
            out[i] = (x, 109.0, *w, 28.0, *lbl);
            x += *w + 6.0;
        }
        out[9] = ((self.w as f64 - 48.0).max(x + 12.0), 109.0, 28.0, 28.0, "Settings");
        out
    }

    fn sidebar_w(&self) -> f64 { if self.sidebar_mode == 1 { 58.0 } else { 224.0 } }
    fn main_rect(&self) -> (f64, f64, f64, f64) {
        let sb_x = 12.0 + self.sidebar_w() + 12.0;
        let prev_w = if self.show_preview && self.w >= 780 { 272.0 } else { 0.0 };
        let bot = if self.chooser.active { 102.0 } else { 60.0 };
        (sb_x, 156.0, (self.w as f64 - sb_x - 12.0 - prev_w).max(200.0), (self.h as f64 - 156.0 - bot).max(160.0))
    }

    fn preview_rect(&self) -> Option<(f64, f64, f64, f64)> {
        if !self.show_preview || self.w < 780 { return None; }
        let bot = if self.chooser.active { 102.0 } else { 60.0 };
        Some((self.w as f64 - 272.0, 156.0, 260.0, (self.h as f64 - 156.0 - bot).max(160.0)))
    }

    fn total_content_h(&self) -> f64 {
        let n = self.filtered_indices.len();
        if n == 0 { return 0.0; }
        let (_, _, mw, _) = self.main_rect();
        if self.grid_mode {
            let z = self.zoom;
            let (base_tw, th) = ((46.0 * z + 72.0).max(104.0).round(), (36.0 * z + 68.0).round());
            let cols = (((mw - 32.0).max(base_tw) + 10.0) / (base_tw + 10.0)).floor().max(1.0) as usize;
            let _tw = ((mw - 32.0 - (cols as f64 - 1.0) * 10.0) / (cols as f64)).floor().max(base_tw);
            let folders = self.filtered_indices.partition_point(|&i| self.items[i].is_dir);
            let both = folders > 0 && folders < n;
            if !both {
                14.0 + n.div_ceil(cols) as f64 * (th + 8.0) + 14.0
            } else {
                let files = n - folders;
                48.0 + (folders.div_ceil(cols) + files.div_ceil(cols)) as f64 * (th + 8.0) + 14.0
            }
        } else {
            36.0 + (n as f64) * 36.0 + 14.0
        }
    }

    fn item_rects(&self) -> Vec<(usize, f64, f64, f64, f64)> {
        let (mx, my, mw, mh) = self.main_rect();
        let n = self.filtered_indices.len();
        if n == 0 { return Vec::new(); }
        if self.grid_mode {
            let z = self.zoom;
            let (base_tw, th) = ((46.0 * z + 72.0).max(104.0).round(), (36.0 * z + 68.0).round());
            let cols = (((mw - 32.0).max(base_tw) + 10.0) / (base_tw + 10.0)).floor().max(1.0) as usize;
            let tw = ((mw - 32.0 - (cols as f64 - 1.0) * 10.0) / (cols as f64)).floor().max(base_tw);
            let folders = self.filtered_indices.partition_point(|&i| self.items[i].is_dir);
            let both = folders > 0 && folders < n;
            let mut out = Vec::with_capacity(64);
            let row_h = th + 8.0;
            let r_start = ((self.scroll_y - 60.0).max(0.0) / row_h).floor() as usize;
            let r_end = ((self.scroll_y + mh + 60.0) / row_h).ceil() as usize + 2;
            let vi_start = (r_start * cols).min(n);
            let vi_end = (r_end * cols).min(n);
            for vi in vi_start..vi_end {
                let idx = self.filtered_indices[vi];
                let (slot, extra) = if !both { (vi, 0.0) } else if vi < folders { (vi, 22.0) }
                    else { (vi - folders, 48.0 + folders.div_ceil(cols) as f64 * row_h) };
                out.push((idx, mx + 16.0 + (slot % cols) as f64 * (tw + 10.0), my + 14.0 + extra + (slot / cols) as f64 * row_h - self.scroll_y, tw, th));
            }
            out
        } else {
            let start = ((self.scroll_y - 40.0).max(0.0) / 36.0).floor() as usize;
            let end = (((self.scroll_y + mh + 40.0) / 36.0).ceil() as usize).min(n);
            let mut out = Vec::with_capacity(end.saturating_sub(start));
            for vi in start..end {
                let idx = self.filtered_indices[vi];
                out.push((idx, mx + 8.0, my + 36.0 + (vi as f64) * 36.0 - self.scroll_y, mw - 24.0, 34.0));
            }
            out
        }
    }

    fn ctx_items(&self) -> Vec<&'static str> {
        let in_trash = self.is_in_trash();
        match self.ctx_menu {
            Some((_, _, CtxTarget::SidebarPlace(pi))) => match self.places.get(pi) {
                Some(pl) if pl.label == "Recycle Bin" => vec!["Side: Open Recycle Bin", "Side: Open in New Tab", "Side: Empty Recycle Bin"],
                Some(pl) if pl.sub_badge == "PIN" => vec!["Side: Open Folder", "Side: Open in New Tab", "Side: Unpin from Quick Access", "Side: Cycle Folder Color", "Side: Open in Terminal"],
                Some(pl) if pl.sub_badge == "BMK" => vec!["Side: Open Folder", "Side: Open in New Tab", "Side: Remove Bookmark", "Side: Cycle Folder Color", "Side: Open in Terminal"],
                Some(pl) if pl.dev_path.is_some() && pl.path.is_some() => vec!["Side: Open Drive", "Side: Open in New Tab", "Side: Unmount / Safely Eject", "Side: Open in Terminal", "Side: Refresh Drives"],
                Some(pl) if pl.dev_path.is_some() => vec!["Side: Mount & Open Drive", "Side: Refresh Drives"],
                Some(_) => vec!["Side: Open Folder", "Side: Open in New Tab", "Side: Cycle Folder Color", "Side: Open in Terminal", "Side: Refresh Drives"],
                None => vec!["Side: Refresh Drives"],
            },
            Some((_, _, CtxTarget::MainItem(Some(idx)))) => {
                if in_trash { vec!["Restore Selected", "Delete Permanently", "Empty Recycle Bin"] }
                else if self.items.get(idx).map(|it| it.is_dir).unwrap_or(false) { vec!["Open", "Open in New Tab", "Bookmark Folder (Ctrl+D)", "Pin to Quick Access", "Cycle Folder Color", "Compress to .zip", "Copy", "Cut", "Paste", "Undo (Ctrl+Z)", "Redo (Ctrl+Y)", "Rename (F2)", "Copy Path", "Properties (Alt+Enter)", "Move to Trash"] }
                else {
                    let is_arc = self.items.get(idx).map(|it| is_archive_name(&it.name)).unwrap_or(false);
                    if is_arc { vec!["Open", "Open With...", "Extract Here", "Extract to Subfolder", "Extract with Password...", "Compress to .zip", "Copy", "Cut", "Rename (F2)", "Copy Path", "Properties (Alt+Enter)", "Move to Trash"] }
                    else { vec!["Open", "Open With...", "Compress to .zip", "Copy", "Cut", "Rename (F2)", "Copy Path", "Properties (Alt+Enter)", "Move to Trash"] }
                }
            }
            _ => if in_trash { vec!["Restore All Items", "Empty Recycle Bin", "Refresh"] } else { vec!["Paste", "Undo (Ctrl+Z)", "Redo (Ctrl+Y)", "New Folder", if self.show_thumbs { "Hide Thumbnails (Ctrl+T)" } else { "Show Thumbnails (Ctrl+T)" }, "Appearance Settings", if self.show_preview { "Hide Preview Pane" } else { "Show Preview Pane" }, if self.show_hidden { "Hide Hidden Items" } else { "Show Hidden Items" }, "Open in Terminal", "Properties (Alt+Enter)", "Refresh"] },
        }
    }

    fn execute_action(&mut self, action: &str, target: CtxTarget) {
        if let CtxTarget::SidebarPlace(pi) = target {
            match action {
                "Side: Open Drive" | "Side: Mount & Open Drive" | "Side: Open Folder" | "Side: Open Recycle Bin" => self.open_place(pi, false),
                "Side: Open in New Tab" => self.open_place(pi, true),
                "Side: Remove Bookmark" => if let Some(p) = self.places.get(pi).and_then(|pl| pl.path.clone()) { let k = UiThemeConfig::clean_key(&p); self.theme.bookmarks.retain(|x| x != &k); self.theme.save(); self.places = scan_places_and_drives(&self.theme.pinned_folders, &self.theme.bookmarks); self.status_note = "Bookmark removed".into(); },
                "Side: Unpin from Quick Access" => if let Some(p) = self.places.get(pi).and_then(|pl| pl.path.clone()) { let k = p.display().to_string(); self.theme.pinned_folders.retain(|x| x != &k); self.theme.save(); self.places = scan_places_and_drives(&self.theme.pinned_folders, &self.theme.bookmarks); self.status_note = "Unpinned".into(); },
                "Side: Unmount / Safely Eject" => if let Some(pl) = self.places.get(pi).cloned() { if let Some(ref dev) = pl.dev_path { if let Some(mp) = pl.path.as_ref() { if self.cur_dir().starts_with(mp) { self.navigate(PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/".into())), false); } } match unmount_block_device(dev, pl.path.as_deref(), pl.is_usb) { Ok(msg) => { self.places = scan_places_and_drives(&self.theme.pinned_folders, &self.theme.bookmarks); self.last_dev_sig = device_topology_sig(); self.status_note = msg; } Err(err) => { self.status_note = err; } } } },
                "Side: Cycle Folder Color" => if let Some(p) = self.places.get(pi).and_then(|pl| pl.path.clone()) { let nx = (self.theme.get_folder_color(&p) + 1) % 6; self.theme.set_folder_color(&p, nx); self.theme.save(); self.status_note = format!("Folder color: {}", FOLDER_PALETTES[nx].0); },
                "Side: Open in Terminal" => if let Some(ref p) = self.places.get(pi).and_then(|pl| pl.path.clone()) { spawn_terminal_in(p, &self.theme.preferred_term, &self.installed_terms); },
                "Side: Empty Recycle Bin" => { let c = empty_recycle_bin(); if self.is_in_trash() { self.reload(); } self.status_note = format!("Emptied Recycle Bin ({} deleted)", c); }
                "Side: Refresh Drives" => { self.places = scan_places_and_drives(&self.theme.pinned_folders, &self.theme.bookmarks); self.status_note = "Drives refreshed".into(); }
                _ => {}
            }
            return;
        }
        match action {
            "Properties (Alt+Enter)" => self.show_properties = true,
            "Open With..." => if let Some(it) = self.selected.iter().next().and_then(|&i| self.items.get(i).cloned()) {
                if self.cached_desktop_apps.is_empty() {
                    let mut all = Vec::new();
                    let home = env::var("HOME").unwrap_or_default();
                    for dir in [format!("{}/.local/share/applications", home), "/usr/share/applications".into(), "/usr/local/share/applications".into()] {
                        if let Ok(rd) = fs::read_dir(&dir) {
                            for ent in rd.flatten() {
                                let p = ent.path();
                                if p.extension().and_then(|e| e.to_str()) != Some("desktop") { continue; }
                                let did = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                                if let Ok(txt) = fs::read_to_string(&p) {
                                    let (mut name, mut exec, mut mime, mut nodisp) = (String::new(), String::new(), String::new(), false);
                                    for line in txt.lines() {
                                        let l = line.trim();
                                        if l == "NoDisplay=true" || l == "Hidden=true" { nodisp = true; }
                                        else if let Some(v) = l.strip_prefix("Name=") { if name.is_empty() { name = v.to_string(); } }
                                        else if let Some(v) = l.strip_prefix("Exec=") { if exec.is_empty() { exec = v.to_string(); } }
                                        else if let Some(v) = l.strip_prefix("MimeType=") { mime = v.to_lowercase(); }
                                    }
                                    if !nodisp && !name.is_empty() && !exec.is_empty() {
                                        let clean_exec = exec.replace("%U", "").replace("%u", "").replace("%F", "").replace("%f", "").replace("%i", "").replace("%c", "").replace("%k", "").trim().to_string();
                                        if !clean_exec.is_empty() && !all.iter().any(|(n, _, _, _): &(String, String, String, String)| n == &name) {
                                            all.push((name, clean_exec, did, mime));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    all.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
                    self.cached_desktop_apps = all;
                }
                let ext = it.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                let hint = match ext.as_str() {
                    "sh" | "py" | "rs" | "txt" | "md" | "json" | "toml" | "kdl" | "conf" | "log" => "text/",
                    "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => "image/",
                    "mp4" | "mkv" | "webm" | "mov" | "avi" => "video/",
                    "mp3" | "flac" | "ogg" | "wav" | "m4a" => "audio/",
                    "pdf" => "application/pdf",
                    "zip" | "tar" | "gz" | "xz" | "7z" | "rar" => "application/zip",
                    _ => "",
                };
                let mut apps: Vec<(String, String, String)> = self.cached_desktop_apps.iter()
                    .map(|(n, e, d, _)| (n.clone(), e.clone(), d.clone())).collect();
                if !hint.is_empty() {
                    apps.sort_by_key(|(n, _, _)| {
                        let m = self.cached_desktop_apps.iter().find(|x| &x.0 == n).map(|x| x.3.as_str()).unwrap_or("");
                        if m.contains(hint) { 0 } else { 1 }
                    });
                }
                self.open_with_apps = apps;
                self.open_with_scroll = 0;
                self.open_with_default = false;
                self.open_with_path = Some(it.path);
                self.input_mode = InputMode::OpenWithCmd;
                self.input_buf.clear();
            },
            "Appearance Settings" => self.show_settings = !self.show_settings,
            "Copy Path" => {
                let p_str = self.selected.iter().next().and_then(|&i| self.items.get(i)).map(|it| it.path.display().to_string()).unwrap_or_else(|| self.cur_dir().display().to_string());
                let _ = Command::new("wl-copy").arg(&p_str).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
                self.status_note = format!("Copied: {}", p_str);
            }
            "Bookmark Folder (Ctrl+D)" => if let Some(it) = self.selected.iter().next().and_then(|&i| self.items.get(i).cloned()) { if it.is_dir { let k = UiThemeConfig::clean_key(&it.path); if !self.theme.bookmarks.iter().any(|x| x == &k) { self.theme.bookmarks.push(k); self.theme.save(); self.places = scan_places_and_drives(&self.theme.pinned_folders, &self.theme.bookmarks); self.status_note = format!("Bookmarked '{}'", it.name); } } },
            "Pin to Quick Access" => if let Some(it) = self.selected.iter().next().and_then(|&i| self.items.get(i).cloned()) {
                if it.is_dir { let k = it.path.display().to_string(); if !self.theme.pinned_folders.iter().any(|x| x == &k) { self.theme.pinned_folders.push(k); self.theme.save(); self.places = scan_places_and_drives(&self.theme.pinned_folders, &self.theme.bookmarks); } }
            },
            "Compress to .zip" => {
                let names: Vec<String> = self.selected.iter().filter_map(|&i| self.items.get(i).map(|it| it.name.clone())).collect();
                if !names.is_empty() {
                    let zn = format!("{}.zip", if names.len() == 1 { names[0].clone() } else { "Archive".into() });
                    let mut cmd = Command::new("zip"); cmd.arg("-r").arg(&zn); for nm in &names { cmd.arg(nm); }
                    if cmd.current_dir(self.cur_dir()).status().map(|s| s.success()).unwrap_or(false) { self.reload(); self.status_note = format!("Created {}", zn); }
                }
            }
            "Extract Here" => if let Some(it) = self.selected.iter().next().and_then(|&i| self.items.get(i).cloned()) { let dest = self.cur_dir().clone(); self.start_extract(it.path, dest, None); },
            "Extract to Subfolder" => if let Some(it) = self.selected.iter().next().and_then(|&i| self.items.get(i).cloned()) { let dest = self.cur_dir().join(it.path.file_stem().and_then(|s| s.to_str()).unwrap_or("Extracted")); self.start_extract(it.path, dest, None); },
            "Extract with Password..." => {
                self.input_mode = InputMode::ArchivePassword;
                self.input_buf.clear();
                self.status_note = "Enter archive password and press Enter".into();
            },
            "Restore Selected" => { let ps: Vec<PathBuf> = self.selected.iter().filter_map(|&i| self.items.get(i).map(|it| it.path.clone())).collect(); for p in ps { restore_from_trash(&p); } self.reload(); }
            "Restore All Items" => { let ps: Vec<PathBuf> = self.items.iter().map(|it| it.path.clone()).collect(); for p in ps { restore_from_trash(&p); } self.reload(); }
            "Delete Permanently" => { let ps: Vec<PathBuf> = self.selected.iter().filter_map(|&i| self.items.get(i).map(|it| it.path.clone())).collect(); for p in ps { delete_permanently_from_trash(&p); } self.reload(); }
            "Empty Recycle Bin" => { empty_recycle_bin(); self.reload(); }
            "Open" => if let Some(it) = self.selected.iter().next().and_then(|&i| self.items.get(i).cloned()) {
                if it.is_dir { self.navigate(it.path, true); } else if self.chooser.active { self.chooser.filename_buf = it.name; self.chooser_confirm(); }
                else { let _ = Command::new("xdg-open").arg(&it.path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); }
            },
            "Open in New Tab" => if let Some(it) = self.selected.iter().next().and_then(|&i| self.items.get(i).cloned()) {
                if it.is_dir && self.tabs.len() < 5 { self.tabs.push(FolderTab { dir: it.path, history: Vec::new(), forward: Vec::new() }); self.active_tab = self.tabs.len() - 1; self.reload(); }
            },
            "Cycle Folder Color" => {
                let mut last_c = None;
                for &i in &self.selected {
                    if let Some(it) = self.items.get(i) {
                        if it.is_dir {
                            let nx = (self.theme.get_folder_color(&it.path) + 1) % 6;
                            self.theme.set_folder_color(&it.path, nx);
                            last_c = Some(FOLDER_PALETTES[nx].0);
                        }
                    }
                }
                if let Some(cname) = last_c {
                    self.theme.save();
                    self.status_note = format!("Folder color: {}", cname);
                }
            }
            "Show Preview Pane" | "Hide Preview Pane" => self.show_preview = !self.show_preview,
            "Copy" | "Cut" => { let cut = action == "Cut"; let ps: Vec<PathBuf> = self.selected.iter().filter_map(|&i| self.items.get(i).map(|it| it.path.clone())).collect(); if !ps.is_empty() { let c = ps.len(); export_clipboard_files(&ps, cut); self.clipboard = Some((ps, cut)); self.status_note = format!("{} {} item(s)", if cut { "Cut" } else { "Copied" }, c); } }
            "Undo (Ctrl+Z)" => self.perform_undo(),
            "Redo (Ctrl+Y)" => self.perform_redo(),
            "Paste" => if let Some((srcs, cut)) = self.clipboard.clone().or_else(|| if unsafe { wl_has_own_clipboard() } == 0 { import_clipboard_files() } else { None }) { let cur = self.cur_dir().clone(); self.start_job(srcs, cur, cut); },
            "Show Thumbnails (Ctrl+T)" | "Hide Thumbnails (Ctrl+T)" => self.toggle_thumbs(),
            "New Folder" => { self.input_mode = InputMode::NewFolder; self.input_buf = "New folder".into(); }
            "Rename (F2)" => self.start_inline_rename(),
            "Open in Terminal" => spawn_terminal_in(self.cur_dir(), &self.theme.preferred_term, &self.installed_terms),
            "Move to Trash" => {
                let ps: Vec<PathBuf> = self.selected.iter().filter_map(|&i| self.items.get(i).map(|it| it.path.clone())).collect();
                self.start_trash(ps);
            }
            "Show Hidden Items" | "Hide Hidden Items" => { self.show_hidden = !self.show_hidden; self.reload(); }
            "Refresh" => { self.places = scan_places_and_drives(&self.theme.pinned_folders, &self.theme.bookmarks); self.reload(); }
            _ => {}
        }
    }

    fn get_image_thumb(&mut self, path: &Path) -> Option<ImageSurface> {
        if let Some((ref cp, ref surf)) = self.thumb_cache { if cp == path { return Some(surf.clone()); } }
        let img = image::open(path).ok()?.to_rgba8();
        let (iw, ih) = (img.width() as f64, img.height() as f64);
        if iw < 1.0 || ih < 1.0 { return None; }
        let sc = (360.0 / iw).min(240.0 / ih).min(1.0);
        let (nw, nh) = ((iw * sc).round().max(1.0) as u32, (ih * sc).round().max(1.0) as u32);
        let res = image::imageops::thumbnail(&img, nw, nh);
        drop(img); unsafe { malloc_trim(0); }
        let mut surf = ImageSurface::create(Format::ARgb32, nw as i32, nh as i32).ok()?;
        let stride = surf.stride() as usize;
        if let Ok(mut data) = surf.data() {
            let raw = res.as_raw();
            for y in 0..nh as usize {
                for x in 0..nw as usize {
                    let (si, di) = ((y * nw as usize + x) * 4, y * stride + x * 4);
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
        let _ = cr.save(); cr.rectangle(px, py, pw, ph); cr.clip();
        cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72); cr.set_font_size(10.5); cr.move_to(px + 14.0, py + 22.0); let _ = cr.show_text("Preview");
        if self.selected.is_empty() {
            let nm = if self.cur_dir().ends_with(".local/share/Trash/files") { "Recycle Bin" } else { self.cur_dir().file_name().and_then(|n| n.to_str()).unwrap_or("Folder") };
            draw_win11_folder(cr, px + (pw - 64.0) * 0.5, py + 52.0, 64.0, 50.0, self.folder_color_idx(self.cur_dir()));
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.94); cr.set_font_size(12.0);
            let nw = cr.text_extents(nm).map(|e| e.x_advance()).unwrap_or(50.0);
            cr.move_to(px + ((pw - nw) * 0.5).max(12.0), py + 124.0); let _ = cr.show_text(nm);
            let _ = cr.restore(); return;
        }
        if self.selected.len() > 1 {
            draw_win11_folder(cr, px + (pw - 60.0) * 0.5, py + 54.0, 60.0, 46.0, 1);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.95); cr.set_font_size(12.0);
            let t = format!("{} items selected", self.selected.len());
            let tw = cr.text_extents(&t).map(|e| e.x_advance()).unwrap_or(60.0);
            cr.move_to(px + ((pw - tw) * 0.5).max(12.0), py + 122.0); let _ = cr.show_text(&t);
            let _ = cr.restore(); return;
        }
        if let Some(item) = self.selected.iter().next().and_then(|&i| self.items.get(i).cloned()) {
            let ext = item.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_uppercase();
            let is_img = matches!(ext.as_str(), "PNG" | "JPG" | "JPEG" | "WEBP" | "GIF" | "BMP");
            let mut bot_y = py + 118.0;
            if item.is_dir { draw_win11_folder(cr, px + (pw - 64.0) * 0.5, py + 44.0, 64.0, 50.0, self.folder_color_idx(&item.path)); }
            else if is_img {
                if let Some(th) = self.get_image_thumb(&item.path) {
                    let (tw, th_h) = (th.width() as f64, th.height() as f64);
                    let (tx, ty) = (px + (pw - tw) * 0.5, py + 34.0);
                    let s = ((pw - 24.0) / tw).min(220.0 / th_h); let _ = cr.save(); cr.translate(px + (pw - tw * s) * 0.5, ty); cr.scale(s, s); draw_rrect(cr, 0.0, 0.0, tw, th_h, 8.0 / s); cr.clip(); let _ = cr.set_source_surface(&th, 0.0, 0.0); let _ = cr.paint(); let _ = cr.restore(); let _ = tx; bot_y = ty + th_h * s + 20.0;
                } else { draw_win11_file(cr, px + (pw - 52.0) * 0.5, py + 38.0, 52.0, 60.0, &ext, acc); }
            } else { draw_win11_file(cr, px + (pw - 52.0) * 0.5, py + 38.0, 52.0, 60.0, &ext, acc); }
            let disp: String = if item.name.chars().count() > 24 { format!("{}...", item.name.chars().take(21).collect::<String>()) } else { item.name.clone() };
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.set_font_size(11.5);
            let nw = cr.text_extents(&disp).map(|e| e.x_advance()).unwrap_or(60.0);
            cr.move_to(px + ((pw - nw) * 0.5).max(10.0), bot_y); let _ = cr.show_text(&disp);
            let mut iy = bot_y + 28.0;
            for (k, v) in [("Type", file_type_label(&item)), ("Size", if item.is_dir { "Folder".into() } else { format_size(item.size) }), ("Modified", modified(&item.path))] {
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.58); cr.set_font_size(9.8); cr.move_to(px + 14.0, iy); let _ = cr.show_text(k);
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); cr.move_to(px + 68.0, iy); let _ = cr.show_text(&v); iy += 18.0;
            }
        }
        let _ = cr.restore();
    }

    fn check_hotplug_refresh(&mut self) {
        let sig = device_topology_sig();
        if sig != self.last_dev_sig {
            self.last_dev_sig = sig;
            self.places = scan_places_and_drives(&self.theme.pinned_folders, &self.theme.bookmarks);
            self.status_note = "Drives updated".into();
        }
    }

    fn render(&mut self, cr: &Context) {
        let now = Instant::now();
        self.dt = now.duration_since(self.last_frame).as_secs_f64().clamp(0.004, 0.05);
        self.last_frame = now;
        cr.set_antialias(cairo::Antialias::Fast);
        self.check_hotplug_refresh();
        if let Ok(map) = dir_size_map().try_lock() {
            for it in &mut self.items {
                if it.is_dir && it.size == 0 {
                    if let Some(&sz) = map.get(&it.path) { if sz > 0 { it.size = sz; } }
                }
            }
        }
        let ((bg, fg, acc), op, wf, hf) = (self.theme.colors(), self.theme.opacity, self.w as f64, self.h as f64);
        cr.set_operator(cairo::Operator::Source);
        let eff_op = if false { (op * 0.78).max(0.42) } else { op };
        cr.set_source_rgba(bg.0 * 0.88, bg.1 * 0.88, bg.2 * 0.90, eff_op); let _ = cr.paint();
        cr.set_operator(cairo::Operator::Over);
        if false {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.05);
            cr.rectangle(0.0, 38.0, wf, 1.0);
            cr.rectangle(0.0, 80.0, wf, 1.0);
            cr.rectangle(0.0, 122.0, wf, 1.0);
            cr.rectangle(236.0, 122.0, 1.0, (hf - 148.0).max(100.0));
            let _ = cr.fill();
            draw_rrect(cr, 1.0, 1.0, wf - 2.0, hf - 2.0, 10.0);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
            cr.set_line_width(1.2);
            let _ = cr.stroke();
        }
        cr.select_font_face(&self.sys_font, cairo::FontSlant::Normal, cairo::FontWeight::Normal);
        if let Ok(mut fopts) = cairo::FontOptions::new() {
            fopts.set_antialias(cairo::Antialias::Gray);
            fopts.set_hint_style(cairo::HintStyle::Full);
            fopts.set_hint_metrics(cairo::HintMetrics::On);
            cr.set_font_options(&fopts);
        }

        let base_a = op.clamp(0.30, 1.0);
        let card_a = (op * 0.92).clamp(0.28, 0.96);

        cr.set_operator(cairo::Operator::Source);
        cr.set_source_rgba(bg.0 * 0.86, bg.1 * 0.86, bg.2 * 0.90, base_a);
        let _ = cr.paint();
        cr.set_operator(cairo::Operator::Over);

        
        let g = 12.0;
        // Floating Top Header Card (Tab Bar + Address/Search Bar): exact 12px top/left/right outer margin
        draw_rrect(cr, g, g, wf - g * 2.0, 82.0, 12.0);
        cr.set_source_rgba(bg.0 * 1.08 + 0.015, bg.1 * 1.08 + 0.015, bg.2 * 1.12 + 0.02, card_a);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.09);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
        // Command Bar Card: 12px left/right margin, y=102..144 (exact 12px below Toolbar y=90)
        draw_rrect(cr, g, 102.0, wf - g * 2.0, 42.0, 12.0);
        cr.set_source_rgba(bg.0 * 1.08 + 0.015, bg.1 * 1.08 + 0.015, bg.2 * 1.12 + 0.02, card_a);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.09);
        cr.set_line_width(1.0);
        let _ = cr.stroke();

        // Three Floating Cards at y=156 (exact 12px below Command Bar y=144), ending at hf-48 (exact 12px above Status Pill)
        let bot_gap = if self.chooser.active { 102.0 } else { 60.0 };
        let card_h = (hf - 156.0 - bot_gap).max(100.0);
        draw_rrect(cr, g, 156.0, self.sidebar_w(), card_h, 12.0);
        cr.set_source_rgba(bg.0 * 1.04 + 0.01, bg.1 * 1.04 + 0.01, bg.2 * 1.08 + 0.015, card_a);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.09);
        cr.set_line_width(1.0);
        let _ = cr.stroke();

        if let Some((px, _, pw, _)) = self.preview_rect() {
            draw_rrect(cr, px, 156.0, pw, card_h, 12.0);
            cr.set_source_rgba(bg.0 * 1.04 + 0.01, bg.1 * 1.04 + 0.01, bg.2 * 1.08 + 0.015, card_a);
            let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.09);
            cr.set_line_width(1.0);
            let _ = cr.stroke();
        }

        // Bottom Status Pill: 12px left/right/bottom margin, 12px gap below Cards
        draw_rrect(cr, g, hf - 48.0, wf - g * 2.0, 36.0, 12.0);
        cr.set_source_rgba(bg.0 * 1.04 + 0.01, bg.1 * 1.04 + 0.01, bg.2 * 1.08 + 0.015, card_a);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.09);
        cr.set_line_width(1.0);
        let _ = cr.stroke();

        let mut tx = 20.0;
        for (i, tab) in self.tabs.iter().enumerate() {
            let is_act = i == self.active_tab || self.drop_target_tab == Some(i);
            let is_hov = self.hover_tab == Some(i);
            draw_rrect(cr, tx, 20.0, 176.0, 28.0, 8.0);
            if is_act {
                cr.set_source_rgba(acc.0, acc.1, acc.2, 0.18);
                let _ = cr.fill_preserve();
                cr.set_source_rgba(acc.0, acc.1, acc.2, 0.38);
                cr.set_line_width(1.0);
                let _ = cr.stroke();
            } else {
                cr.set_source_rgba(1.0, 1.0, 1.0, if is_hov { 0.08 } else { 0.035 });
                let _ = cr.fill();
            }
            draw_win11_folder(cr, tx + 10.0, 28.0, 14.0, 11.5, self.folder_color_idx(&tab.dir));
            let tn = if tab.dir.ends_with(".local/share/Trash/files") { "Recycle Bin" } else { tab.dir.file_name().and_then(|n| n.to_str()).unwrap_or("This PC") };
            cr.set_source_rgba(fg.0, fg.1, fg.2, if is_act { 0.98 } else { 0.76 }); cr.set_font_size(10.6);
            cr.move_to((tx + 30.0).round(), 37.5); let _ = cr.show_text(&tn.chars().take(13).collect::<String>());
            let (cx, cy) = (tx + 160.0, 34.0);
            if self.hover_tab_close == Some(i) {
                draw_rrect(cr, cx - 7.5, cy - 7.5, 15.0, 15.0, 5.0);
                cr.set_source_rgba(0.95, 0.32, 0.34, 0.35); let _ = cr.fill();
            }
            cr.set_source_rgba(fg.0, fg.1, fg.2, if self.hover_tab_close == Some(i) { 1.0 } else { 0.56 });
            cr.set_line_width(1.25); cr.new_sub_path();
            cr.move_to(cx - 3.2, cy - 3.2); cr.line_to(cx + 3.2, cy + 3.2);
            cr.move_to(cx + 3.2, cy - 3.2); cr.line_to(cx - 3.2, cy + 3.2);
            let _ = cr.stroke();
            tx += 182.0;
        }
        if self.tabs.len() < 5 {
            draw_rrect(cr, tx, 20.0, 28.0, 28.0, 8.0);
            cr.set_source_rgba(1.0, 1.0, 1.0, if self.hover_tab == Some(99) { 0.11 } else { 0.04 });
            let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.85); cr.set_line_width(1.4); cr.new_sub_path();
            cr.move_to(tx + 10.0, 34.0); cr.line_to(tx + 18.0, 34.0);
            cr.move_to(tx + 14.0, 30.0); cr.line_to(tx + 14.0, 38.0);
            let _ = cr.stroke();
        }
        // Box around the 3 window control buttons on the right (wf - 88.0 .. wf - 20.0, y = 20.0 .. 48.0)
        draw_rrect(cr, wf - 88.0, 20.0, 68.0, 28.0, 8.0);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.04); let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.08); cr.set_line_width(1.0); let _ = cr.stroke();
        for (di, &(dx, col)) in [(wf - 74.0, (0.16, 0.78, 0.32)), (wf - 54.0, (0.98, 0.74, 0.18)), (wf - 34.0, (0.96, 0.32, 0.30))].iter().enumerate() {
            if self.hover_dot == Some(di) {
                cr.new_sub_path(); cr.arc(dx, 34.0, 8.5, 0.0, std::f64::consts::TAU);
                cr.set_source_rgba(col.0, col.1, col.2, 0.22); let _ = cr.fill();
            }
            cr.new_sub_path(); cr.arc(dx, 34.0, 5.5, 0.0, std::f64::consts::TAU);
            cr.set_source_rgba(col.0, col.1, col.2, 0.96); let _ = cr.fill();
        }
        let can_back = !self.tabs[self.active_tab].history.is_empty();
        let can_fwd = !self.tabs[self.active_tab].forward.is_empty();
        let can_up = self.cur_dir().parent().is_some();
        for (i, &(bx, by, bw, bh, kind)) in self.nav_buttons().iter().enumerate() {
            let enabled = match kind { "back" => can_back, "fwd" => can_fwd, "up" => can_up, _ => true };
            let hov = enabled && self.hover_nav == Some(i);
            draw_rrect(cr, bx, by, bw, bh, 8.0);
            cr.set_source_rgba(1.0, 1.0, 1.0, if hov { 0.11 } else if enabled { 0.04 } else { 0.02 });
            let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, if hov { 0.16 } else { 0.06 });
            cr.set_line_width(1.0);
            let _ = cr.stroke();

            cr.set_source_rgba(fg.0, fg.1, fg.2, if !enabled { 0.30 } else if hov { 0.98 } else { 0.86 });
            cr.set_line_width(1.45);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_line_join(cairo::LineJoin::Round);
            let (cx, cy) = (bx + bw * 0.5, by + bh * 0.5);
            cr.new_sub_path();
            match kind {
                "back" => { cr.move_to(cx + 4.8, cy); cr.line_to(cx - 4.8, cy); cr.move_to(cx - 0.8, cy - 4.0); cr.line_to(cx - 4.8, cy); cr.line_to(cx - 0.8, cy + 4.0); }
                "fwd" => { cr.move_to(cx - 4.8, cy); cr.line_to(cx + 4.8, cy); cr.move_to(cx + 0.8, cy - 4.0); cr.line_to(cx + 4.8, cy); cr.line_to(cx + 0.8, cy + 4.0); }
                "up" => { cr.move_to(cx, cy + 4.8); cr.line_to(cx, cy - 4.8); cr.move_to(cx - 4.0, cy - 0.8); cr.line_to(cx, cy - 4.8); cr.line_to(cx + 4.0, cy - 0.8); }
                _ => {
                    let a_end = -0.55f64;
                    cr.arc(cx, cy, 5.0, 0.55, 2.0 * std::f64::consts::PI + a_end);
                    let ax = cx + 5.0 * a_end.cos();
                    let ay = cy + 5.0 * a_end.sin();
                    cr.move_to(ax - 3.4, ay - 0.2);
                    cr.line_to(ax, ay);
                    cr.line_to(ax - 0.2, ay - 3.4);
                }
            }
            let _ = cr.stroke();
        }

        let (search_w, search_x, addr_x) = (210.0, wf - 230.0, 166.0);
        let addr_w = (search_x - addr_x - 8.0).max(160.0);
        draw_rrect(cr, addr_x, 56.0, addr_w, 30.0, 8.0);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.24); let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.08); cr.set_line_width(1.0); let _ = cr.stroke();
        draw_win11_folder(cr, addr_x + 11.0, 65.0, 14.0, 11.5, self.folder_color_idx(self.cur_dir()));
        if self.input_mode == InputMode::NewFolder || self.input_mode == InputMode::AddressPath || self.input_mode == InputMode::ArchivePassword {
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98); cr.set_font_size(11.0);
            let p = match self.input_mode {
                InputMode::NewFolder => format!("New Folder: {}_", self.input_buf),
                InputMode::ArchivePassword => format!("Archive Password: {}_", "*".repeat(self.input_buf.chars().count())),
                _ => format!("Path: {}_", self.input_buf),
            };
            cr.move_to(addr_x + 31.0, 74.5); let _ = cr.show_text(&p);
        } else {
            let mut cx = addr_x + 30.0; cr.set_font_size(11.0);
            for (ci, (clbl, _)) in self.breadcrumbs().iter().enumerate() {
                let cw = cr.text_extents(clbl).map(|e| e.x_advance()).unwrap_or(30.0) + 12.0;
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); cr.move_to(cx + 6.0, 74.5); let _ = cr.show_text(clbl);
                cx += cw; if ci + 1 < self.breadcrumbs().len() { cr.move_to(cx + 1.0, 74.5); let _ = cr.show_text(">"); cx += 12.0; }
            }
        }

        let cur_key = UiThemeConfig::clean_key(self.cur_dir());
        let is_bmk = self.theme.bookmarks.iter().any(|x| x == &cur_key);
        let (star_cx, star_cy) = (addr_x + addr_w - 16.0, 71.0);
        cr.new_sub_path();
        cr.set_source_rgba(if is_bmk { 0.98 } else { fg.0 }, if is_bmk { 0.78 } else { fg.1 }, if is_bmk { 0.22 } else { fg.2 }, if is_bmk { 0.98 } else { 0.45 });
        for si in 0..10 {
            let sr = if si % 2 == 0 { 6.5 } else { 2.8 };
            let sa = (si as f64) * std::f64::consts::PI / 5.0 - 0.5 * std::f64::consts::PI;
            if si == 0 { cr.move_to(star_cx + sr * sa.cos(), star_cy + sr * sa.sin()); } else { cr.line_to(star_cx + sr * sa.cos(), star_cy + sr * sa.sin()); }
        }
        cr.close_path();
        if is_bmk { let _ = cr.fill(); } else { cr.set_line_width(1.2); let _ = cr.stroke(); }

        draw_rrect(cr, search_x, 56.0, search_w, 30.0, 8.0);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.24); let _ = cr.fill_preserve();
        cr.set_source_rgba(if self.input_mode == InputMode::Filter { acc.0 } else { 1.0 }, if self.input_mode == InputMode::Filter { acc.1 } else { 1.0 }, if self.input_mode == InputMode::Filter { acc.2 } else { 1.0 }, if self.input_mode == InputMode::Filter { 0.45 } else { 0.08 });
        cr.set_line_width(1.0); let _ = cr.stroke();
        cr.set_source_rgba(fg.0, fg.1, fg.2, 0.55); cr.set_line_width(1.3);
        cr.new_sub_path(); cr.arc(search_x + 15.0, 70.0, 4.5, 0.0, std::f64::consts::TAU);
        cr.move_to(search_x + 18.2, 73.2); cr.line_to(search_x + 21.5, 76.5); let _ = cr.stroke();
        cr.set_source_rgba(fg.0, fg.1, fg.2, if self.input_mode == InputMode::Filter { 0.96 } else { 0.60 }); cr.set_font_size(10.6);
        let stxt = if self.input_mode == InputMode::Filter { format!("{}|", self.input_buf) } else { "Search files".into() };
        cr.move_to(search_x + 28.0, 74.5); let _ = cr.show_text(&stxt);

        for (i, &(bx, by, bw, bh, lbl)) in self.cmd_buttons().iter().enumerate() {
            if bx + bw > wf - 6.0 { continue; }
            let is_act = (i == 8 && self.show_preview) || (i == 9 && self.show_settings);
            let goal = if i == 0 { 0.32 } else if is_act { 0.24 } else if self.hover_cmd == Some(i) { 0.14 } else { 0.0 };
            let level = ease(&mut self.button_fade[i], goal);
            if level > 0.0 {
                draw_rrect(cr, bx, by, bw, bh, 9.0);
                cr.set_source_rgba(acc.0, acc.1, acc.2, level); let _ = cr.fill();
            }
            draw_win11_cmd_icon(cr, i, bx + 6.5, by + 6.5, fg, acc);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.94); cr.set_font_size(10.4); cr.move_to(bx + 27.0, by + 18.0); if bw >= 40.0 { let _ = cr.show_text(lbl); }
        }



        let sb_w = self.sidebar_w();
        let icon_only = self.sidebar_mode == 1;
        let text_only = self.sidebar_mode == 2;
        let mut sy = 166.0;
        let (mut drew_quick, mut drew_bmk, mut drew_pc) = (false, false, false);
        for (i, pl) in self.places.iter().enumerate() {
            if !pl.is_drive && pl.sub_badge != "BMK" && !drew_quick {
                if !icon_only {
                    let q_hov = self.ptr_x >= 18.0 && self.ptr_x <= 12.0 + sb_w - 6.0 && self.ptr_y >= sy - 2.0 && self.ptr_y <= sy + 18.0;
                    cr.set_source_rgba(if self.quick_access_view { acc.0 } else { fg.0 }, if self.quick_access_view { acc.1 } else { fg.1 }, if self.quick_access_view { acc.2 } else { fg.2 }, if self.quick_access_view || q_hov { 0.96 } else { 0.54 });
                    cr.set_font_size(9.0);
                    cr.move_to(26.0, sy + 11.0);
                    let _ = cr.show_text("QUICK ACCESS");
                    sy += 26.0;
                }
                drew_quick = true;
            }
            if !pl.is_drive && pl.sub_badge == "BMK" && !drew_bmk {
                sy += if icon_only { 6.0 } else { 12.0 };
                if !icon_only {
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.46);
                    cr.set_font_size(9.0);
                    cr.move_to(26.0, sy + 11.0);
                    let _ = cr.show_text("BOOKMARKS");
                    sy += 22.0;
                }
                drew_bmk = true;
            }
            if pl.is_drive && !drew_pc {
                sy += if icon_only { 8.0 } else { 14.0 };
                if !icon_only {
                    let hdr_hov = self.ptr_x >= 18.0 && self.ptr_x <= 12.0 + sb_w - 6.0 && self.ptr_y >= sy - 2.0 && self.ptr_y <= sy + 18.0;
                    cr.set_source_rgba(if self.this_pc_view { acc.0 } else { fg.0 }, if self.this_pc_view { acc.1 } else { fg.1 }, if self.this_pc_view { acc.2 } else { fg.2 }, if self.this_pc_view || hdr_hov { 0.96 } else { 0.54 });
                    cr.set_font_size(9.0);
                    cr.move_to(26.0, sy + 11.0);
                    let _ = cr.show_text("THIS PC & DRIVES");
                    sy += 26.0;
                }
                drew_pc = true;
            }

            let row_h = 32.0;
            let is_cur = pl.path.as_ref().map(|p| p == self.cur_dir()).unwrap_or(false);
            let is_hov = self.hover_place == Some(i) || self.drop_target_place == Some(i);

            if is_cur || is_hov {
                draw_rrect(cr, 20.0, sy, 208.0, row_h, 8.0);
                cr.set_source_rgba(1.0, 1.0, 1.0, if is_cur { 0.10 } else { 0.05 });
                let _ = cr.fill_preserve();
                if is_cur {
                    cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
                    cr.set_line_width(1.0);
                    let _ = cr.stroke();
                } else {
                    cr.new_sub_path();
                }
            }

            let icon_y = sy + 8.0;
            if !text_only {
                let ix_pos = if icon_only { 33.0 } else { 30.0 };
                draw_win11_place_icon(cr, &pl.label, &pl.sub_badge, pl.is_drive, pl.is_usb, pl.path.is_some(), ix_pos, icon_y, acc);
            }

            if !icon_only {
                let badge = if pl.label == "Recycle Bin" {
                    let c = self.trash_count;
                    if c > 0 { format!("{}", c) } else { String::new() }
                } else {
                    pl.sub_badge.clone()
                };

                let max_chars = if badge.is_empty() { 20 } else { 16 };
                let disp_lbl: String = if pl.label.chars().count() > max_chars {
                    format!("{}...", pl.label.chars().take(max_chars - 2).collect::<String>())
                } else {
                    pl.label.clone()
                };

                cr.set_source_rgba(fg.0, fg.1, fg.2, if is_cur { 1.0 } else { 0.92 });
                cr.set_font_size(10.8);
                cr.move_to(if text_only { 28.0 } else { 54.0 }, (icon_y + 12.0).round());
                let _ = cr.show_text(&disp_lbl);

            if !badge.is_empty() {
                cr.set_font_size(8.0);
                let bw = cr.text_extents(&badge).map(|e| e.x_advance()).unwrap_or(18.0) + 10.0;
                let bx = 222.0 - bw;
                let by = icon_y + 1.0;
                draw_rrect(cr, bx, by, bw, 14.0, 5.0);
                cr.set_source_rgba(1.0, 1.0, 1.0, if is_cur { 0.14 } else { 0.07 });
                let _ = cr.fill();
                cr.set_source_rgba(fg.0, fg.1, fg.2, if is_cur { 0.95 } else { 0.65 });
                cr.move_to((bx + 5.0).round(), (by + 10.0).round());
                let _ = cr.show_text(&badge);
            }
            }

            sy += row_h + 2.0;
        }

        let (mx, my, mw, mh) = self.main_rect();
        let rects = self.item_rects();
        self.max_scroll = (self.total_content_h() - mh).max(0.0);

        draw_rrect(cr, mx, my, mw, mh, 12.0);
        cr.set_source_rgba(bg.0 * 1.04 + 0.01, bg.1 * 1.04 + 0.01, bg.2 * 1.08 + 0.015, card_a);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.09);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
        let _ = cr.save();
        draw_rrect(cr, mx, my, mw, mh, 12.0);
        cr.clip();

        if self.quick_access_view {
            let shortcuts: Vec<(usize, _)> = self.places.iter().cloned().enumerate().filter(|(_, p)| !p.is_drive).collect();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92);
            cr.set_font_size(12.0);
            cr.move_to(mx + 20.0, my + 28.0);
            let _ = cr.show_text(&format!("Quick Access & Bookmarks ({})", shortcuts.len()));

            let (tile_w, tile_h, gap) = (122.0, 102.0, 12.0);
            let cols = (((mw - 36.0 + gap) / (tile_w + gap)).floor() as usize).max(1);

            for (idx, (_pi, pl)) in shortcuts.iter().enumerate() {
                let cx = mx + 18.0 + ((idx % cols) as f64) * (tile_w + gap);
                let cy = my + 44.0 + ((idx / cols) as f64) * (tile_h + gap);
                let hov = self.ptr_x >= cx && self.ptr_x <= cx + tile_w && self.ptr_y >= cy && self.ptr_y <= cy + tile_h;

                draw_rrect(cr, cx, cy, tile_w, tile_h, 12.0);
                cr.set_source_rgba(if hov { acc.0 } else { 1.0 }, if hov { acc.1 } else { 1.0 }, if hov { acc.2 } else { 1.0 }, if hov { 0.16 } else { 0.035 });
                let _ = cr.fill_preserve();
                cr.set_source_rgba(if hov { acc.0 } else { 1.0 }, if hov { acc.1 } else { 1.0 }, if hov { acc.2 } else { 1.0 }, if hov { 0.42 } else { 0.07 });
                cr.set_line_width(1.0);
                let _ = cr.stroke();

                // Large centered icon (2.2x scale around center)
                let _ = cr.save();
                cr.translate(cx + tile_w * 0.5 - 17.6, cy + 16.0);
                cr.scale(2.2, 2.2);
                draw_win11_place_icon(cr, &pl.label, &pl.sub_badge, false, false, true, 0.0, 0.0, acc);
                let _ = cr.restore();

                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96);
                cr.set_font_size(10.6);
                let short_lbl: String = if pl.label.chars().count() > 14 {
                    format!("{}...", pl.label.chars().take(12).collect::<String>())
                } else {
                    pl.label.clone()
                };
                let tw = cr.text_extents(&short_lbl).map(|e| e.x_advance()).unwrap_or(44.0);
                cr.move_to(cx + ((tile_w - tw) * 0.5).max(4.0), cy + 72.0);
                let _ = cr.show_text(&short_lbl);

                let sub_txt = if pl.sub_badge == "BMK" { "Bookmark" } else { "Quick Access" };
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.52);
                cr.set_font_size(8.8);
                let sw = cr.text_extents(sub_txt).map(|e| e.x_advance()).unwrap_or(40.0);
                cr.move_to(cx + ((tile_w - sw) * 0.5).max(4.0), cy + 88.0);
                let _ = cr.show_text(sub_txt);
            }

            let _ = cr.restore();
            if let Some((px, py, pw, ph)) = self.preview_rect() { self.render_preview_pane(cr, px, py, pw, ph, fg, acc); }
            return;
        }

        if self.this_pc_view {
            let drives: Vec<(usize, _)> = self.places.iter().cloned().enumerate().filter(|(_, p)| p.is_drive).collect();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92);
            cr.set_font_size(12.0);
            cr.move_to(mx + 20.0, my + 28.0);
            let _ = cr.show_text(&format!("Devices and drives ({})", drives.len()));

            let card_w = 276.0;
            let card_h = 76.0;
            let gap = 14.0;
            let cols = (((mw - 40.0 + gap) / (card_w + gap)).floor() as usize).max(1);

            for (idx, (_pi, pl)) in drives.iter().enumerate() {
                let col = idx % cols;
                let row = idx / cols;
                let cx = mx + 20.0 + (col as f64) * (card_w + gap);
                let cy = my + 44.0 + (row as f64) * (card_h + gap);
                let hov = self.ptr_x >= cx && self.ptr_x <= cx + card_w && self.ptr_y >= cy && self.ptr_y <= cy + card_h;

                draw_rrect(cr, cx, cy, card_w, card_h, 11.0);
                cr.set_source_rgba(1.0, 1.0, 1.0, if hov { 0.085 } else { 0.04 });
                let _ = cr.fill_preserve();
                cr.set_source_rgba(if hov { acc.0 } else { 1.0 }, if hov { acc.1 } else { 1.0 }, if hov { acc.2 } else { 1.0 }, if hov { 0.45 } else { 0.08 });
                cr.set_line_width(1.0);
                let _ = cr.stroke();

                draw_win11_place_icon(cr, &pl.label, &pl.sub_badge, true, pl.is_usb, pl.path.is_some(), cx + 16.0, cy + 20.0, acc);

                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96);
                cr.set_font_size(11.2);
                cr.move_to(cx + 56.0, cy + 24.0);
                let _ = cr.show_text(&pl.label);

                if !pl.sub_badge.is_empty() {
                    cr.set_font_size(8.2);
                    let bw = cr.text_extents(&pl.sub_badge).map(|e| e.x_advance()).unwrap_or(18.0) + 10.0;
                    draw_rrect(cr, cx + card_w - bw - 12.0, cy + 12.0, bw, 15.0, 5.0);
                    cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
                    let _ = cr.fill();
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72);
                    cr.move_to(cx + card_w - bw - 7.0, cy + 22.5);
                    let _ = cr.show_text(&pl.sub_badge);
                }

                let mut ratio = 0.0f64;
                let mut cap_txt = String::from("Unmounted — click to mount");
                if let Some(mp) = pl.path.as_ref() {
                    ratio = drive_usage_ratio(mp).unwrap_or(0.0);
                    if let Ok(c_mp) = std::ffi::CString::new(mp.to_string_lossy().as_bytes()) {
                        let mut stv: libc::statvfs = unsafe { std::mem::zeroed() };
                        if unsafe { libc::statvfs(c_mp.as_ptr(), &mut stv) } == 0 && stv.f_blocks > 0 {
                            let free_gb = (stv.f_bavail as f64 * stv.f_frsize as f64) / 1e9;
                            let tot_gb = (stv.f_blocks as f64 * stv.f_frsize as f64) / 1e9;
                            cap_txt = format!("{free_gb:.0} GB free of {tot_gb:.0} GB");
                        }
                    }
                }

                let (bx, by, bw) = (cx + 56.0, cy + 34.0, card_w - 70.0);
                draw_rrect(cr, bx, by, bw, 8.0, 4.0);
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.11);
                let _ = cr.fill();
                if pl.path.is_some() {
                    draw_rrect(cr, bx, by, (bw * ratio).max(8.0), 8.0, 4.0);
                    if ratio > 0.85 { cr.set_source_rgba(0.96, 0.36, 0.38, 0.96); }
                    else { cr.set_source_rgba(acc.0, acc.1, acc.2, 0.95); }
                    let _ = cr.fill();
                }

                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.65);
                cr.set_font_size(9.6);
                cr.move_to(cx + 56.0, cy + 58.0);
                let _ = cr.show_text(&cap_txt);
            }

            let _ = cr.restore();
            if let Some((px, py, pw, ph)) = self.preview_rect() { self.render_preview_pane(cr, px, py, pw, ph, fg, acc); }
            return;
        }

        if !self.grid_mode {
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.78); cr.set_font_size(10.5);
            cr.move_to(mx + 42.0, my + 20.0); let _ = cr.show_text("Name");
            if mw > 380.0 { cr.move_to(mx + mw - 210.0, my + 20.0); let _ = cr.show_text("Type"); }
            cr.move_to(mx + mw - 85.0, my + 20.0); let _ = cr.show_text("Size");
        }
        let first_dir = if self.grid_mode { self.filtered_indices.first().is_some_and(|&i| self.items[i].is_dir) } else { false };
        let first_file = if self.grid_mode && first_dir { self.filtered_indices.iter().copied().find(|&i| !self.items[i].is_dir) } else { None };
        for &(item_idx, ix, iy, iw, ih) in &rects {
            if iy + ih < my || iy > my + mh { continue; }
            if !self.grid_mode && iy < my + 28.0 { continue; }
            let item = &self.items[item_idx];
            if self.grid_mode && first_dir && first_file.is_some() && (self.filtered_indices.first() == Some(&item_idx) || first_file == Some(item_idx)) {
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.60); cr.set_font_size(11.0); cr.move_to(ix + 2.0, iy - 8.0);
                let _ = cr.show_text(if item.is_dir { "Folders" } else { "Files" });
            }
            let is_sel = self.selected.contains(&item_idx);
            let goal = if is_sel { 0.28 } else if self.drop_target_item == Some(item_idx) { 0.22 } else if self.hover_item == Some(item_idx) { 0.12 } else { 0.0 };
            let level = ease(self.tile_fade.entry(item_idx).or_insert(0.0), goal);
            if level > 0.0 {
                draw_rrect(cr, ix, iy, iw, ih, if self.grid_mode { 12.0 } else { 8.0 });
                cr.set_source_rgba(acc.0, acc.1, acc.2, level);
                if is_sel {
                    let _ = cr.fill_preserve();
                    cr.set_source_rgba(acc.0, acc.1, acc.2, 0.42);
                    cr.set_line_width(1.0);
                    let _ = cr.stroke();
                } else {
                    let _ = cr.fill();
                }
            }
            let is_ren = self.input_mode == InputMode::Rename && self.rename_idx == Some(item_idx);
            let ext = item.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_uppercase();
            if self.grid_mode {
                let z = self.zoom;
                let (ex, ey) = (ix + (iw - 46.0 * z) * 0.5, iy + 10.0);
                if item.is_dir { draw_win11_folder(cr, ex, ey, 46.0 * z, 36.0 * z, self.folder_color_idx(&item.path)); }
                else if let Some(Some(t)) = self.thumbs.get(&item.path).filter(|_| self.show_thumbs) {
                    let (w, h) = (t.width() as f64, t.height() as f64);
                    let s = ((iw - 14.0).min(78.0 * z) / w).min(40.0 * z / h);
                    let _ = cr.save();
                    cr.translate((ix + (iw - w * s) * 0.5).round(), (iy + 8.0 + (40.0 * z - h * s) * 0.5).round());
                    cr.scale(s, s);
                    draw_rrect(cr, 0.0, 0.0, w, h, 6.0 / s); cr.clip();
                    let _ = cr.set_source_surface(t, 0.0, 0.0); let _ = cr.paint(); let _ = cr.restore();
                }
                else { draw_win11_file(cr, ix + (iw - 32.0 * z) * 0.5, iy + 9.0, 32.0 * z, 38.0 * z, &ext, acc); }
                if is_ren {
                    draw_rrect(cr, ix + 3.0, iy + 36.0 * z + 14.0, iw - 6.0, 21.0, 6.0);
                    cr.set_source_rgba(0.08, 0.10, 0.14, 0.96); let _ = cr.fill_preserve();
                    cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98); cr.set_line_width(1.3); let _ = cr.stroke();
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.99); cr.set_font_size(10.2); cr.move_to(ix + 7.0, iy + 36.0 * z + 28.5); let _ = cr.show_text(&self.input_buf);
                } else {
                    let sn: String = if item.name.chars().count() > 13 { format!("{}...", item.name.chars().take(11).collect::<String>()) } else { item.name.clone() };
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.set_font_size(10.5);
                    let nw = cr.text_extents(&sn).map(|e| e.x_advance()).unwrap_or(40.0);
                    cr.move_to(ix + ((iw - nw) * 0.5).max(4.0), iy + 36.0 * z + 34.0); let _ = cr.show_text(&sn);
                    let meta = if item.is_dir {
                    if item.size > 0 { format_size(item.size) }
                    else if dir_size_map().try_lock().map(|map| map.contains_key(&item.path)).unwrap_or(false) { "0 B".into() }
                    else { "Folder".into() }
                } else { format_size(item.size) };
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.58); cr.set_font_size(8.6);
                    let mw_t = cr.text_extents(&meta).map(|e| e.x_advance()).unwrap_or(28.0);
                    cr.move_to(ix + ((iw - mw_t) * 0.5).max(4.0), iy + 36.0 * z + 52.0); let _ = cr.show_text(&meta);
                }
            } else {
                if item.is_dir { draw_win11_folder(cr, ix + 10.0, iy + 9.5, 18.0, 15.0, self.folder_color_idx(&item.path)); }
                else { draw_win11_file(cr, ix + 11.0, iy + 8.0, 15.0, 18.0, "", acc); }
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.set_font_size(11.0);
                cr.move_to(ix + 36.0, iy + 21.0); let _ = cr.show_text(if is_ren { &self.input_buf } else { &item.name });
                let sz_s = if item.is_dir {
                    if item.size > 0 { format_size(item.size) }
                    else if dir_size_map().try_lock().map(|map| map.contains_key(&item.path)).unwrap_or(false) { "0 B".into() }
                    else { "—".into() }
                } else { format_size(item.size) };
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.68); cr.set_font_size(10.0);
                if mw > 380.0 { cr.move_to(ix + iw - 210.0, iy + 21.0); let _ = cr.show_text(&file_type_label(item)); }
                cr.move_to(ix + iw - 85.0, iy + 21.0); let _ = cr.show_text(&sz_s);
            }
        }

        if self.max_scroll > 0.0 {
            let track_y = my + 10.0;
            let track_h = (mh - 20.0).max(24.0);
            let total_h = mh + self.max_scroll;
            let thumb_h = (track_h * (mh / total_h)).clamp(28.0, track_h);
            let ratio = (self.scroll_y / self.max_scroll).clamp(0.0, 1.0);
            let thumb_y = track_y + (track_h - thumb_h) * ratio;
            let sb_hov = self.dragging_scrollbar || (self.ptr_x >= mx + mw - 14.0 && self.ptr_x <= mx + mw && self.ptr_y >= my && self.ptr_y <= my + mh);
            draw_rrect(cr, mx + mw - 8.0, track_y, 4.0, track_h, 2.0);
            cr.set_source_rgba(1.0, 1.0, 1.0, if sb_hov { 0.08 } else { 0.03 }); let _ = cr.fill();
            draw_rrect(cr, mx + mw - 8.0, thumb_y, 4.0, thumb_h, 2.0);
            cr.set_source_rgba(if sb_hov { acc.0 } else { 1.0 }, if sb_hov { acc.1 } else { 1.0 }, if sb_hov { acc.2 } else { 1.0 }, if sb_hov { 0.78 } else { 0.28 });
            let _ = cr.fill();
        }
        let _ = cr.restore();
        if self.drag_moving {
            let badge = if let Some(di) = self.drop_target_item { format!("Move {} -> {}", self.selected.len(), self.items[di].name) }
                else if let Some(pi) = self.drop_target_place { format!("Move {} -> {}", self.selected.len(), self.places[pi].label) }
                else { format!("Moving {} item(s)", self.selected.len()) };
            cr.set_font_size(10.5);
            let bw = cr.text_extents(&badge).map(|e| e.x_advance()).unwrap_or(100.0) + 20.0;
            let (bx, by) = ((self.drag_cur.0 + 14.0).min(wf - bw - 8.0), (self.drag_cur.1 + 14.0).min(hf - 34.0));
            draw_rrect(cr, bx, by, bw, 24.0, 6.0); cr.set_source_rgba(acc.0, acc.1, acc.2, 0.96); let _ = cr.fill();
            cr.set_source_rgba(0.06, 0.08, 0.12, 0.98); cr.move_to(bx + 10.0, by + 16.0); let _ = cr.show_text(&badge);
        }
        if self.dragging {
            let (rx, ry) = (self.drag_start.0.min(self.drag_cur.0), self.drag_start.1.min(self.drag_cur.1));
            let (rw, rh) = ((self.drag_start.0 - self.drag_cur.0).abs(), (self.drag_start.1 - self.drag_cur.1).abs());
            if rw > 3.0 || rh > 3.0 {
                draw_rrect(cr, rx, ry, rw, rh, 10.0); cr.set_source_rgba(acc.0, acc.1, acc.2, 0.18); let _ = cr.fill_preserve();
                cr.set_source_rgba(acc.0, acc.1, acc.2, 0.85); cr.set_line_width(1.0); let _ = cr.stroke();
            }
        }

        if let Some((px, py, pw, ph)) = self.preview_rect() { self.render_preview_pane(cr, px, py, pw, ph, fg, acc); }

        let mut sx = 20.0;
        let sy = hf - 40.0;
        let count_lbl = format!("{} items", self.filtered_indices.len());
        cr.set_font_size(10.2);
        let cw = cr.text_extents(&count_lbl).map(|e| e.x_advance()).unwrap_or(54.0) + 18.0;
        draw_rrect(cr, sx, sy, cw, 20.0, 6.0);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.06); let _ = cr.fill();
        cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90);
        cr.move_to((sx + 9.0).round(), (sy + 13.5).round()); let _ = cr.show_text(&count_lbl);
        sx += cw + 6.0;

        if !self.selected.is_empty() {
            let sel_bytes: u64 = self.selected.iter()
                .filter_map(|&i| self.items.get(i))
                .map(|it| it.size)
                .sum();
            let sel_lbl = if sel_bytes > 0 {
                format!("{} selected  •  {}", self.selected.len(), format_size(sel_bytes))
            } else {
                format!("{} selected", self.selected.len())
            };
            let sw = cr.text_extents(&sel_lbl).map(|e| e.x_advance()).unwrap_or(80.0) + 18.0;
            draw_rrect(cr, sx, sy, sw, 20.0, 6.0);
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.22); let _ = cr.fill_preserve();
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.55); cr.set_line_width(1.0); let _ = cr.stroke();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.98);
            cr.move_to((sx + 9.0).round(), (sy + 13.5).round()); let _ = cr.show_text(&sel_lbl);
            sx += sw + 6.0;
        }

        if !self.status_note.is_empty() {
            let max_note_w = (wf - sx - 395.0).max(80.0);
            let nw = (cr.text_extents(&self.status_note).map(|e| e.x_advance()).unwrap_or(110.0) + 18.0).min(max_note_w);
            draw_rrect(cr, sx, sy, nw, 20.0, 6.0);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.08); let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92);
            cr.move_to((sx + 9.0).round(), (sy + 13.5).round()); let _ = cr.show_text(&self.status_note);
        }

        if self.chooser.active {
            let cy = hf - 68.0;
            cr.set_source_rgba(bg.0 * 0.90, bg.1 * 0.92, bg.2 * 0.98, (op + 0.03).min(1.0)); cr.rectangle(0.0, cy, wf, 42.0); let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.85); cr.set_font_size(10.6); cr.move_to(14.0, cy + 25.0); let _ = cr.show_text("File name:");
            let (cancel_x, ok_x, box_x) = (wf - 94.0, wf - 190.0, 84.0);
            draw_rrect(cr, box_x, cy + 7.0, (ok_x - box_x - 12.0).max(120.0), 28.0, 6.0); cr.set_source_rgba(0.0, 0.0, 0.0, 0.28); let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.move_to(box_x + 10.0, cy + 25.0); let _ = cr.show_text(&self.chooser.filename_buf);
            draw_rrect(cr, ok_x, cy + 7.0, 88.0, 28.0, 6.0); cr.set_source_rgba(acc.0, acc.1, acc.2, 0.90); let _ = cr.fill();
            cr.set_source_rgba(0.06, 0.08, 0.12, 0.98); cr.move_to(ok_x + 26.0, cy + 25.0); let _ = cr.show_text(if self.chooser.save_mode { "Save" } else { "Open" });
            draw_rrect(cr, cancel_x, cy + 7.0, 82.0, 28.0, 6.0); cr.set_source_rgba(1.0, 1.0, 1.0, 0.12); let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); cr.move_to(cancel_x + 20.0, cy + 25.0); let _ = cr.show_text("Cancel");
        }

        if self.show_properties {
            let (pw, ph) = (360.0, 210.0);
            let (px, py) = ((wf - pw) * 0.5, (hf - ph) * 0.5);
            draw_rrect(cr, px, py, pw, ph, 10.0);
            cr.set_source_rgba(bg.0 * 1.18 + 0.02, bg.1 * 1.18 + 0.02, bg.2 * 1.24 + 0.03, 0.99); let _ = cr.fill_preserve();
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.55); cr.set_line_width(1.2); let _ = cr.stroke();
            let tit = self.selected.iter().next().and_then(|&i| self.items.get(i).cloned());
            let fp = tit.as_ref().map(|it| it.path.clone()).unwrap_or_else(|| self.cur_dir().clone());
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.98); cr.set_font_size(12.0); cr.move_to(px + 18.0, py + 26.0); let _ = cr.show_text("Properties");
            for (ri, (k, v)) in [("Type:", tit.as_ref().map(file_type_label).unwrap_or_else(|| "Folder".into())), ("Path:", fp.display().to_string().chars().take(36).collect::<String>()), ("Size:", tit.as_ref().filter(|it| !it.is_dir).map(|it| format_size(it.size)).unwrap_or_else(|| "Folder".into()))].iter().enumerate() {
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.65); cr.set_font_size(10.2); cr.move_to(px + 18.0, py + 58.0 + (ri as f64) * 26.0); let _ = cr.show_text(k);
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.94); cr.move_to(px + 84.0, py + 58.0 + (ri as f64) * 26.0); let _ = cr.show_text(v);
            }
        }

        if self.input_mode == InputMode::RootPassword {
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.45); cr.rectangle(0.0, 0.0, wf, hf); let _ = cr.fill();
            let (mw, mh) = (380.0, 158.0);
            let (mx, my) = ((wf - mw) * 0.5, (hf - mh) * 0.5);
            draw_rrect(cr, mx, my, mw, mh, 12.0);
            cr.set_source_rgba(bg.0 * 1.18 + 0.02, bg.1 * 1.18 + 0.02, bg.2 * 1.24 + 0.03, 0.99); let _ = cr.fill_preserve();
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.60); cr.set_line_width(1.2); let _ = cr.stroke();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.98); cr.set_font_size(12.0);
            cr.move_to(mx + 20.0, my + 28.0); let _ = cr.show_text("Authentication Required");
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72); cr.set_font_size(10.2);
            cr.move_to(mx + 20.0, my + 48.0); let _ = cr.show_text("Enter administrator password and press Enter:");
            draw_rrect(cr, mx + 20.0, my + 62.0, mw - 40.0, 32.0, 8.0);
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.30); let _ = cr.fill_preserve();
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.55); cr.set_line_width(1.0); let _ = cr.stroke();
            let masked = format!("{}|", "•".repeat(self.input_buf.chars().count()));
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.98); cr.set_font_size(12.0);
            cr.move_to(mx + 30.0, my + 82.0); let _ = cr.show_text(&masked);
            draw_rrect(cr, mx + mw - 178.0, my + 110.0, 74.0, 28.0, 7.0);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.10); let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90); cr.set_font_size(10.2);
            cr.move_to(mx + mw - 158.0, my + 128.0); let _ = cr.show_text("Esc: Cancel");
            draw_rrect(cr, mx + mw - 94.0, my + 110.0, 74.0, 28.0, 7.0);
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.92); let _ = cr.fill();
            cr.set_source_rgba(0.06, 0.08, 0.12, 0.98);
            cr.move_to(mx + mw - 74.0, my + 128.0); let _ = cr.show_text("Unlock");
        }

        if let Some((ref title, ref msg)) = self.modal_alert {
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.42); cr.rectangle(0.0, 0.0, wf, hf); let _ = cr.fill();
            let (mw, mh) = (380.0, 142.0);
            let (mx, my) = ((wf - mw) * 0.5, (hf - mh) * 0.5);
            draw_rrect(cr, mx, my, mw, mh, 12.0);
            cr.set_source_rgba(bg.0 * 1.18 + 0.02, bg.1 * 1.18 + 0.02, bg.2 * 1.24 + 0.03, 0.99); let _ = cr.fill_preserve();
            cr.set_source_rgba(0.96, 0.42, 0.38, 0.65); cr.set_line_width(1.2); let _ = cr.stroke();
            cr.set_source_rgba(0.98, 0.52, 0.48, 0.98); cr.set_font_size(12.0);
            cr.move_to(mx + 20.0, my + 28.0); let _ = cr.show_text(title);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.88); cr.set_font_size(10.2);
            let short_m: String = msg.chars().take(54).collect();
            cr.move_to(mx + 20.0, my + 56.0); let _ = cr.show_text(&short_m);
            draw_rrect(cr, mx + mw - 94.0, my + 96.0, 74.0, 28.0, 7.0);
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.92); let _ = cr.fill();
            cr.set_source_rgba(0.06, 0.08, 0.12, 0.98);
            cr.move_to(mx + mw - 65.0, my + 114.0); let _ = cr.show_text("OK");
        }

        if let Some(ref target_p) = self.open_with_path {
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.45); cr.rectangle(0.0, 0.0, wf, hf); let _ = cr.fill();
            let (mw, mh) = (400.0, 404.0);
            let (mx, my) = ((wf - mw) * 0.5, (hf - mh) * 0.5);
            draw_rrect(cr, mx, my, mw, mh, 12.0);
            cr.set_source_rgba(bg.0 * 1.18 + 0.02, bg.1 * 1.18 + 0.02, bg.2 * 1.24 + 0.03, 0.99); let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.16); cr.set_line_width(1.0); let _ = cr.stroke();
            let fname = target_p.file_name().and_then(|n| n.to_str()).unwrap_or("File");
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.98); cr.set_font_size(12.0);
            let title_str = format!("Open {} with...", fname.chars().take(28).collect::<String>());
            cr.move_to(mx + 18.0, my + 26.0); let _ = cr.show_text(&title_str);

            draw_rrect(cr, mx + 16.0, my + 38.0, mw - 94.0, 30.0, 8.0);
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.28); let _ = cr.fill_preserve();
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.55); cr.set_line_width(1.0); let _ = cr.stroke();
            let q_txt = if self.input_buf.is_empty() { "Filter or type command (Ctrl+V)...".into() } else { format!("{}|", self.input_buf) };
            cr.set_source_rgba(fg.0, fg.1, fg.2, if self.input_buf.is_empty() { 0.48 } else { 0.96 }); cr.set_font_size(10.2);
            cr.move_to(mx + 25.0, my + 57.0); let _ = cr.show_text(&q_txt.chars().take(36).collect::<String>());

            draw_rrect(cr, mx + mw - 70.0, my + 38.0, 54.0, 30.0, 8.0);
            cr.set_source_rgba(acc.0, acc.1, acc.2, if self.input_buf.trim().is_empty() { 0.18 } else { 0.88 }); let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96);
            cr.set_font_size(10.2); cr.move_to(mx + mw - 53.0, my + 57.0); let _ = cr.show_text("Run");

            let q_low = self.input_buf.trim().to_lowercase();
            let filtered: Vec<&(String, String, String)> = self.open_with_apps.iter()
                .filter(|(n, e, _)| q_low.is_empty() || n.to_lowercase().contains(&q_low) || e.to_lowercase().contains(&q_low))
                .collect();
            let start = self.open_with_scroll.min(filtered.len().saturating_sub(1));
            for (vi, (app_name, app_exec, _)) in filtered.iter().skip(start).take(9).enumerate() {
                let ry = my + 76.0 + (vi as f64) * 30.0;
                let hov = self.ptr_x >= mx + 16.0 && self.ptr_x <= mx + mw - 24.0 && self.ptr_y >= ry && self.ptr_y <= ry + 27.0;
                draw_rrect(cr, mx + 16.0, ry, mw - 40.0, 27.0, 7.0);
                cr.set_source_rgba(if hov { acc.0 } else { 1.0 }, if hov { acc.1 } else { 1.0 }, if hov { acc.2 } else { 1.0 }, if hov { 0.24 } else { 0.04 });
                let _ = cr.fill();
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.set_font_size(10.5);
                cr.move_to(mx + 26.0, ry + 17.5); let _ = cr.show_text(&app_name.chars().take(28).collect::<String>());
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.48); cr.set_font_size(9.0);
                let cmd_short: String = app_exec.split_whitespace().next().unwrap_or("").chars().take(18).collect();
                let cw = cr.text_extents(&cmd_short).map(|e| e.x_advance()).unwrap_or(40.0);
                cr.move_to(mx + mw - 32.0 - cw, ry + 17.5); let _ = cr.show_text(&cmd_short);
            }

            if filtered.len() > 9 {
                let track_h = 267.0;
                draw_rrect(cr, mx + mw - 18.0, my + 76.0, 4.0, track_h, 2.0);
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.08); let _ = cr.fill();
                let thumb_h = (track_h * (9.0 / filtered.len() as f64)).max(24.0);
                let max_s = (filtered.len() - 9) as f64;
                let thumb_y = my + 76.0 + (track_h - thumb_h) * (start as f64 / max_s.max(1.0));
                draw_rrect(cr, mx + mw - 18.0, thumb_y, 4.0, thumb_h, 2.0);
                cr.set_source_rgba(acc.0, acc.1, acc.2, 0.75); let _ = cr.fill();
            }

            let ext_lbl = target_p.extension().and_then(|e| e.to_str()).map(|e| format!("Always use for .{} files", e)).unwrap_or_else(|| "Set as default app".into());
            draw_rrect(cr, mx + 16.0, my + mh - 34.0, 18.0, 18.0, 5.0);
            cr.set_source_rgba(if self.open_with_default { acc.0 } else { 1.0 }, if self.open_with_default { acc.1 } else { 1.0 }, if self.open_with_default { acc.2 } else { 1.0 }, if self.open_with_default { 0.88 } else { 0.12 });
            let _ = cr.fill();
            if self.open_with_default {
                cr.set_source_rgba(0.06, 0.08, 0.12, 0.98); cr.set_line_width(1.6);
                cr.move_to(mx + 20.5, my + mh - 25.0); cr.line_to(mx + 24.0, my + mh - 21.5); cr.line_to(mx + 30.0, my + mh - 28.5); let _ = cr.stroke();
            }
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.86); cr.set_font_size(10.0);
            cr.move_to(mx + 41.0, my + mh - 21.0); let _ = cr.show_text(&ext_lbl);

            draw_rrect(cr, mx + mw - 88.0, my + mh - 38.0, 72.0, 26.0, 7.0);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.10); let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90); cr.set_font_size(10.0);
            cr.move_to(mx + mw - 67.0, my + mh - 21.0); let _ = cr.show_text("Cancel");
        }

        if self.show_settings {
            let (sx, sy, sw, sh) = self.settings_rect();
            draw_rrect(cr, sx, sy, sw, sh, 14.0);
            cr.set_source_rgba(bg.0 * 1.16 + 0.02, bg.1 * 1.16 + 0.02, bg.2 * 1.22 + 0.03, 0.98); let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.16); cr.set_line_width(1.0); let _ = cr.stroke();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.set_font_size(11.8); cr.move_to(sx + 16.0, sy + 24.0); let _ = cr.show_text("Explorer Appearance");
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72); cr.set_font_size(10.0); cr.move_to(sx + 16.0, sy + 48.0); let _ = cr.show_text("Window Opacity");
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98); cr.move_to(sx + sw - 46.0, sy + 48.0); let _ = cr.show_text(&format!("{:.0}%", self.theme.opacity * 100.0));
            let (tx, ty, tw) = (sx + 16.0, sy + 60.0, sw - 32.0);
            let tn = ((self.theme.opacity - 0.30) / 0.70).clamp(0.0, 1.0);
            draw_rrect(cr, tx, ty, tw, 5.0, 2.5); cr.set_source_rgba(1.0, 1.0, 1.0, 0.14); let _ = cr.fill();
            draw_rrect(cr, tx, ty, tw * tn, 5.0, 2.5); cr.set_source_rgba(acc.0, acc.1, acc.2, 0.95); let _ = cr.fill();
            cr.new_sub_path(); cr.arc(tx + tw * tn, ty + 2.5, 7.0, 0.0, std::f64::consts::TAU); cr.set_source_rgba(1.0, 1.0, 1.0, 0.98); let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72); cr.move_to(sx + 16.0, sy + 92.0); let _ = cr.show_text("Background Tint");
            for (ti, &tc) in [(0.16, 0.24, 0.36), (0.26, 0.34, 0.46), (0.14, 0.14, 0.16), (0.09, 0.12, 0.20), (0.05, 0.05, 0.07), (0.20, 0.15, 0.14)].iter().enumerate() {
                cr.new_sub_path(); cr.arc(sx + 26.0 + (ti as f64) * 39.0, sy + 114.0, 12.0, 0.0, std::f64::consts::TAU);
                cr.set_source_rgba(tc.0, tc.1, tc.2, 0.98); let _ = cr.fill();
            }
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72); cr.move_to(sx + 16.0, sy + 166.0); let _ = cr.show_text("Folder Accent Color");
            for (fi, &(_, _, fc)) in FOLDER_PALETTES.iter().enumerate() {
                cr.new_sub_path(); cr.arc(sx + 26.0 + (fi as f64) * 39.0, sy + 188.0, 11.0, 0.0, std::f64::consts::TAU);
                cr.set_source_rgba(fc.0, fc.1, fc.2, 0.98); let _ = cr.fill();
            }
            draw_rrect(cr, sx + 16.0, sy + 208.0, sw - 32.0, 24.0, 6.0);
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.22); let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.95); cr.set_font_size(9.8);
            cr.move_to(sx + 48.0, sy + 224.0); let _ = cr.show_text("Color All Subfolders Here");

            for (tlbl, on, yrow) in [
                ("Show Hidden Files (Ctrl+H)", self.show_hidden, sy + 244.0),
                ("Preview Pane (Ctrl+P)", self.show_preview, sy + 280.0),
            ] {
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90); cr.set_font_size(10.4); cr.move_to(sx + 16.0, yrow + 15.0); let _ = cr.show_text(tlbl);
                let px = sx + sw - 52.0; draw_rrect(cr, px, yrow + 2.0, 36.0, 18.0, 9.0);
                cr.set_source_rgba(if on { acc.0 } else { 1.0 }, if on { acc.1 } else { 1.0 }, if on { acc.2 } else { 1.0 }, if on { 0.92 } else { 0.16 }); let _ = cr.fill();
                cr.new_sub_path(); cr.arc(if on { px + 26.0 } else { px + 10.0 }, yrow + 11.0, 6.5, 0.0, std::f64::consts::TAU); cr.set_source_rgba(1.0, 1.0, 1.0, 0.98); let _ = cr.fill();
            }
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72); cr.set_font_size(10.0);
            let f_names = ["All", "Folders", "Images", "Docs", "Media"];
            cr.move_to(sx + 16.0, sy + 332.0); let _ = cr.show_text(&format!("File Type Filter ({})", f_names[self.type_filter.min(4)]));
            for fi in 0..5usize {
                let bx = sx + 16.0 + (fi as f64) * 50.0;
                let by = sy + 344.0;
                let act = self.type_filter == fi;
                let hov = self.ptr_x >= bx && self.ptr_x <= bx + 44.0 && self.ptr_y >= by && self.ptr_y <= by + 30.0;
                draw_rrect(cr, bx, by, 44.0, 30.0, 8.0);
                cr.set_source_rgba(if act { acc.0 } else { 1.0 }, if act { acc.1 } else { 1.0 }, if act { acc.2 } else { 1.0 }, if act { 0.28 } else if hov { 0.12 } else { 0.06 });
                let _ = cr.fill();
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.94);
                cr.set_line_width(1.35);
                let (ix, iy) = (bx + 15.5, by + 8.5);
                match fi {
                    0 => { for (dx, dy) in [(1.0, 1.0), (8.0, 1.0), (1.0, 8.0), (8.0, 8.0)] { draw_rrect(cr, ix + dx, iy + dy, 4.5, 4.5, 1.2); let _ = cr.stroke(); } }
                    1 => { draw_rrect(cr, ix, iy + 2.0, 13.0, 10.0, 2.0); let _ = cr.stroke(); cr.move_to(ix + 1.0, iy + 2.0); cr.line_to(ix + 5.5, iy + 2.0); let _ = cr.stroke(); }
                    2 => { draw_rrect(cr, ix, iy + 1.0, 13.0, 11.0, 2.0); let _ = cr.stroke(); cr.new_sub_path(); cr.arc(ix + 4.0, iy + 4.5, 1.3, 0.0, std::f64::consts::TAU); let _ = cr.fill(); cr.move_to(ix + 2.0, iy + 10.5); cr.line_to(ix + 6.5, iy + 6.5); cr.line_to(ix + 11.0, iy + 10.5); let _ = cr.stroke(); }
                    3 => { draw_rrect(cr, ix + 1.5, iy, 10.0, 13.0, 1.8); let _ = cr.stroke(); cr.move_to(ix + 4.0, iy + 4.5); cr.line_to(ix + 9.0, iy + 4.5); cr.move_to(ix + 4.0, iy + 8.0); cr.line_to(ix + 9.0, iy + 8.0); let _ = cr.stroke(); }
                    _ => { draw_rrect(cr, ix, iy + 1.0, 13.0, 11.0, 2.0); let _ = cr.stroke(); cr.move_to(ix + 5.0, iy + 4.0); cr.line_to(ix + 9.5, iy + 6.5); cr.line_to(ix + 5.0, iy + 9.0); cr.close_path(); let _ = cr.fill(); }
                }
            }
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72); cr.set_font_size(10.0);
            cr.move_to(sx + 16.0, sy + 394.0); let _ = cr.show_text("Sidebar Display");
            for (si, &slbl) in ["Both", "Icons", "Text"].iter().enumerate() {
                let bx = sx + 16.0 + (si as f64) * 82.0;
                let by = sy + 406.0;
                let act = self.sidebar_mode == si;
                let hov = self.ptr_x >= bx && self.ptr_x <= bx + 76.0 && self.ptr_y >= by && self.ptr_y <= by + 30.0;
                draw_rrect(cr, bx, by, 76.0, 30.0, 8.0);
                cr.set_source_rgba(if act { acc.0 } else { 1.0 }, if act { acc.1 } else { 1.0 }, if act { acc.2 } else { 1.0 }, if act { 0.28 } else if hov { 0.12 } else { 0.06 });
                let _ = cr.fill();
                cr.set_source_rgba(fg.0, fg.1, fg.2, if act { 1.0 } else { 0.80 }); cr.set_font_size(10.0);
                let tw = cr.text_extents(slbl).map(|e| e.x_advance()).unwrap_or(28.0);
                cr.move_to(bx + (76.0 - tw) * 0.5, by + 19.0); let _ = cr.show_text(slbl);
            }
        }

        if self.show_term_menu {
            let (tx, ty, tw, th) = (294.0, 122.0, 176.0, (self.installed_terms.len() as f64) * 28.0 + 10.0);
            draw_rrect(cr, tx, ty, tw, th, 10.0);
            cr.set_source_rgba(bg.0 * 1.16 + 0.02, bg.1 * 1.16 + 0.02, bg.2 * 1.22 + 0.03, 0.98); let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.16); cr.set_line_width(1.0); let _ = cr.stroke();
            for (ti, tname) in self.installed_terms.iter().enumerate() {
                let iy = ty + 5.0 + (ti as f64) * 28.0;
                if self.hover_term == Some(ti) || self.theme.preferred_term == *tname {
                    draw_rrect(cr, tx + 5.0, iy, tw - 10.0, 24.0, 7.0);
                    cr.set_source_rgba(acc.0, acc.1, acc.2, if self.hover_term == Some(ti) { 0.32 } else { 0.16 }); let _ = cr.fill();
                }
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.set_font_size(10.8);
                cr.move_to((tx + 14.0).round(), (iy + 16.0).round()); let _ = cr.show_text(tname);
            }
        }

        if let Some((cx, cy, _)) = self.ctx_menu {
            let citems = self.ctx_items();
            let (pw, row_h, pad) = (196.0, 26.0, 5.0);
            let total_h = (citems.len() as f64) * row_h + pad * 2.0;
            let (px, py) = (cx.min(wf - pw - 12.0).max(12.0), cy.min(hf - total_h - 12.0).max(12.0));
            draw_rrect(cr, px, py, pw, total_h, 11.0);
            cr.set_source_rgba(bg.0 * 1.16 + 0.02, bg.1 * 1.16 + 0.02, bg.2 * 1.22 + 0.03, 0.98);
            let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.13);
            cr.set_line_width(1.0);
            let _ = cr.stroke();
            for (i, label) in citems.iter().enumerate() {
                let clean = label.strip_prefix("Side: ").unwrap_or(label);
                let iy = py + pad + (i as f64) * row_h;
                let hov = self.hover_ctx == Some(i);
                let is_danger = clean.contains("Trash") || clean.contains("Delete") || clean.contains("Empty") || clean.contains("Unmount");
                if hov {
                    draw_rrect(cr, px + 5.0, iy + 1.0, pw - 10.0, row_h - 2.0, 6.5);
                    if is_danger { cr.set_source_rgba(0.95, 0.34, 0.36, 0.24); }
                    else { cr.set_source_rgba(acc.0, acc.1, acc.2, 0.24); }
                    let _ = cr.fill();
                }
                if is_danger { cr.set_source_rgba(0.98, 0.48, 0.48, if hov { 1.0 } else { 0.88 }); }
                else { cr.set_source_rgba(fg.0, fg.1, fg.2, if hov { 1.0 } else { 0.90 }); }
                cr.set_font_size(10.4);
                cr.move_to((px + 12.0).round(), (iy + 16.5).round());
                let _ = cr.show_text(clean);
            }
        }
    }
}
use std::sync::atomic::Ordering::Relaxed;
fn ease(value: &mut f64, goal: f64) -> f64 {
    if *value != goal {
        *value += (goal - *value) * 0.45;
        if (goal - *value).abs() < 0.008 { *value = goal; }
        unsafe { wl_request_redraw(); }
    }
    *value
}

impl AppState {
    fn draw_tooltip(&self, cr: &Context) {
        let Some(i) = self.hover_cmd else { return };
        if self.ctx_menu.is_some() || self.show_settings || self.show_term_menu || self.drag_moving || self.open_with_path.is_some() { return; }
        let (x, y, w, h, label) = self.cmd_buttons()[i];
        cr.set_font_size(10.0);
        let tw = (cr.text_extents(label).map(|e| e.x_advance()).unwrap_or(56.0) + 18.0).ceil();
        let tx = (x + (w - tw) * 0.5).clamp(14.0, (self.w as f64 - tw - 14.0).max(14.0));
        let ty = y + h + 7.0;
        draw_rrect(cr, tx, ty, tw, 24.0, 7.0);
        cr.set_source_rgba(0.09, 0.11, 0.15, 0.96); let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.15); cr.set_line_width(1.0); let _ = cr.stroke();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.94);
        cr.move_to((tx + 9.0).round(), (ty + 15.5).round());
        let _ = cr.show_text(label);
    }
}

type Pixels = (PathBuf, Option<(i32, i32, Vec<u8>)>);
static DEVICES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static THUMB: std::sync::Mutex<Option<Pixels>> = std::sync::Mutex::new(None);

fn thumb_flag() -> PathBuf { PathBuf::from(env::var("HOME").unwrap_or_default()).join(".config/lizard-files-thumbnails") }

fn thumb_pixels(path: &Path) -> Option<(i32, i32, Vec<u8>)> {
    let ext = path.extension()?.to_str()?.to_lowercase();
    let img = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" => {
            if fs::metadata(path).ok()?.len() > 30_000_000 { return None; }
            image::open(path).ok()?
        }
        "mp4" | "mkv" | "webm" | "mov" => {
            let out = std::process::Command::new("ffmpeg").args(["-v", "quiet", "-ss", "1", "-i"]).arg(path)
                .args(["-frames:v", "1", "-vf", "scale=200:-1", "-f", "image2pipe", "-vcodec", "png", "-"]).output().ok()?;
            image::load_from_memory(&out.stdout).ok()?
        }
        _ => return None,
    };
    let small = img.thumbnail(192, 120).to_rgba8();
    let mut data = Vec::with_capacity(small.len());
    for p in small.pixels() {
        let a = p[3] as u32;
        let m = |c: u8| (c as u32 * a / 255) as u8;
        data.extend_from_slice(&[m(p[2]), m(p[1]), m(p[0]), p[3]]);
    }
    Some((small.width() as i32, small.height() as i32, data))
}

impl AppState {
    fn toggle_thumbs(&mut self) {
        self.show_thumbs = !self.show_thumbs;
        let flag = thumb_flag();
        if self.show_thumbs { if let Some(d) = flag.parent() { let _ = fs::create_dir_all(d); } let _ = fs::write(flag, ""); }
        else { let _ = fs::remove_file(flag); self.thumbs.clear(); }
        self.status_note = format!("Thumbnails {}", if self.show_thumbs { "on" } else { "off" });
        unsafe { wl_request_redraw(); }
    }
    fn load_thumbs(&mut self) {
        if &self.thumb_dir != self.cur_dir() { self.thumb_dir = self.cur_dir().clone(); self.thumbs.clear(); }
        let done = THUMB.lock().unwrap().take();
        if let Some((path, pixels)) = done {
            self.thumb_busy = false;
            let surface = pixels.and_then(|(w, h, d)| ImageSurface::create_for_data(d, Format::ARgb32, w, h, w * 4).ok());
            self.thumbs.insert(path, surface);
            unsafe { malloc_trim(0); }
        }
        if !self.show_thumbs || self.thumb_busy || !self.grid_mode { return; }
        let (_, top, _, height) = self.main_rect();
        let next = self.item_rects().into_iter().filter(|r| r.2 + r.4 > top && r.2 < top + height)
            .map(|r| &self.items[r.0]).find(|i| !i.is_dir && !self.thumbs.contains_key(&i.path)).map(|i| i.path.clone());
        if let Some(path) = next {
            self.thumb_busy = true;
            std::thread::spawn(move || {
                let pixels = thumb_pixels(&path);
                *THUMB.lock().unwrap() = Some((path, pixels));
                unsafe { wl_wake(); }
            });
        }
    }
}

fn zoom_file() -> PathBuf { PathBuf::from(env::var("HOME").unwrap_or_default()).join(".config/lizard-files-zoom") }

fn modified(path: &Path) -> String {
    std::process::Command::new("date").arg("-r").arg(path).arg("+%d %b %Y %H:%M").output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

impl AppState {
    fn set_zoom(&mut self, z: f64) {
        self.zoom = z.clamp(0.8, 2.6);
        let _ = fs::write(zoom_file(), format!("{:.1}", self.zoom));
        self.status_note = format!("Zoom {:.0}%", self.zoom * 100.0);
        unsafe { wl_request_redraw(); }
    }
    fn start_extract(&mut self, archive: PathBuf, dest: PathBuf, password: Option<String>) {
        if self.busy() { return; }
        self.run_job("Extracting", move || {
            let result = extract_archive_file(&archive, &dest, password.as_deref());
            Box::new(move |st: &mut AppState| {
                st.reload();
                match result {
                    Ok(()) => st.status_note = "Extracted".into(),
                    Err(e) => { st.status_note = e; if password.is_none() { st.input_mode = InputMode::ArchivePassword; st.input_buf.clear(); } }
                }
            })
        });
    }
    fn draw_disk(&self, cr: &Context) {
        if self.chooser.active || self.w < 700 { return; }
        let Ok(path) = std::ffi::CString::new(self.cur_dir().to_string_lossy().as_bytes()) else { return };
        let mut v: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(path.as_ptr(), &mut v) } != 0 || v.f_blocks == 0 { return; }
        let gb = |blocks: u64| blocks as f64 * v.f_frsize as f64 / 1e9;
        let (free, total) = (gb(v.f_bavail as u64), gb(v.f_blocks as u64));
        let (wf, hf) = (self.w as f64, self.h as f64);
        let sy = hf - 40.0;
        let used_ratio = (1.0 - free / total).clamp(0.0, 1.0);
        let disk_lbl = format!("{free:.0} GB free of {total:.0} GB ({:.0}%)", used_ratio * 100.0);
        cr.set_font_size(10.0);
        let disk_tw = cr.text_extents(&disk_lbl).map(|e| e.x_advance()).unwrap_or(145.0);
        let bar_w = 72.0;
        let pill_w = (10.0 + bar_w + 10.0 + disk_tw + 10.0).ceil();
        let pill_x = wf - 20.0 - pill_w;

        draw_rrect(cr, pill_x, sy, pill_w, 20.0, 6.0);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.06); let _ = cr.fill();

        let bar_x = pill_x + 10.0;
        let bar_y = sy + 7.5;
        draw_rrect(cr, bar_x, bar_y, bar_w, 5.0, 2.5);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.14); let _ = cr.fill();
        draw_rrect(cr, bar_x, bar_y, (bar_w * used_ratio).max(5.0), 5.0, 2.5);
        cr.set_source_rgba(0.32, 0.68, 1.0, 0.96); let _ = cr.fill();

        cr.set_source_rgba(1.0, 1.0, 1.0, 0.86);
        cr.move_to((bar_x + bar_w + 10.0).round(), (sy + 13.5).round());
        let _ = cr.show_text(&disk_lbl);

        let zoom_lbl = format!("{:.0}%", self.zoom * 100.0);
        let zw = (cr.text_extents(&zoom_lbl).map(|e| e.x_advance()).unwrap_or(28.0) + 16.0).ceil();
        let zx = pill_x - 6.0 - zw;
        draw_rrect(cr, zx, sy, zw, 20.0, 6.0);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.06); let _ = cr.fill();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.84);
        cr.move_to((zx + 8.0).round(), (sy + 13.5).round());
        let _ = cr.show_text(&zoom_lbl);
    }
}

#[no_mangle]
pub extern "C" fn rs_on_mods(mods: u32) { STATE.with(|c| if let Some(ref mut st) = *c.borrow_mut() { st.mods = mods; }); }

type Finish = Box<dyn FnOnce(&mut AppState) + Send>;
static DONE: std::sync::Mutex<Option<Finish>> = std::sync::Mutex::new(None);
static JOB: std::sync::Mutex<Option<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(None);
extern "C" { fn wl_wake(); fn wl_has_own_clipboard() -> i32; fn wl_set_clipboard_files(uri_list: *const std::os::raw::c_char, plain_text: *const std::os::raw::c_char, gnome_copied: *const std::os::raw::c_char); }

fn job_running() -> bool {
    JOB.lock().unwrap().as_ref().is_some_and(|j| !j.is_finished()) || DONE.lock().unwrap().is_some()
}

impl AppState {
    fn run_job(&mut self, label: &str, work: impl FnOnce() -> Finish + Send + 'static) {
        self.status_note = format!("{label}…");
        file_ops::CANCEL.store(false, Relaxed);
        file_ops::COPIED.store(0, Relaxed);
        file_ops::TOTAL.store(0, Relaxed);
        *JOB.lock().unwrap() = Some(std::thread::spawn(move || {
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            let ticker = std::thread::spawn(move || while rx.recv_timeout(std::time::Duration::from_millis(100)).is_err_and(|e| e == std::sync::mpsc::RecvTimeoutError::Timeout) { unsafe { wl_wake(); } });
            let finish = work();
            *DONE.lock().unwrap() = Some(finish);
            drop(tx);
            let _ = ticker.join();
            unsafe { wl_wake(); }
        }));
    }
    fn busy(&mut self) -> bool {
        let b = job_running();
        if b { self.status_note = "Still busy with the last task".into(); }
        b
    }
    fn start_job(&mut self, srcs: Vec<PathBuf>, dir: PathBuf, cut: bool) {
        if self.busy() { return; }
        self.run_job(if cut { "Moving" } else { "Copying" }, move || {
            file_ops::TOTAL.store(srcs.iter().map(|p| file_ops::size_of(p)).sum(), Relaxed);
            let (ops, errs) = file_ops::paste(&srcs, &dir, cut);
            Box::new(move |st: &mut AppState| {
                if cut && errs.is_empty() { st.clipboard = None; }
                let note = match errs.first() { Some(e) => format!("Done {}, failed {}: {}", ops.len(), errs.len(), e), None => format!("Done: {} item(s)", ops.len()) };
                if let Some(e) = errs.first() {
                    if e.to_lowercase().contains("permission denied") || e.to_lowercase().contains("operation not permitted") {
                        let op_flag = if cut { "mv -f" } else { "cp -rf" };
                        let src_args = srcs.iter().map(|p| format!("'{}'", p.to_string_lossy().replace('\'', "'\\''"))).collect::<Vec<_>>().join(" ");
                        let dst_arg = format!("'{}'", dir.to_string_lossy().replace('\'', "'\\''"));
                        st.pending_sudo_cmd = Some(format!("{} {} {}", op_flag, src_args, dst_arg));
                        st.input_mode = InputMode::RootPassword;
                        st.input_buf.clear();
                    } else {
                        st.modal_alert = Some(("Operation Warning".into(), e.clone()));
                    }
                }
                if !ops.is_empty() { st.undo_stack.push(ops); st.redo_stack.clear(); }
                st.reload(); st.status_note = note;
            })
        });
    }
    fn start_trash(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() || self.busy() { return; }
        self.run_job("Moving to Trash", move || {
            let result = file_ops::safe_trash(&paths);
            Box::new(move |st: &mut AppState| {
                st.reload();
                match result {
                    Ok(ops) => { st.status_note = format!("Moved {} item(s) to Trash", ops.len()); st.undo_stack.push(ops); st.redo_stack.clear(); }
                    Err(e) => st.status_note = e,
                }
            })
        });
    }
    fn history(&mut self, undo: bool) {
        if self.busy() { return; }
        let popped = if undo { self.undo_stack.pop() } else { self.redo_stack.pop() };
        let word = if undo { "Undo" } else { "Redo" };
        let Some(batch) = popped else { self.status_note = format!("Nothing to {}", word.to_lowercase()); return };
        self.run_job(word, move || {
            let result = if undo { file_ops::undo_batch(&batch) } else { file_ops::redo_batch(&batch) };
            Box::new(move |st: &mut AppState| {
                st.reload();
                let ok = result.is_ok();
                st.status_note = match result { Ok(n) => format!("{word}: {n} item(s)"), Err(e) => format!("{word} blocked: {e}") };
                if undo == ok { st.redo_stack.push(batch); } else { st.undo_stack.push(batch); }
            })
        });
    }
    fn perform_undo(&mut self) { self.history(true); }
    fn perform_redo(&mut self) { self.history(false); }
    fn finish_job(&mut self) { if let Ok(mut map) = dir_size_map().lock() { map.remove(self.cur_dir()); }
        let done = DONE.lock().unwrap().take();
        if let Some(finish) = done { finish(self); }
    }
    fn cancel_rect(&self) -> (f64, f64, f64, f64) { ((self.w as f64 - 360.0) * 0.5, self.h as f64 - 96.0, 360.0, 38.0) }
    fn draw_progress(&self, cr: &Context) {
        if !job_running() { return; }
        let (x, y, w, h) = self.cancel_rect();
        let (done, total) = (file_ops::COPIED.load(Relaxed), file_ops::TOTAL.load(Relaxed));
        let part = if total > 0 { (done as f64 / total as f64).min(1.0) } else { 0.0 };
        draw_rrect(cr, x, y, w, h, 11.0);
        cr.set_source_rgba(0.09, 0.11, 0.15, 0.96); let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.14); cr.set_line_width(1.0); let _ = cr.stroke();
        draw_rrect(cr, x + 12.0, y + h - 8.0, w - 24.0, 4.0, 2.0);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.10); let _ = cr.fill();
        if part > 0.0 {
            draw_rrect(cr, x + 12.0, y + h - 8.0, ((w - 24.0) * part).max(6.0), 4.0, 2.0);
            cr.set_source_rgba(0.32, 0.68, 1.0, 0.96); let _ = cr.fill();
        }
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.94); cr.set_font_size(10.6);
        let text = if total > 0 { format!("Working...  {:.0}%", part * 100.0) } else { "Working...".into() };
        cr.move_to(x + 14.0, y + 20.0); let _ = cr.show_text(&text);
        draw_rrect(cr, x + w - 72.0, y + 6.0, 60.0, 20.0, 6.0);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.10); let _ = cr.fill();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.88); cr.set_font_size(9.4);
        cr.move_to(x + w - 58.0, y + 19.0); let _ = cr.show_text("Cancel");
    }
    #[allow(dead_code)]
    fn type_to_jump(&mut self, ch: char) {
        let now = Instant::now();
        if self.typed_at.is_none_or(|t| now.duration_since(t).as_millis() > 800) { self.typed.clear(); }
        self.typed_at = Some(now);
        self.typed.extend(ch.to_lowercase());
        let found = self.filtered_indices.iter().copied().find(|&i| self.items[i].name.to_lowercase().starts_with(&self.typed));
        let Some(idx) = found else { return };
        self.selected.clear(); self.selected.insert(idx); self.anchor_idx = Some(idx);
        let (_, top, _, height) = self.main_rect();
        if let Some(&(_, _, y, _, h)) = self.item_rects().iter().find(|r| r.0 == idx) {
            self.scroll_left = if y < top { y - top - 8.0 } else if y + h > top + height { y + h - top - height + 8.0 } else { 0.0 };
        }
    }
    fn move_focus(&mut self, key: u32) {
        let rects = self.item_rects();
        if rects.is_empty() { return; }
        let cur = self.anchor_idx.filter(|i| self.selected.contains(i)).and_then(|i| rects.iter().position(|r| r.0 == i));
        let next = cur.map_or(0, |c| {
            if key == 0xff51 || key == 0xff53 { return if key == 0xff51 { c.saturating_sub(1) } else { (c + 1).min(rects.len() - 1) }; }
            let (cx, cy) = (rects[c].1, rects[c].2);
            let dir = if key == 0xff52 { -1.0 } else { 1.0 };
            rects.iter().enumerate().filter(|(_, r)| (r.2 - cy) * dir > 1.0)
                .min_by(|a, b| ((a.1.2 - cy).abs(), (a.1.1 - cx).abs()).partial_cmp(&((b.1.2 - cy).abs(), (b.1.1 - cx).abs())).unwrap_or(std::cmp::Ordering::Equal))
                .map_or(c, |(i, _)| i)
        });
        let (idx, _, y, _, h) = rects[next];
        self.selected.clear(); self.selected.insert(idx); self.anchor_idx = Some(idx);
        let (_, top, _, height) = self.main_rect();
        self.scroll_left = if y < top { y - top - 8.0 } else if y + h > top + height { y + h - top - height + 8.0 } else { 0.0 };
    }
    fn animate(&mut self) {
        let mut active = false;
        if self.scroll_left != 0.0 {
            let k = 1.0 - (-20.0 * self.dt).exp();
            let step = if self.scroll_left.abs() < 0.35 { self.scroll_left } else { self.scroll_left * k };
            self.scroll_y = (self.scroll_y + step).clamp(0.0, self.max_scroll);
            self.scroll_left -= step;
            active = true;
        }
        if self.drag_moving {
            let dk = 1.0 - (-38.0 * self.dt).exp();
            let dx = self.drag_cur.0 - self.drag_vis.0;
            let dy = self.drag_cur.1 - self.drag_vis.1;
            if dx.abs() > 0.2 || dy.abs() > 0.2 {
                self.drag_vis.0 += dx * dk;
                self.drag_vis.1 += dy * dk;
                active = true;
            } else {
                self.drag_vis = self.drag_cur;
            }
        }
        if active { unsafe { wl_request_redraw(); } }
    }
}

#[no_mangle]
pub extern "C" fn rs_render_frame(buf: *mut u8, width: i32, height: i32, stride: i32) {
    if buf.is_null() || width <= 0 || height <= 0 { return; }
    let slice = unsafe { std::slice::from_raw_parts_mut(buf, (stride as usize) * (height as usize)) };
    if let Ok(surf) = ImageSurface::create_for_data(slice, Format::ARgb32, width, height, stride) {
        if let Ok(cr) = Context::new(&surf) {
            STATE.with(|c| if let Some(ref mut st) = *c.borrow_mut() { st.w = width; st.h = height; if DEVICES.swap(false, Relaxed) { st.check_hotplug_refresh(); } st.finish_job(); st.load_thumbs(); st.animate(); st.render(&cr); st.draw_disk(&cr); st.draw_tooltip(&cr); st.draw_progress(&cr); });
        }
    }
}

#[no_mangle]
pub extern "C" fn rs_on_pointer_leave() {
    // External drags are started before pointer leave, while Wayland still
    // accepts the original button serial. Never start one from this callback.
}

#[no_mangle]
pub extern "C" fn rs_on_pointer_move(x: f64, y: f64) {
    STATE.with(|c| if let Some(ref mut st) = *c.borrow_mut() {
        st.ptr_x = x; st.ptr_y = y;
        if st.dragging_opacity {
            let (sx, _, sw, _) = st.settings_rect();
            st.theme.opacity = 0.30 + ((x - (sx + 16.0)) / (sw - 32.0)).clamp(0.0, 1.0) * 0.70;
            unsafe { wl_request_redraw(); } return;
        }
        if st.dragging_scrollbar {
            let (_, my, _, mh) = st.main_rect();
            let ratio = ((y - (my + 10.0)) / (mh - 20.0).max(1.0)).clamp(0.0, 1.0);
            st.scroll_y = ratio * st.max_scroll;
            st.scroll_left = 0.0;
            unsafe { wl_request_redraw(); } return;
        }
        if let Some((cx, cy, _)) = st.ctx_menu {
            let citems = st.ctx_items();
            let (pw, row_h, pad) = (196.0, 26.0, 5.0);
            let total_h = (citems.len() as f64) * row_h + pad * 2.0;
            let (px, py) = (cx.min(st.w as f64 - pw - 12.0).max(12.0), cy.min(st.h as f64 - total_h - 12.0).max(12.0));
            st.hover_ctx = if x >= px + 5.0 && x <= px + pw - 5.0 && y >= py + pad && y <= py + total_h - pad {
                let slot = ((y - py - pad) / row_h) as usize;
                if slot < citems.len() { Some(slot) } else { None }
            } else { None };
            unsafe { wl_request_redraw(); } return;
        }
        if let Some(pidx) = st.drag_pending_item {
            if (x - st.drag_start.0).hypot(y - st.drag_start.1) > 16.0 && st.drag_press_time.map(|t| t.elapsed().as_millis() >= 160).unwrap_or(false) {
                st.drag_moving = true; st.drag_vis = (x, y); st.drag_pending_item = None;
                if !st.selected.contains(&pidx) { st.selected.clear(); st.selected.insert(pidx); }
            }
        }
        if st.drag_moving {
            st.drag_cur = (x, y);
            st.drop_target_item = None;
            st.drop_target_place = None;

            // Keep internal folder/sidebar drops in Rust. Hand off to Wayland
            // just before the pointer reaches the window edge, while the
            // originating button serial and pointer focus are still valid.
            let (mx, my, mw, mh) = st.main_rect();
            let edge = 12.0;
            let outside_box = x <= edge || y <= edge || x >= st.w as f64 - edge || y >= st.h as f64 - edge;
            if outside_box {
                let uris: Vec<String> = st.selected.iter()
                    .filter_map(|&i| st.items.get(i).map(|it| encode_file_uri(&it.path)))
                    .collect();
                if !uris.is_empty() {
                    let payload = uris.join("\r\n") + "\r\n";
                    if let Ok(c_str) = std::ffi::CString::new(payload) {
                        let started = unsafe { wl_start_external_drag(c_str.as_ptr()) };
                        if started != 0 {
                            st.drag_moving = false;
                            st.dragging = false;
                            st.drop_target_item = None;
                            st.drop_target_place = None;
                            unsafe { wl_request_redraw(); }
                            return;
                        }
                    }
                }
            }
            if x >= 14.0 && x <= 238.0 && y >= 156.0 {
                let mut sy = 166.0;
                let (mut dq, mut db, mut dpc) = (false, false, false);
                for (i, pl) in st.places.iter().enumerate() {
                    if !pl.is_drive && pl.sub_badge != "BMK" && !dq { sy += 18.0; dq = true; }
                    if !pl.is_drive && pl.sub_badge == "BMK" && !db { sy += 30.0; db = true; }
                    if pl.is_drive && !dpc { sy += 32.0; dpc = true; }
                    let row_h = 32.0;
                    if y >= sy && y <= sy + row_h && pl.path.is_some() { st.drop_target_place = Some(i); break; }
                    sy += row_h + 2.0;
                }
            } else if x >= mx && x <= mx + mw && y >= my && y <= my + mh {
                for &(item_idx, ix, iy, iw, ih) in &st.drag_rects_cache {
                    if (st.grid_mode || iy >= my + 28.0) && x >= ix && x <= ix + iw && y >= iy && y <= iy + ih {
                        if st.items.get(item_idx).map(|it| it.is_dir).unwrap_or(false) && !st.selected.contains(&item_idx) {
                            st.drop_target_item = Some(item_idx);
                        }
                        break;
                    }
                }
            }
            unsafe { wl_request_redraw(); } return;
        }
        if st.dragging {
            st.drag_cur = (x, y);
            let (rx0, ry0, rx1, ry1) = (st.drag_start.0.min(x), st.drag_start.1.min(y), st.drag_start.0.max(x), st.drag_start.1.max(y));
            if (st.mods & 3) == 0 { st.selected.clear(); }
            for &(item_idx, ix, iy, iw, ih) in &st.drag_rects_cache {
                if ix + iw >= rx0 && ix <= rx1 && iy + ih >= ry0 && iy <= ry1 { st.selected.insert(item_idx); }
            }
            unsafe { wl_request_redraw(); } return;
        }
        if st.show_term_menu {
            let (tx, ty, tw, th) = (294.0, 122.0, 176.0, (st.installed_terms.len() as f64) * 28.0 + 10.0);
            st.hover_term = if x >= tx && x <= tx + tw && y >= ty + 5.0 && y <= ty + th - 5.0 { Some(((y - ty - 5.0) / 28.0) as usize) } else { None };
        }
        let wf = st.w as f64;
        st.hover_dot = [wf - 74.0, wf - 54.0, wf - 34.0].iter().position(|&dx| (x - dx).hypot(y - 34.0) <= 9.0);
        st.hover_nav = st.nav_buttons().iter().position(|&(bx, by, bw, bh, _)| x >= bx && x <= bx + bw && y >= by && y <= by + bh);
        st.hover_cmd = st.cmd_buttons().iter().position(|&(bx, by, bw, bh, _)| x >= bx && x <= bx + bw && y >= by && y <= by + bh);
        st.hover_tab = None; st.hover_tab_close = None;
        if y >= 14.0 && y <= 50.0 {
            let mut tx = 20.0;
            for i in 0..st.tabs.len() {
                if x >= tx + 152.0 && x <= tx + 174.0 && y >= 14.0 && y <= 34.0 { st.hover_tab_close = Some(i); break; }
                if x >= tx && x <= tx + 176.0 { st.hover_tab = Some(i); break; }
                tx += 182.0;
            }
            if st.hover_tab.is_none() && st.hover_tab_close.is_none() && st.tabs.len() < 5 && x >= tx && x <= tx + 28.0 { st.hover_tab = Some(99); }
        }
        st.hover_place = if x >= 20.0 && x <= 228.0 && y >= 166.0 {
            let mut sy = 166.0;
            let (mut dq, mut db, mut dpc, mut fp) = (false, false, false, None);
            for (i, pl) in st.places.iter().enumerate() {
                if !pl.is_drive && pl.sub_badge != "BMK" && !dq { sy += 18.0; dq = true; }
                if !pl.is_drive && pl.sub_badge == "BMK" && !db { sy += 30.0; db = true; }
                if pl.is_drive && !dpc { sy += 32.0; dpc = true; }
                let row_h = 32.0;
                if y >= sy && y <= sy + row_h { fp = Some(i); break; }
                sy += row_h + 2.0;
            }
            fp
        } else { None };
        let (mx, my, mw, mh) = st.main_rect();
        let prev_hover = (st.hover_dot, st.hover_nav, st.hover_cmd, st.hover_tab, st.hover_tab_close, st.hover_place, st.hover_item, st.hover_term);
        if st.drag_rects_cache.is_empty() { st.drag_rects_cache = st.item_rects(); }
        st.hover_item = if x >= mx && x <= mx + mw && y >= my && y <= my + mh { st.drag_rects_cache.iter().copied().find(|&(_, ix, iy, iw, ih)| (st.grid_mode || iy >= my + 28.0) && x >= ix && x <= ix + iw && y >= iy && y <= iy + ih).map(|(idx, _, _, _, _)| idx) } else { None };
        let new_hover = (st.hover_dot, st.hover_nav, st.hover_cmd, st.hover_tab, st.hover_tab_close, st.hover_place, st.hover_item, st.hover_term);
        if new_hover != prev_hover {
            unsafe { wl_request_redraw(); }
        }
    });
}

#[no_mangle]
pub extern "C" fn rs_on_pointer_button(button: u32, state: u32, x: f64, y: f64) {
    STATE.with(|c| if let Some(ref mut st) = *c.borrow_mut() {
        st.ptr_x = x; st.ptr_y = y;
        let (mx_b, my_b, mw_b, mh_b) = st.main_rect();
        if x >= mx_b && x <= mx_b + mw_b && y >= my_b && y <= my_b + mh_b {
            if st.drag_rects_cache.is_empty() { st.drag_rects_cache = st.item_rects(); }
            st.hover_item = st.drag_rects_cache.iter().copied().find(|&(_, ix, iy, iw, ih)| (st.grid_mode || iy >= my_b + 28.0) && x >= ix && x <= ix + iw && y >= iy && y <= iy + ih).map(|(idx, _, _, _, _)| idx);
        } else {
            st.hover_item = None;
        }
        if state != 1 {
            if button == 0x110 {
                if st.dragging_opacity { st.dragging_opacity = false; st.theme.save(); }
                st.dragging_scrollbar = false;
                if let Some(i) = st.drag_pending_item.take() { if st.mods & 3 == 0 { st.selected.clear(); st.selected.insert(i); } }
                if st.drag_moving {
                    if st.drop_target_item.is_none() && st.drop_target_place.is_none() { st.status_note = "Not moved: drop onto a folder or a sidebar place".into(); }
                    let target_opt = st.drop_target_item
                        .and_then(|di| st.items.get(di).map(|it| it.path.clone()))
                        .or_else(|| st.drop_target_place.and_then(|pi| st.places.get(pi).and_then(|pl| pl.path.clone())));
                    if let Some(target_dir) = target_opt {
                        let srcs: Vec<PathBuf> = st.selected.iter().filter_map(|&i| st.items.get(i).map(|it| it.path.clone())).collect();
                        st.start_job(srcs, target_dir, true);
                    }
                    st.drag_moving = false; st.drop_target_item = None; st.drop_target_place = None;
                }
                st.dragging = false;  unsafe { wl_request_redraw(); }
            }
            return;
        }
        if button == 0x110 && job_running() {
            let (cx, cy, cw, ch) = st.cancel_rect();
            if x >= cx && x <= cx + cw && y >= cy && y <= cy + ch { file_ops::CANCEL.store(true, Relaxed); return; }
        }
        if st.input_mode == InputMode::AddressPath { st.input_mode = InputMode::None; st.input_buf.clear(); unsafe { wl_request_redraw(); } }
        if let Some((cx, cy, target)) = st.ctx_menu {
            let citems = st.ctx_items();
            let (pw, row_h, pad) = (196.0, 26.0, 5.0);
            let total_h = (citems.len() as f64) * row_h + pad * 2.0;
            let (px, py) = (cx.min(st.w as f64 - pw - 12.0).max(12.0), cy.min(st.h as f64 - total_h - 12.0).max(12.0));
            st.ctx_menu = None;
            if button == 0x110 && x >= px + 5.0 && x <= px + pw - 5.0 && y >= py + pad && y <= py + total_h - pad {
                let slot = ((y - py - pad) / row_h) as usize;
                if let Some(&act) = citems.get(slot) { st.execute_action(act, target); }
            }
            unsafe { wl_request_redraw(); } return;
        }
        if button == 0x111 && x >= 14.0 && x <= 238.0 && y >= 156.0 { if let Some(pi) = st.hover_place { st.ctx_menu = Some((x, y, CtxTarget::SidebarPlace(pi))); unsafe { wl_request_redraw(); } } return; }
        if button == 0x113 { if let Some(p) = st.tabs[st.active_tab].history.pop() { let cur = st.cur_dir().clone(); st.tabs[st.active_tab].forward.push(cur); st.navigate(p, false); unsafe { wl_request_redraw(); } } return; }
        if button == 0x114 { if let Some(n) = st.tabs[st.active_tab].forward.pop() { let cur = st.cur_dir().clone(); st.tabs[st.active_tab].history.push(cur); st.navigate(n, false); unsafe { wl_request_redraw(); } } return; }
        if button == 0x112 {
            if let Some(ti) = st.hover_tab { if ti < st.tabs.len() && st.tabs.len() > 1 { st.tabs.remove(ti); if st.active_tab >= st.tabs.len() { st.active_tab = st.tabs.len() - 1; } st.reload(); unsafe { wl_request_redraw(); } } return; }
            if let Some(pi) = st.hover_place { st.open_place(pi, true); unsafe { wl_request_redraw(); } return; }
            if let Some(hi) = st.hover_item { st.selected.clear(); st.selected.insert(hi); st.execute_action("Open in New Tab", CtxTarget::MainItem(Some(hi))); unsafe { wl_request_redraw(); } return; }
        }
        if button == 0x110 {
            if let Some(target_p) = st.open_with_path.clone() {
    let (mw, mh) = (400.0, 404.0);
    let (mx, my) = ((st.w as f64 - mw) * 0.5, (st.h as f64 - mh) * 0.5);
    if x >= mx + 16.0 && x <= mx + mw - 78.0 && y >= my + 38.0 && y <= my + 68.0 {
        st.input_mode = InputMode::OpenWithCmd;
        unsafe { wl_request_redraw(); } return;
    }
    if x >= mx + mw - 70.0 && x <= mx + mw - 16.0 && y >= my + 38.0 && y <= my + 68.0 {
        let custom = st.input_buf.trim().to_string();
        if !custom.is_empty() {
            let cmd_line = format!("{} \"$1\"", custom);
            let _ = Command::new("setsid").args(["-f", "sh", "-c", &cmd_line, "sh", &target_p.to_string_lossy()]).spawn();
            st.status_note = format!("Launched {}", custom);
            st.open_with_path = None; st.input_mode = InputMode::None; st.input_buf.clear();
        }
        unsafe { wl_request_redraw(); } return;
    }
    if x >= mx + 16.0 && x <= mx + mw - 100.0 && y >= my + mh - 40.0 && y <= my + mh - 10.0 {
        st.open_with_default = !st.open_with_default;
        unsafe { wl_request_redraw(); } return;
    }
    let q_low = st.input_buf.trim().to_lowercase();
    let filtered: Vec<(String, String, String)> = st.open_with_apps.iter()
        .filter(|(n, e, _)| q_low.is_empty() || n.to_lowercase().contains(&q_low) || e.to_lowercase().contains(&q_low))
        .cloned().collect();
    let start = st.open_with_scroll.min(filtered.len().saturating_sub(1));
    for (vi, (app_name, app_exec, desktop_id)) in filtered.iter().skip(start).take(9).enumerate() {
        let ry = my + 76.0 + (vi as f64) * 30.0;
        if x >= mx + 16.0 && x <= mx + mw - 24.0 && y >= ry && y <= ry + 27.0 {
            if st.open_with_default && !desktop_id.is_empty() {
                if let Ok(mo) = Command::new("xdg-mime").args(["query", "filetype", &target_p.to_string_lossy()]).output() {
                    let mime = String::from_utf8_lossy(&mo.stdout).trim().to_string();
                    if !mime.is_empty() { let _ = Command::new("xdg-mime").args(["default", desktop_id, &mime]).status(); }
                }
            }
            let cmd_line = format!("{} \"$1\"", app_exec);
            let _ = Command::new("setsid").args(["-f", "sh", "-c", &cmd_line, "sh", &target_p.to_string_lossy()]).spawn();
            st.status_note = if st.open_with_default { format!("Default set to {}", app_name) } else { format!("Opened with {}", app_name) };
            st.open_with_path = None; st.input_mode = InputMode::None; st.input_buf.clear();
            unsafe { wl_request_redraw(); } return;
        }
    }
    if x < mx || x > mx + mw || y < my || y > my + mh || (x >= mx + mw - 88.0 && y >= my + mh - 38.0) {
        st.open_with_path = None; st.input_mode = InputMode::None; st.input_buf.clear();
    }
    unsafe { wl_request_redraw(); } return;
}
if st.modal_alert.is_some() { st.modal_alert = None; unsafe { wl_request_redraw(); } return; }
            if st.show_properties { st.show_properties = false; unsafe { wl_request_redraw(); } return; }
            if st.chooser.active && y >= st.h as f64 - 84.0 && y <= st.h as f64 - 42.0 {
                let wf = st.w as f64;
                if x >= wf - 190.0 && x <= wf - 102.0 { st.chooser_confirm(); } else if x >= wf - 94.0 && x <= wf - 12.0 { st.chooser_cancel(); } else if x >= 84.0 && x < wf - 198.0 { st.input_mode = InputMode::PickerFilename; }
                unsafe { wl_request_redraw(); } return;
            }
            if st.input_mode == InputMode::Rename { st.commit_rename(); }
            if st.show_term_menu {
                let (tx, ty, tw, th) = (294.0, 122.0, 176.0, (st.installed_terms.len() as f64) * 28.0 + 10.0);
                st.show_term_menu = false;
                if x >= tx && x <= tx + tw && y >= ty + 5.0 && y <= ty + th - 5.0 {
                    if let Some(tname) = st.installed_terms.get(((y - ty - 5.0) / 28.0) as usize).cloned() {
                        st.theme.preferred_term = tname.clone(); st.theme.save();
                        spawn_terminal_in(st.cur_dir(), &tname, &st.installed_terms);
                        st.status_note = format!("Opened in {}", tname);
                    }
                    unsafe { wl_request_redraw(); } return;
                }
            }
            if st.show_settings {
                let (sx, sy, sw, sh) = st.settings_rect();
                if x >= sx && x <= sx + sw && y >= sy && y <= sy + sh {
                    if y >= sy + 50.0 && y <= sy + 76.0 { st.theme.opacity = 0.30 + ((x - (sx + 16.0)) / (sw - 32.0)).clamp(0.0, 1.0) * 0.70; st.dragging_opacity = true; st.theme.save(); }
                    else if y >= sy + 98.0 && y <= sy + 132.0 { for ti in 0..6 { if (x - (sx + 26.0 + (ti as f64) * 39.0)).abs() <= 15.0 { st.theme.bg_preset = ti; st.theme.save(); } } }
                    else if y >= sy + 172.0 && y <= sy + 206.0 {
                        for fi in 0..6 { if (x - (sx + 26.0 + (fi as f64) * 39.0)).abs() <= 16.0 {
                            let mut cnt = 0; let sel_copy: Vec<usize> = st.selected.iter().copied().collect();
                            for idx in sel_copy { if let Some(it) = st.items.get(idx) { if it.is_dir { st.theme.set_folder_color(&it.path, fi); cnt += 1; } } }
                            if cnt == 0 { st.theme.folder_colors.clear(); }
                            st.theme.default_folder_color = fi; st.theme.save();
                        } }
                    }
                    else if y >= sy + 206.0 && y <= sy + 234.0 { st.theme.default_folder_color = 0; st.theme.folder_colors.clear(); st.theme.save(); }
                    else if y >= sy + 242.0 && y <= sy + 272.0 { st.show_hidden = !st.show_hidden; st.reload(); }
                    else if y >= sy + 278.0 && y <= sy + 310.0 { st.show_preview = !st.show_preview; }
                    else if y >= sy + 340.0 && y <= sy + 378.0 {
                        for fi in 0..5usize {
                            let bx = sx + 16.0 + (fi as f64) * 50.0;
                            if x >= bx && x <= bx + 44.0 { st.type_filter = fi; st.scroll_y = 0.0; st.apply_filter(); break; }
                        }
                    }
                    else if y >= sy + 402.0 && y <= sy + 440.0 {
                        for si in 0..3usize {
                            let bx = sx + 16.0 + (si as f64) * 82.0;
                            if x >= bx && x <= bx + 76.0 { st.sidebar_mode = si; st.drag_rects_cache.clear(); break; }
                        }
                    }
                    unsafe { wl_request_redraw(); } return;
                } else if st.hover_cmd != Some(9) { st.show_settings = false; }
            }
            if let Some(di) = st.hover_dot { match di { 0 => st.show_preview = !st.show_preview, 1 => st.selected.clear(), _ => unsafe { wl_request_close(); } } unsafe { wl_request_redraw(); } return; }
            if let Some(ci) = st.hover_tab_close {
                if st.tabs.len() > 1 { st.tabs.remove(ci); if st.active_tab >= st.tabs.len() { st.active_tab = st.tabs.len() - 1; } st.reload(); unsafe { wl_request_redraw(); } }
                else { unsafe { wl_request_close(); } }
                return;
            }
            if let Some(ti) = st.hover_tab { if ti == 99 && st.tabs.len() < 5 { let d = st.cur_dir().clone(); st.tabs.push(FolderTab { dir: d, history: Vec::new(), forward: Vec::new() }); st.active_tab = st.tabs.len() - 1; st.reload(); } else if ti < st.tabs.len() { st.active_tab = ti; st.reload(); } unsafe { wl_request_redraw(); } return; }
            if let Some(ni) = st.hover_nav { match ni { 0 => if let Some(p) = st.tabs[st.active_tab].history.pop() { let cur = st.cur_dir().clone(); st.tabs[st.active_tab].forward.push(cur); st.navigate(p, false); }, 1 => if let Some(n) = st.tabs[st.active_tab].forward.pop() { let cur = st.cur_dir().clone(); st.tabs[st.active_tab].history.push(cur); st.navigate(n, false); }, 2 => if let Some(par) = st.cur_dir().parent().map(|p| p.to_path_buf()) { st.navigate(par, true); }, _ => { st.places = scan_places_and_drives(&st.theme.pinned_folders, &st.theme.bookmarks); st.reload(); } } unsafe { wl_request_redraw(); } return; }
            let wf = st.w as f64;
            if x >= wf - 272.0 && x < wf - 238.0 && y >= 50.0 && y <= 84.0 {
                let k = UiThemeConfig::clean_key(st.cur_dir());
                if let Some(pos) = st.theme.bookmarks.iter().position(|b| b == &k) { st.theme.bookmarks.remove(pos); } else { st.theme.bookmarks.push(k); }
                st.theme.save(); st.places = scan_places_and_drives(&st.theme.pinned_folders, &st.theme.bookmarks); unsafe { wl_request_redraw(); } return;
            }
            if x >= 166.0 && x < wf - 272.0 && y >= 52.0 && y <= 88.0 { st.input_mode = InputMode::AddressPath; st.input_buf = st.cur_dir().display().to_string(); unsafe { wl_request_redraw(); } return; }
            if x >= wf - 232.0 && x <= wf - 12.0 && y >= 50.0 && y <= 84.0 { st.input_mode = InputMode::Filter; st.input_buf.clear(); unsafe { wl_request_redraw(); } return; }

if let Some(ci) = st.hover_cmd { let t = CtxTarget::MainItem(st.selected.iter().next().copied()); match ci { 0 => st.execute_action("New Folder", t), 1 => st.execute_action("Cut", t), 2 => st.execute_action("Copy", t), 3 => st.execute_action("Paste", t), 4 => st.execute_action("Rename (F2)", t), 5 => st.execute_action("Move to Trash", t), 6 => { st.show_term_menu = !st.show_term_menu; st.show_settings = false; }, 7 => { st.grid_mode = !st.grid_mode; st.scroll_y = 0.0; st.drag_rects_cache.clear(); } 8 => { st.show_preview = !st.show_preview; st.drag_rects_cache.clear(); }, 9 => { st.show_settings = !st.show_settings; st.show_term_menu = false; }, _ => {} } unsafe { wl_request_redraw(); } return; }
if st.sidebar_mode != 1 && x >= 18.0 && x <= 230.0 && y >= 156.0 && y <= st.h as f64 - 48.0 {
    let mut sy_c = 166.0;
    let (mut dq_c, mut db_c) = (false, false);
    for pl in &st.places {
        if !pl.is_drive && pl.sub_badge != "BMK" && !dq_c {
            if y >= sy_c - 4.0 && y <= sy_c + 20.0 {
                st.quick_access_view = !st.quick_access_view;
                if st.quick_access_view { st.this_pc_view = false; }
                unsafe { wl_request_redraw(); }
                return;
            }
            sy_c += 26.0;
            dq_c = true;
        }
        if !pl.is_drive && pl.sub_badge == "BMK" && !db_c { sy_c += 34.0; db_c = true; }
        if pl.is_drive {
            sy_c += 14.0;
            if y >= sy_c - 4.0 && y <= sy_c + 20.0 {
                st.this_pc_view = !st.this_pc_view;
                if st.this_pc_view { st.quick_access_view = false; }
                unsafe { wl_request_redraw(); }
                return;
            }
            break;
        }
        sy_c += 34.0;
    }
}
if let Some(pi) = st.hover_place { st.open_place(pi, false); unsafe { wl_request_redraw(); } return; }
}
let (mx, my, mw, mh) = st.main_rect();
if x >= mx && x <= mx + mw && y >= my && y <= my + mh {
if st.quick_access_view && button == 0x110 {
    let shortcuts: Vec<(usize, _)> = st.places.iter().cloned().enumerate().filter(|(_, p)| !p.is_drive).collect();
    let (card_w, card_h, gap) = (122.0, 102.0, 12.0);
    let cols = (((mw - 36.0 + gap) / (card_w + gap)).floor() as usize).max(1);
    for (idx, (pi, _pl)) in shortcuts.iter().enumerate() {
        let cx = mx + 18.0 + ((idx % cols) as f64) * (card_w + gap);
        let cy = my + 44.0 + ((idx / cols) as f64) * (card_h + gap);
        if x >= cx && x <= cx + card_w && y >= cy && y <= cy + card_h {
            st.open_place(*pi, false);
            unsafe { wl_request_redraw(); }
            return;
        }
    }
}
if st.this_pc_view && button == 0x110 {
    let drives: Vec<(usize, _)> = st.places.iter().cloned().enumerate().filter(|(_, p)| p.is_drive).collect();
    let (card_w, card_h, gap) = (276.0, 76.0, 14.0);
    let cols = (((mw - 40.0 + gap) / (card_w + gap)).floor() as usize).max(1);
    for (idx, (pi, _pl)) in drives.iter().enumerate() {
        let cx = mx + 20.0 + ((idx % cols) as f64) * (card_w + gap);
        let cy = my + 44.0 + ((idx / cols) as f64) * (card_h + gap);
        if x >= cx && x <= cx + card_w && y >= cy && y <= cy + card_h {
            st.open_place(*pi, false);
            unsafe { wl_request_redraw(); }
            return;
        }
    }
}
if button == 0x111 {
if let Some(hi) = st.hover_item { if !st.selected.contains(&hi) { st.selected.clear(); st.selected.insert(hi); } } else { st.selected.clear(); }
st.ctx_menu = Some((x, y, CtxTarget::MainItem(st.hover_item))); unsafe { wl_request_redraw(); } return;
}
if button == 0x110 {
if st.max_scroll > 0.0 && x >= mx + mw - 14.0 && x <= mx + mw {
    st.dragging_scrollbar = true;
    let ratio = ((y - (my + 10.0)) / (mh - 20.0).max(1.0)).clamp(0.0, 1.0);
    st.scroll_y = ratio * st.max_scroll;
    st.scroll_left = 0.0;
    unsafe { wl_request_redraw(); } return;
}
let (ctrl, shift) = ((st.mods & 1) != 0, (st.mods & 2) != 0);
if let Some(hi) = st.hover_item {
let now = Instant::now();
let dbl = !ctrl && !shift && st.last_click_idx == Some(hi) && st.last_click_time.map(|t| now.duration_since(t).as_millis() < 420).unwrap_or(false);
st.last_click_idx = Some(hi); st.last_click_time = Some(now);
if ctrl { if st.selected.contains(&hi) { st.selected.remove(&hi); } else { st.selected.insert(hi); } st.anchor_idx = Some(hi); }
else if shift {
if let Some(anc) = st.anchor_idx {
if let (Some(a), Some(b)) = (st.filtered_indices.iter().position(|&v| v == anc), st.filtered_indices.iter().position(|&v| v == hi)) {
st.selected.clear(); let (lo, hi_p) = if a <= b { (a, b) } else { (b, a) };
for &idx in &st.filtered_indices[lo..=hi_p] { st.selected.insert(idx); }
}
} else { st.selected.clear(); st.selected.insert(hi); st.anchor_idx = Some(hi); }
} else { if !st.selected.contains(&hi) { st.selected.clear(); st.selected.insert(hi); } st.anchor_idx = Some(hi); st.drag_pending_item = Some(hi); st.drag_press_time = Some(Instant::now()); st.drag_start = (x, y); st.drag_cur = (x, y); st.drag_rects_cache = st.item_rects(); }
if dbl { st.drag_pending_item = None; st.execute_action("Open", CtxTarget::MainItem(Some(hi))); }
} else { if !ctrl && !shift { st.selected.clear(); } st.dragging = true; st.drag_start = (x, y); st.drag_cur = (x, y); st.drag_rects_cache = st.item_rects(); }
unsafe { wl_request_redraw(); }
}
}
});
}
#[no_mangle]
pub extern "C" fn rs_on_scroll(dy: f64) {
    STATE.with(|c| if let Some(ref mut st) = *c.borrow_mut() {
        if st.open_with_path.is_some() {
            let max_s = st.open_with_apps.len().saturating_sub(9);
            if dy > 0.0 { st.open_with_scroll = (st.open_with_scroll + 2).min(max_s); }
            else if dy < 0.0 { st.open_with_scroll = st.open_with_scroll.saturating_sub(2); }
            unsafe { wl_request_redraw(); } return;
        }
        if st.mods & 1 != 0 { st.set_zoom(st.zoom - 0.1 * dy.signum()); } else { st.scroll_left += dy * 3.8; }
        st.drag_rects_cache.clear(); unsafe { wl_request_redraw(); }
    });
}
#[no_mangle]
pub extern "C" fn rs_on_key(keysym: u32, utf32: u32, mods: u32) {
    let ctrl = (mods & 1) != 0;
    STATE.with(|c| if let Some(ref mut st) = *c.borrow_mut() {
        st.mods = mods;
        if st.input_mode != InputMode::None {
            if st.input_mode == InputMode::Rename {
                let mut chs: Vec<char> = st.input_buf.chars().collect();
                if keysym == 0xff1b || utf32 == 27 {
                    st.input_mode = InputMode::None; st.input_buf.clear(); st.rename_idx = None;
                } else if keysym == 0xff0d || keysym == 0xff8d || utf32 == 13 || utf32 == 10 {
                    st.commit_rename();
                } else if keysym == 0xff51 {
                    st.rename_sel_all = false; if st.rename_cursor > 0 { st.rename_cursor -= 1; }
                } else if keysym == 0xff53 {
                    st.rename_sel_all = false; if st.rename_cursor < chs.len() { st.rename_cursor += 1; }
                } else if keysym == 0xff08 || keysym == 0xffff || utf32 == 8 || utf32 == 127 {
                    if st.rename_sel_all || ctrl { chs.clear(); st.rename_cursor = 0; st.rename_sel_all = false; }
                    else if st.rename_cursor > 0 { chs.remove(st.rename_cursor - 1); st.rename_cursor -= 1; }
                    st.input_buf = chs.into_iter().collect();
                } else if (keysym == 0x0061 || keysym == 0x0041) && ctrl {
                    st.rename_sel_all = true; st.rename_cursor = chs.len();
                } else if ctrl && (keysym == 0x0076 || keysym == 0x0056) {
                if let Ok(out) = Command::new("wl-paste").arg("-n").output() {
                    let clip = String::from_utf8_lossy(&out.stdout).replace(['\n', '\r'], "");
                    if st.input_mode == InputMode::PickerFilename { st.chooser.filename_buf.push_str(&clip); }
                    else { st.input_buf.push_str(&clip); if st.input_mode == InputMode::Filter { st.apply_filter(); } }
                }
            } else if ctrl && (keysym == 0x0063 || keysym == 0x0043) {
                let txt = if st.input_mode == InputMode::PickerFilename { st.chooser.filename_buf.clone() } else { st.input_buf.clone() };
                let _ = Command::new("wl-copy").arg(&txt).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            } else if !ctrl && utf32 >= 0x20 && utf32 != 127 {
                    if let Some(ch) = char::from_u32(utf32) {
                        if ch != '/' {
                            if st.rename_sel_all { chs.clear(); st.rename_cursor = 0; st.rename_sel_all = false; }
                            let p = st.rename_cursor.min(chs.len());
                            chs.insert(p, ch); st.rename_cursor = p + 1;
                            st.input_buf = chs.into_iter().collect();
                        }
                    }
                }
                unsafe { wl_request_redraw(); } return;
            }
            if keysym == 0xff1b || utf32 == 27 {
                st.input_mode = InputMode::None; st.input_buf.clear(); st.apply_filter();
            } else if keysym == 0xff08 || keysym == 0xffff || utf32 == 8 || utf32 == 127 {
                if ctrl {
                    if st.input_mode == InputMode::PickerFilename { st.chooser.filename_buf.clear(); }
                    else { st.input_buf.clear(); if st.input_mode == InputMode::Filter { st.apply_filter(); } }
                } else if st.input_mode == InputMode::PickerFilename {
                    st.chooser.filename_buf.pop();
                } else {
                    st.input_buf.pop();
                    if st.input_mode == InputMode::Filter { st.apply_filter(); }
                }
            } else if keysym == 0xff0d || keysym == 0xff8d || utf32 == 13 || utf32 == 10 {
                let (mode, val) = (st.input_mode, st.input_buf.trim().to_string());
                st.input_mode = InputMode::None; st.input_buf.clear();
                if mode == InputMode::PickerFilename { st.chooser_confirm(); }
                else if mode == InputMode::AddressPath && !val.is_empty() {
                    let expanded = if val == "~" {
                        env::var("HOME").unwrap_or_else(|_| "/".into())
                    } else if let Some(rest) = val.strip_prefix("~/") {
                        format!("{}/{}", env::var("HOME").unwrap_or_default(), rest)
                    } else {
                        val
                    };
                    let p = PathBuf::from(&expanded);
                    if p.is_dir() { st.navigate(p, true); }
                    else { st.status_note = format!("Path not found: {}", expanded); }
                } else if mode == InputMode::NewFolder && !val.is_empty() {
                    let _ = fs::create_dir_all(st.cur_dir().join(&val)); st.reload();
                } else if mode == InputMode::ArchivePassword {
                    if let Some(it) = st.selected.iter().next().and_then(|&i| st.items.get(i).cloned()) {
                        let cur = st.cur_dir().clone();
                        st.start_extract(it.path, cur, Some(val));
                    }
                } else if mode == InputMode::OpenWithCmd {
    if let Some(target_p) = st.open_with_path.take() {
        let q_low = val.to_lowercase();
        let matched = st.open_with_apps.iter()
            .find(|(n, e, _)| !q_low.is_empty() && (n.to_lowercase().contains(&q_low) || e.to_lowercase().contains(&q_low)))
            .cloned();
        let (cmd_to_run, did) = match matched {
            Some((_, e, d)) => (e, d),
            None => (val, String::new()),
        };
        if !cmd_to_run.is_empty() {
            if st.open_with_default && !did.is_empty() {
                if let Ok(mo) = Command::new("xdg-mime").args(["query", "filetype", &target_p.to_string_lossy()]).output() {
                    let mime = String::from_utf8_lossy(&mo.stdout).trim().to_string();
                    if !mime.is_empty() { let _ = Command::new("xdg-mime").args(["default", &did, &mime]).status(); }
                }
            }
            let cmd_line = format!("{} \"$1\"", cmd_to_run);
            let _ = Command::new("setsid").args(["-f", "sh", "-c", &cmd_line, "sh", &target_p.to_string_lossy()]).spawn();
            st.status_note = format!("Launched {}", cmd_to_run);
        }
    }
} else if mode == InputMode::RootPassword {
                    if let Some(cmd_str) = st.pending_sudo_cmd.take() {
                        use std::io::Write;
                        let child = Command::new("sudo").args(["-S", "sh", "-c", &cmd_str])
                            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).spawn();
                        if let Ok(mut ch) = child {
                            if let Some(mut stdin) = ch.stdin.take() { let _ = writeln!(stdin, "{}", val); }
                            if let Ok(out) = ch.wait_with_output() {
                                if out.status.success() { st.reload(); st.status_note = "Completed with administrator privileges".into(); }
                                else { st.modal_alert = Some(("Authentication Failed".into(), "Incorrect password or command rejected.".into())); }
                            }
                        }
                    }
                }
            } else if !ctrl && utf32 >= 0x20 && utf32 != 127 {
                if let Some(ch) = char::from_u32(utf32) {
                    if st.input_mode == InputMode::PickerFilename { if ch != '/' { st.chooser.filename_buf.push(ch); } }
                    else { st.input_buf.push(ch); if st.input_mode == InputMode::Filter { st.apply_filter(); } }
                }
            }
            unsafe { wl_request_redraw(); } return;
        }
        let t = CtxTarget::MainItem(st.selected.iter().next().copied());
        if ctrl {
            match keysym {
                0x0066 | 0x0046 => { st.input_mode = InputMode::Filter; st.input_buf.clear(); }
                0x0064 | 0x0044 => { let k = UiThemeConfig::clean_key(st.cur_dir()); if let Some(p) = st.theme.bookmarks.iter().position(|b| b == &k) { st.theme.bookmarks.remove(p); } else { st.theme.bookmarks.push(k); } st.theme.save(); st.places = scan_places_and_drives(&st.theme.pinned_folders, &st.theme.bookmarks); }
                0x0068 | 0x0048 => { st.show_hidden = !st.show_hidden; st.reload(); }
                0x0070 | 0x0050 => st.show_preview = !st.show_preview,
                0x0063 | 0x0043 => st.execute_action("Copy", t), 0x0078 | 0x0058 => st.execute_action("Cut", t), 0x0076 | 0x0056 => st.execute_action("Paste", t),
                0x0061 | 0x0041 => st.selected = st.filtered_indices.iter().copied().collect(),
                0x007a | 0x005a | 0x001a => if (mods & 2) != 0 { st.perform_redo(); } else { st.perform_undo(); }
                0x0079 | 0x0059 | 0x0019 => st.perform_redo(),
                0x0074 | 0x0054 => st.toggle_thumbs(),
                0x003d | 0x002b | 0xffab => st.set_zoom(st.zoom + 0.2), 0x002d | 0xffad => st.set_zoom(st.zoom - 0.2), 0x0030 => st.set_zoom(1.0),
                0x0071 | 0x0051 => unsafe { wl_request_close(); },
                _ => {}
            }
        } else {
            match keysym {
                0xff1b => if job_running() { file_ops::CANCEL.store(true, Relaxed); } else if st.show_properties { st.show_properties = false; } else if st.chooser.active && st.ctx_menu.is_none() && !st.show_settings { st.chooser_cancel(); } else { st.show_settings = false; st.show_term_menu = false; st.ctx_menu = None; st.selected.clear(); }
                0xff0d => if (mods & 4) != 0 { st.show_properties = !st.show_properties; } else if st.chooser.active { st.chooser_confirm(); } else { st.execute_action("Open", t); }
                0xff50 => { st.scroll_left = -st.scroll_y; }
                0xff57 => { st.scroll_left = st.max_scroll - st.scroll_y; }
                0xff55 => { let (_, _, _, mh) = st.main_rect(); st.scroll_left = -(mh * 0.85).min(st.scroll_y); }
                0xff56 => { let (_, _, _, mh) = st.main_rect(); st.scroll_left = (mh * 0.85).min((st.max_scroll - st.scroll_y).max(0.0)); }
                0xff51..=0xff54 => st.move_focus(keysym),
                _ if utf32 > 0x20 && utf32 != 127 => if let Some(c) = char::from_u32(utf32) {
                    st.input_mode = InputMode::Filter;
                    st.input_buf.clear();
                    st.input_buf.push(c);
                    st.scroll_y = 0.0;
                    st.apply_filter();
                },
                0xffbf => st.execute_action("Rename (F2)", t), 0xffff => st.execute_action("Move to Trash", t),
                0xff08 => if let Some(par) = st.cur_dir().parent().map(|p| p.to_path_buf()) { st.navigate(par, true); }
                _ => {}
            }
        }
        unsafe { wl_request_redraw(); }
    });
}

fn main() {
let args: Vec<String> = env::args().skip(1).collect();
let (mut dir, mut ch) = (None, ChooserConfig { active: false, save_mode: false, multiple: false, directory: false, out_file: None, filename_buf: String::new() });
let mut i = 0;
while i < args.len() {
match args[i].as_str() {
"--choose-file" => ch.active = true, "--save-file" => { ch.active = true; ch.save_mode = true; }
"--multiple" => ch.multiple = true, "--directory" => ch.directory = true,
"--out-file" if i + 1 < args.len() => { ch.out_file = Some(PathBuf::from(&args[i + 1])); i += 1; }
"--name" if i + 1 < args.len() => { ch.filename_buf = args[i + 1].clone(); i += 1; }
o => { let p = PathBuf::from(o.strip_prefix("file://").unwrap_or(o)); if p.is_dir() { dir = Some(p); } }
}
i += 1;
}
let start = dir.unwrap_or_else(|| PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/".into())));
STATE.with(|c| { let mut st = AppState::new(start, ch); if st.chooser.save_mode { st.input_mode = InputMode::PickerFilename; } *c.borrow_mut() = Some(st); });
std::thread::spawn(|| {
let mut prev = device_topology_sig();
loop {
std::thread::sleep(std::time::Duration::from_millis(180));
let cur = device_topology_sig();
if cur != prev { prev = cur; DEVICES.store(true, Relaxed); unsafe { wl_wake(); } }
}
});
unsafe { wl_run_app(1220, 760); }
if let Some(j) = JOB.lock().unwrap().take() { let _ = j.join(); }
}
