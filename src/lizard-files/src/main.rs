mod glass;

use cairo::{Context, Format, ImageSurface};
use glass::{
    draw_chrome_tab, draw_rrect, draw_win11_cmd_icon, draw_win11_file, draw_win11_folder,
    draw_win11_place_icon, stroke_tab_rim, UiThemeConfig, FOLDER_PALETTES,
};
use std::{
    cell::RefCell, collections::HashSet, env, fs,
    path::{Path, PathBuf}, process::{Command, Stdio}, time::{Instant, SystemTime},
};

extern "C" {
    fn wl_run_app(init_w: i32, init_h: i32) -> i32;
    fn wl_request_redraw();
    fn wl_request_close();
}

#[derive(Clone, Debug)]
struct FileItem { name: String, path: PathBuf, is_dir: bool, size: u64 }

#[derive(Clone, Debug)]
struct PlaceItem { label: String, sub_badge: String, path: Option<PathBuf>, dev_path: Option<String>, is_drive: bool, is_usb: bool }

#[derive(Clone, Debug)]
struct FolderTab { dir: PathBuf, history: Vec<PathBuf>, forward: Vec<PathBuf> }

#[derive(Clone, Copy, PartialEq)]
enum InputMode { None, Filter, NewFolder, Rename, AddressPath, PickerFilename, ArchivePassword }

#[derive(Clone, Copy)]
enum CtxTarget { MainItem(Option<usize>), SidebarPlace(usize) }

#[derive(Clone, Debug)]
struct ChooserConfig {
    active: bool, save_mode: bool, multiple: bool, directory: bool,
    out_file: Option<PathBuf>, filename_buf: String, hover_btn: Option<usize>,
}

struct AppState {
    w: i32, h: i32, theme: UiThemeConfig, show_preview: bool, show_settings: bool, dragging_opacity: bool,
    show_properties: bool, type_filter: usize, chooser: ChooserConfig, tabs: Vec<FolderTab>, active_tab: usize,
    places: Vec<PlaceItem>, items: Vec<FileItem>, filtered_indices: Vec<usize>, selected: HashSet<usize>,
    clipboard: Option<(Vec<PathBuf>, bool)>, show_hidden: bool, grid_mode: bool,
    scroll_y: f64, max_scroll: f64, status_note: String, ptr_x: f64, ptr_y: f64,
    hover_item: Option<usize>, hover_place: Option<usize>, hover_nav: Option<usize>,
    hover_cmd: Option<usize>, hover_tab: Option<usize>, hover_crumb: Option<usize>, hover_dot: Option<usize>,
    dragging: bool, drag_moving: bool, drag_pending_item: Option<usize>,
    drag_start: (f64, f64), drag_cur: (f64, f64),
    drop_target_item: Option<usize>, drop_target_place: Option<usize>, drop_target_tab: Option<usize>,
    mods: u32, anchor_idx: Option<usize>, sort_col: usize, sort_asc: bool,
    ctx_menu: Option<(f64, f64, CtxTarget)>, hover_ctx: Option<usize>,
    input_mode: InputMode, input_buf: String, rename_idx: Option<usize>, rename_cursor: usize, rename_sel_all: bool,
    last_click_time: Option<Instant>, last_click_idx: Option<usize>, thumb_cache: Option<(PathBuf, ImageSurface)>, last_dev_sig: String,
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

fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        fs::create_dir_all(dst)?;
        for ent in fs::read_dir(src)? { let ent = ent?; copy_recursive(&ent.path(), &dst.join(ent.file_name()))?; }
    } else { fs::copy(src, dst)?; }
    Ok(())
}

fn trash_dirs() -> (PathBuf, PathBuf) {
    let home = env::var("HOME").unwrap_or_default();
    (PathBuf::from(format!("{}/.local/share/Trash/files", home)), PathBuf::from(format!("{}/.local/share/Trash/info", home)))
}

fn trash_item_count() -> usize { fs::read_dir(trash_dirs().0).map(|rd| rd.flatten().count()).unwrap_or(0) }

fn move_to_trash(path: &Path) {
    let (tf, ti) = trash_dirs();
    let _ = fs::create_dir_all(&tf); let _ = fs::create_dir_all(&ti);
    if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
        let mut target = tf.join(fname);
        let mut final_name = fname.to_string();
        if target.exists() {
            let ts = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            final_name = format!("{}_{}", fname, ts); target = tf.join(&final_name);
        }
        if fs::rename(path, &target).is_ok() {
            let _ = fs::write(ti.join(format!("{}.trashinfo", final_name)), format!("[Trash Info]\nPath={}\nDeletionDate=2026-12-28T12:49:00\n", path.display()));
        }
    }
}

fn restore_from_trash(trashed: &Path) -> bool {
    let (_, ti) = trash_dirs();
    let fname = match trashed.file_name().and_then(|n| n.to_str()) { Some(n) => n, None => return false };
    let info_file = ti.join(format!("{}.trashinfo", fname));
    let mut orig = PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/".into())).join(fname);
    if let Ok(txt) = fs::read_to_string(&info_file) {
        for l in txt.lines() { if let Some(p) = l.strip_prefix("Path=") { let d = p.replace("%20", " "); if !d.is_empty() { orig = PathBuf::from(d); } } }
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

fn scan_places_and_drives(pinned: &[String]) -> Vec<PlaceItem> {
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
        if pb.is_dir() {
            let lbl = pb.file_name().and_then(|n| n.to_str()).unwrap_or("Pinned").to_string();
            places.push(PlaceItem { label: lbl, sub_badge: "PIN".into(), path: Some(pb), dev_path: None, is_drive: false, is_usb: false });
        }
    }
    places.push(PlaceItem { label: "File System (/)".into(), sub_badge: "SYS".into(), path: Some(PathBuf::from("/")), dev_path: None, is_drive: true, is_usb: false });

    if let Ok(out) = Command::new("lsblk").args(["-rn", "-o", "NAME,LABEL,FSTYPE,SIZE,MOUNTPOINT,RM,HOTPLUG,TYPE"]).output() {
        let txt = String::from_utf8_lossy(&out.stdout);
        for line in txt.lines() {
            let cols: Vec<&str> = line.split(' ').collect();
            if cols.len() < 8 { continue; }
            let name = cols[0].trim();
            let label_raw = cols[1].replace("\x20", " ");
            let fstype = cols[2].trim();
            let size = cols[3].trim();
            let mnt = cols[4].replace("\x20", " ");
            let is_usb = cols[5].trim() == "1" || cols[6].trim() == "1";
            let ptype = cols[7].trim();

            if (ptype != "part" && ptype != "disk") || fstype.is_empty() || fstype == "swap" || fstype == "crypto_LUKS" { continue; }
            if mnt == "/" || mnt == "/home" || mnt == "/boot" || mnt == "/boot/efi" { continue; }

            let disp = if !label_raw.is_empty() { format!("{} ({})", label_raw, size) } else { format!("{} ({})", name.to_uppercase(), size) };
            let mp = if mnt.is_empty() { None } else { Some(PathBuf::from(&mnt)) };
            places.push(PlaceItem {
                label: disp,
                sub_badge: fstype.to_uppercase(),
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
            w: 1080, h: 670, theme: UiThemeConfig::load(), show_preview: true, show_settings: false, dragging_opacity: false,
            show_properties: false, type_filter: 0, chooser, tabs: vec![FolderTab { dir: start_dir, history: Vec::new(), forward: Vec::new() }], active_tab: 0,
            places: Vec::new(), items: Vec::new(), filtered_indices: Vec::new(), selected: HashSet::new(),
            clipboard: None, show_hidden: false, grid_mode: true, scroll_y: 0.0, max_scroll: 0.0, status_note: String::new(),
            ptr_x: 0.0, ptr_y: 0.0, hover_item: None, hover_place: None, hover_nav: None, hover_cmd: None,
            hover_tab: None, hover_crumb: None, hover_dot: None, dragging: false, drag_moving: false,
            drag_pending_item: None, drag_start: (0.0, 0.0), drag_cur: (0.0, 0.0), drop_target_item: None,
            drop_target_place: None, drop_target_tab: None, mods: 0, anchor_idx: None, sort_col: 0, sort_asc: true,
            ctx_menu: None, hover_ctx: None, input_mode: InputMode::None, input_buf: String::new(),
            rename_idx: None, rename_cursor: 0, rename_sel_all: false, last_click_time: None, last_click_idx: None, thumb_cache: None, last_dev_sig: String::new(),
        };
        st.places = scan_places_and_drives(&st.theme.pinned_folders);
        st.last_dev_sig = device_topology_sig();
        st.reload(); st
    }
    fn cur_dir(&self) -> &PathBuf { &self.tabs[self.active_tab].dir }
    fn is_in_trash(&self) -> bool { self.cur_dir().starts_with(&trash_dirs().0) }
    fn folder_color_idx(&self, path: &Path) -> usize { self.theme.get_folder_color(path) }
    fn settings_rect(&self) -> (f64, f64, f64, f64) { ((self.w as f64 - 290.0).max(12.0), 123.0, 276.0, 330.0) }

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
        if self.input_mode != InputMode::Rename { return; }
        let (val, target_idx) = (self.input_buf.trim().to_string(), self.rename_idx);
        self.input_mode = InputMode::None; self.input_buf.clear(); self.rename_idx = None; self.rename_sel_all = false;
        if val.is_empty() { return; }
        if let Some(it) = target_idx.and_then(|idx| self.items.get(idx).cloned()) {
            if it.name != val {
                if let Some(par) = it.path.parent() {
                    let dst = par.join(&val);
                    if !dst.exists() && fs::rename(&it.path, &dst).is_ok() {
                        self.reload();
                        if let Some(ni) = self.items.iter().position(|x| x.name == val) { self.selected.clear(); self.selected.insert(ni); }
                        self.status_note = format!("Renamed to '{}'", val);
                    }
                }
            }
        }
    }

    fn reload(&mut self) {
        self.items.clear(); self.selected.clear(); self.scroll_y = 0.0;
        let dir = self.cur_dir().clone();
        if let Ok(rd) = fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().to_string();
                if !self.show_hidden && name.starts_with('.') { continue; }
                let path = ent.path();
                let meta = fs::metadata(&path).ok();
                self.items.push(FileItem { name, path, is_dir: meta.as_ref().map(|m| m.is_dir()).unwrap_or(false), size: meta.as_ref().map(|m| m.len()).unwrap_or(0) });
            }
        }
        let (sc, asc) = (self.sort_col, self.sort_asc);
        self.items.sort_by(|a, b| {
            let d = b.is_dir.cmp(&a.is_dir);
            if d != std::cmp::Ordering::Equal { return d; }
            let o = match sc { 1 => file_type_label(a).to_lowercase().cmp(&file_type_label(b).to_lowercase()), 2 => a.size.cmp(&b.size), _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()) };
            if asc { o } else { o.reverse() }
        });
        self.apply_filter();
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
            let target = pl.path.or_else(|| pl.dev_path.as_ref().and_then(|d| { let m = mount_block_device(d); self.places = scan_places_and_drives(&self.theme.pinned_folders); m }));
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
        [(10.0, 45.0, 32.0, 30.0, "back"), (44.0, 45.0, 32.0, 30.0, "fwd"), (78.0, 45.0, 32.0, 30.0, "up"), (112.0, 45.0, 32.0, 30.0, "ref")]
    }

    fn cmd_buttons(&self) -> [(f64, f64, f64, f64, &'static str); 10] {
        let specs = [(70.0, "New"), (58.0, "Cut"), (64.0, "Copy"), (68.0, "Paste"), (80.0, "Rename"), (68.0, "Trash"), (66.0, "Term"), (80.0, if self.grid_mode { "Details" } else { "Icons" }), (80.0, "Preview")];
        let mut x = 16.0; let mut out = [(0.0, 0.0, 0.0, 0.0, ""); 10];
        for (i, (w, lbl)) in specs.iter().enumerate() { out[i] = (x, 87.0, *w, 28.0, *lbl); x += *w + 6.0; }
        out[9] = ((self.w as f64 - 102.0).max(x + 6.0), 87.0, 86.0, 28.0, "Settings");
        out
    }

    fn main_rect(&self) -> (f64, f64, f64, f64) {
        let prev_w = if self.show_preview && self.w >= 760 { 256.0 } else { 0.0 };
        let bot = if self.chooser.active { 68.0 } else { 26.0 };
        (216.0, 122.0, (self.w as f64 - 216.0 - prev_w).max(200.0), (self.h as f64 - 122.0 - bot).max(160.0))
    }

    fn preview_rect(&self) -> Option<(f64, f64, f64, f64)> {
        if !self.show_preview || self.w < 760 { return None; }
        let bot = if self.chooser.active { 68.0 } else { 26.0 };
        Some((self.w as f64 - 256.0, 122.0, 256.0, (self.h as f64 - 122.0 - bot).max(160.0)))
    }

    fn item_rects(&self) -> Vec<(usize, f64, f64, f64, f64)> {
        let (mx, my, mw, _) = self.main_rect();
        let mut out = Vec::with_capacity(self.filtered_indices.len());
        if self.grid_mode {
            let cols = (((mw - 24.0).max(100.0) + 6.0) / 110.0).floor().max(1.0) as usize;
            for (vi, &idx) in self.filtered_indices.iter().enumerate() { out.push((idx, mx + 12.0 + ((vi % cols) as f64) * 110.0, my + 34.0 + ((vi / cols) as f64) * 98.0 - self.scroll_y, 104.0, 92.0)); }
        } else {
            for (vi, &idx) in self.filtered_indices.iter().enumerate() { out.push((idx, mx + 8.0, my + 58.0 + (vi as f64) * 32.0 - self.scroll_y, mw - 16.0, 30.0)); }
        }
        out
    }

    fn ctx_items(&self) -> Vec<&'static str> {
        let in_trash = self.is_in_trash();
        match self.ctx_menu {
            Some((_, _, CtxTarget::SidebarPlace(pi))) => match self.places.get(pi) {
                Some(pl) if pl.label == "Recycle Bin" => vec!["Side: Open Recycle Bin", "Side: Open in New Tab", "Side: Empty Recycle Bin"],
                Some(pl) if pl.sub_badge == "PIN" => vec!["Side: Open Folder", "Side: Open in New Tab", "Side: Unpin from Quick Access", "Side: Cycle Folder Color", "Side: Open in Terminal"],
                Some(pl) if pl.dev_path.is_some() && pl.path.is_some() => vec!["Side: Open Drive", "Side: Open in New Tab", "Side: Unmount / Safely Eject", "Side: Open in Terminal", "Side: Refresh Drives"],
                Some(pl) if pl.dev_path.is_some() => vec!["Side: Mount & Open Drive", "Side: Refresh Drives"],
                Some(_) => vec!["Side: Open Folder", "Side: Open in New Tab", "Side: Cycle Folder Color", "Side: Open in Terminal", "Side: Refresh Drives"],
                None => vec!["Side: Refresh Drives"],
            },
            Some((_, _, CtxTarget::MainItem(Some(idx)))) => {
                if in_trash { vec!["Restore Selected", "Delete Permanently", "Empty Recycle Bin"] }
                else if self.items.get(idx).map(|it| it.is_dir).unwrap_or(false) { vec!["Open", "Open in New Tab", "Pin to Quick Access", "Cycle Folder Color", "Compress to .zip", "Copy", "Cut", "Paste", "Rename (F2)", "Copy Path", "Properties (Alt+Enter)", "Move to Trash"] }
                else {
                    let is_arc = self.items.get(idx).map(|it| is_archive_name(&it.name)).unwrap_or(false);
                    if is_arc { vec!["Open", "Extract Here", "Extract to Subfolder", "Extract with Password...", "Compress to .zip", "Copy", "Cut", "Rename (F2)", "Copy Path", "Properties (Alt+Enter)", "Move to Trash"] }
                    else { vec!["Open", "Compress to .zip", "Copy", "Cut", "Rename (F2)", "Copy Path", "Properties (Alt+Enter)", "Move to Trash"] }
                }
            }
            _ => if in_trash { vec!["Restore All Items", "Empty Recycle Bin", "Refresh"] } else { vec!["Paste", "New Folder", "Appearance Settings", if self.show_preview { "Hide Preview Pane" } else { "Show Preview Pane" }, if self.show_hidden { "Hide Hidden Items" } else { "Show Hidden Items" }, "Open in Terminal", "Properties (Alt+Enter)", "Refresh"] },
        }
    }

    fn execute_action(&mut self, action: &str, target: CtxTarget) {
        if let CtxTarget::SidebarPlace(pi) = target {
            match action {
                "Side: Open Drive" | "Side: Mount & Open Drive" | "Side: Open Folder" | "Side: Open Recycle Bin" => self.open_place(pi, false),
                "Side: Open in New Tab" => self.open_place(pi, true),
                "Side: Unpin from Quick Access" => if let Some(p) = self.places.get(pi).and_then(|pl| pl.path.clone()) { let k = p.display().to_string(); self.theme.pinned_folders.retain(|x| x != &k); self.theme.save(); self.places = scan_places_and_drives(&self.theme.pinned_folders); self.status_note = "Unpinned".into(); },
                "Side: Unmount / Safely Eject" => if let Some(pl) = self.places.get(pi).cloned() { if let Some(ref dev) = pl.dev_path { if let Some(ref mp) = pl.path { if self.cur_dir().starts_with(mp) { self.navigate(PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/".into())), false); } } match unmount_block_device(dev, pl.path.as_deref(), pl.is_usb) { Ok(msg) => { self.places = scan_places_and_drives(&self.theme.pinned_folders); self.last_dev_sig = device_topology_sig(); self.status_note = msg; } Err(err) => { self.status_note = err; } } } },
                "Side: Cycle Folder Color" => if let Some(p) = self.places.get(pi).and_then(|pl| pl.path.clone()) { let nx = (self.theme.get_folder_color(&p) + 1) % 6; self.theme.set_folder_color(&p, nx); self.theme.save(); self.status_note = format!("Folder color: {}", FOLDER_PALETTES[nx].0); },
                "Side: Open in Terminal" => if let Some(ref p) = self.places.get(pi).and_then(|pl| pl.path.clone()) { let _ = Command::new("foot").current_dir(p).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); },
                "Side: Empty Recycle Bin" => { let c = empty_recycle_bin(); if self.is_in_trash() { self.reload(); } self.status_note = format!("Emptied Recycle Bin ({} deleted)", c); }
                "Side: Refresh Drives" => { self.places = scan_places_and_drives(&self.theme.pinned_folders); self.status_note = "Drives refreshed".into(); }
                _ => {}
            }
            return;
        }
        match action {
            "Properties (Alt+Enter)" => self.show_properties = true,
            "Appearance Settings" => self.show_settings = !self.show_settings,
            "Copy Path" => {
                let p_str = self.selected.iter().next().and_then(|&i| self.items.get(i)).map(|it| it.path.display().to_string()).unwrap_or_else(|| self.cur_dir().display().to_string());
                let _ = Command::new("wl-copy").arg(&p_str).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
                self.status_note = format!("Copied: {}", p_str);
            }
            "Pin to Quick Access" => if let Some(it) = self.selected.iter().next().and_then(|&i| self.items.get(i).cloned()) {
                if it.is_dir { let k = it.path.display().to_string(); if !self.theme.pinned_folders.iter().any(|x| x == &k) { self.theme.pinned_folders.push(k); self.theme.save(); self.places = scan_places_and_drives(&self.theme.pinned_folders); } }
            },
            "Compress to .zip" => {
                let names: Vec<String> = self.selected.iter().filter_map(|&i| self.items.get(i).map(|it| it.name.clone())).collect();
                if !names.is_empty() {
                    let zn = format!("{}.zip", if names.len() == 1 { names[0].clone() } else { "Archive".into() });
                    let mut cmd = Command::new("zip"); cmd.arg("-r").arg(&zn); for nm in &names { cmd.arg(nm); }
                    if cmd.current_dir(self.cur_dir()).status().map(|s| s.success()).unwrap_or(false) { self.reload(); self.status_note = format!("Created {}", zn); }
                }
            }
            "Extract Here" => if let Some(it) = self.selected.iter().next().and_then(|&i| self.items.get(i).cloned()) {
                match extract_archive_file(&it.path, self.cur_dir(), None) {
                    Ok(()) => { self.reload(); self.status_note = format!("Extracted {}", it.name); }
                    Err(e) => {
                        self.status_note = e;
                        self.input_mode = InputMode::ArchivePassword;
                        self.input_buf.clear();
                    }
                }
            },
            "Extract to Subfolder" => if let Some(it) = self.selected.iter().next().and_then(|&i| self.items.get(i).cloned()) {
                let stem = it.path.file_stem().and_then(|s| s.to_str()).unwrap_or("Extracted");
                let sub = self.cur_dir().join(stem);
                match extract_archive_file(&it.path, &sub, None) {
                    Ok(()) => { self.reload(); self.status_note = format!("Extracted to {}/", stem); }
                    Err(e) => {
                        self.status_note = e;
                        self.input_mode = InputMode::ArchivePassword;
                        self.input_buf.clear();
                    }
                }
            },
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
            "Copy" | "Cut" => { let cut = action == "Cut"; let ps: Vec<PathBuf> = self.selected.iter().filter_map(|&i| self.items.get(i).map(|it| it.path.clone())).collect(); if !ps.is_empty() { let c = ps.len(); self.clipboard = Some((ps, cut)); self.status_note = format!("{} {} item(s)", if cut { "Cut" } else { "Copied" }, c); } }
            "Paste" => if let Some((srcs, cut)) = self.clipboard.clone() { let cur = self.cur_dir().clone(); for s in srcs { if let Some(fnm) = s.file_name().and_then(|n| n.to_str()) { let mut dst = cur.join(fnm); if dst.exists() { dst = cur.join(format!("copy_{}", fnm)); } let _ = if cut { fs::rename(&s, &dst).is_ok() } else { copy_recursive(&s, &dst).is_ok() }; } } if cut { self.clipboard = None; } self.reload(); },
            "New Folder" => { self.input_mode = InputMode::NewFolder; self.input_buf = "New folder".into(); }
            "Rename (F2)" => self.start_inline_rename(),
            "Open in Terminal" => { let _ = Command::new("foot").current_dir(self.cur_dir()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); }
            "Move to Trash" => { let ps: Vec<PathBuf> = self.selected.iter().filter_map(|&i| self.items.get(i).map(|it| it.path.clone())).collect(); for p in ps { move_to_trash(&p); } self.reload(); }
            "Show Hidden Items" | "Hide Hidden Items" => { self.show_hidden = !self.show_hidden; self.reload(); }
            "Refresh" => { self.places = scan_places_and_drives(&self.theme.pinned_folders); self.reload(); }
            _ => {}
        }
    }

    fn get_image_thumb(&mut self, path: &Path) -> Option<ImageSurface> {
        if let Some((ref cp, ref surf)) = self.thumb_cache { if cp == path { return Some(surf.clone()); } }
        let img = image::open(path).ok()?.to_rgba8();
        let (iw, ih) = (img.width() as f64, img.height() as f64);
        if iw < 1.0 || ih < 1.0 { return None; }
        let sc = (224.0 / iw).min(148.0 / ih).min(1.0);
        let (nw, nh) = ((iw * sc).round().max(1.0) as u32, (ih * sc).round().max(1.0) as u32);
        let res = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle);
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
            let nm = self.cur_dir().file_name().and_then(|n| n.to_str()).unwrap_or("Folder");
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
                    let _ = cr.set_source_surface(&th, tx, ty); let _ = cr.paint(); bot_y = ty + th_h + 18.0;
                } else { draw_win11_file(cr, px + (pw - 52.0) * 0.5, py + 38.0, 52.0, 60.0, &ext, acc); }
            } else { draw_win11_file(cr, px + (pw - 52.0) * 0.5, py + 38.0, 52.0, 60.0, &ext, acc); }
            let disp: String = if item.name.chars().count() > 24 { format!("{}...", item.name.chars().take(21).collect::<String>()) } else { item.name.clone() };
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.set_font_size(11.5);
            let nw = cr.text_extents(&disp).map(|e| e.x_advance()).unwrap_or(60.0);
            cr.move_to(px + ((pw - nw) * 0.5).max(10.0), bot_y); let _ = cr.show_text(&disp);
            let mut iy = bot_y + 28.0;
            for (k, v) in [("Type", file_type_label(&item)), ("Size", if item.is_dir { "Folder".into() } else { format_size(item.size) })] {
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
            self.places = scan_places_and_drives(&self.theme.pinned_folders);
            self.status_note = "Drives updated".into();
        }
    }

    fn render(&mut self, cr: &Context) {
        self.check_hotplug_refresh();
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
            cr.rectangle(216.0, 122.0, 1.0, (hf - 148.0).max(100.0));
            let _ = cr.fill();
            draw_rrect(cr, 1.0, 1.0, wf - 2.0, hf - 2.0, 10.0);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
            cr.set_line_width(1.2);
            let _ = cr.stroke();
        }
        cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Normal);

        cr.set_operator(cairo::Operator::Source);
        cr.set_source_rgba(bg.0 * 0.84, bg.1 * 0.84, bg.2 * 0.87, op);
        let _ = cr.paint();
        cr.set_operator(cairo::Operator::Over);

        // Top Tab Strip & Toolbar
        cr.set_source_rgba(bg.0 * 0.62, bg.1 * 0.64, bg.2 * 0.70, (op + 0.03).min(1.0));
        cr.rectangle(0.0, 0.0, wf, 38.0);
        let _ = cr.fill();
        cr.set_source_rgba(bg.0 * 1.12 + 0.02, bg.1 * 1.12 + 0.02, bg.2 * 1.15 + 0.03, (op + 0.02).min(1.0));
        cr.rectangle(0.0, 38.0, wf, 41.0);
        let _ = cr.fill();

        // Rounded Floating Command Bar (eliminates harsh square corner above main pane)
        draw_rrect(cr, 8.0, 82.0, wf - 16.0, 38.0, 11.0);
        cr.set_source_rgba(bg.0 * 1.06 + 0.015, bg.1 * 1.06 + 0.015, bg.2 * 1.09 + 0.02, op);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
        cr.set_line_width(1.0);
        let _ = cr.stroke();

        // Rounded Floating Sidebar Card
        let card_h = (hf - 153.0).max(100.0);
        draw_rrect(cr, 8.0, 123.0, 200.0, card_h, 12.0);
        cr.set_source_rgba(bg.0 * 0.98 + 0.01, bg.1 * 0.98 + 0.01, bg.2 * 1.01 + 0.015, op);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
        cr.set_line_width(1.0);
        let _ = cr.stroke();

        // Rounded Floating Preview Card
        if let Some((px, _, pw, _)) = self.preview_rect() {
            draw_rrect(cr, px + 4.0, 123.0, pw - 12.0, card_h, 12.0);
            cr.set_source_rgba(bg.0 * 0.98 + 0.01, bg.1 * 0.98 + 0.01, bg.2 * 1.01 + 0.015, op);
            let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
            cr.set_line_width(1.0);
            let _ = cr.stroke();
        }

        // Bottom Status Pill Bar
        draw_rrect(cr, 8.0, hf - 25.0, wf - 16.0, 20.0, 8.0);
        cr.set_source_rgba(bg.0 * 0.78, bg.1 * 0.80, bg.2 * 0.86, (op + 0.02).min(1.0));
        let _ = cr.fill();

        let mut tx = 14.0;
        for (i, tab) in self.tabs.iter().enumerate() {
            let is_act = i == self.active_tab || self.drop_target_tab == Some(i);
            if is_act {
                draw_chrome_tab(cr, tx, 6.0, 180.0, 33.0);
                cr.set_source_rgba(bg.0 * 1.15 + 0.02, bg.1 * 1.15 + 0.02, bg.2 * 1.18 + 0.03, (op + 0.02).min(1.0));
                let _ = cr.fill(); stroke_tab_rim(cr, tx, 6.0, 180.0, 33.0);
            }
            draw_win11_folder(cr, tx + 14.0, 14.5, 15.0, 12.0, self.folder_color_idx(&tab.dir));
            let tn = tab.dir.file_name().and_then(|n| n.to_str()).unwrap_or("This PC");
            cr.set_source_rgba(fg.0, fg.1, fg.2, if is_act { 1.0 } else { 0.80 }); cr.set_font_size(11.0);
            cr.move_to(tx + 34.0, 25.0); let _ = cr.show_text(&tn.chars().take(14).collect::<String>());
            tx += 184.0;
        }
        if self.tabs.len() < 5 { cr.set_source_rgba(fg.0, fg.1, fg.2, 0.88); cr.move_to(tx + 10.5, 24.5); let _ = cr.show_text("+"); }
        for &(dx, col) in &[(wf - 62.0, (0.16, 0.78, 0.32)), (wf - 42.0, (0.98, 0.74, 0.18)), (wf - 22.0, (0.96, 0.32, 0.30))] {
            cr.new_sub_path(); cr.arc(dx, 19.0, 6.5, 0.0, std::f64::consts::TAU); cr.set_source_rgba(col.0, col.1, col.2, 0.96); let _ = cr.fill();
        }
        for (i, &(bx, by, bw, bh, kind)) in self.nav_buttons().iter().enumerate() {
            if self.hover_nav == Some(i) { draw_rrect(cr, bx, by, bw, bh, 9.0); cr.set_source_rgba(1.0, 1.0, 1.0, 0.10); let _ = cr.fill(); }
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90); cr.set_line_width(1.5);
            let (cx, cy) = (bx + bw * 0.5, by + bh * 0.5); cr.new_sub_path();
            match kind {
                "back" => { cr.move_to(cx + 5.0, cy); cr.line_to(cx - 5.0, cy); cr.move_to(cx - 1.0, cy - 4.0); cr.line_to(cx - 5.0, cy); cr.line_to(cx - 1.0, cy + 4.0); }
                "fwd" => { cr.move_to(cx - 5.0, cy); cr.line_to(cx + 5.0, cy); cr.move_to(cx + 1.0, cy - 4.0); cr.line_to(cx + 5.0, cy); cr.line_to(cx + 1.0, cy + 4.0); }
                "up" => { cr.move_to(cx, cy + 5.0); cr.line_to(cx, cy - 5.0); cr.move_to(cx - 4.0, cy - 1.0); cr.line_to(cx, cy - 5.0); cr.line_to(cx + 4.0, cy - 1.0); }
                _ => { cr.arc(cx, cy, 5.0, 0.5, 5.5); }
            }
            let _ = cr.stroke();
        }

        let (search_w, search_x, addr_x) = (210.0, wf - 222.0, 152.0);
        let addr_w = (search_x - addr_x - 8.0).max(160.0);
        draw_rrect(cr, addr_x, 45.0, addr_w, 30.0, 15.0); cr.set_source_rgba(0.0, 0.0, 0.0, 0.22); let _ = cr.fill();
        draw_win11_folder(cr, addr_x + 10.0, 53.0, 15.0, 12.0, self.folder_color_idx(self.cur_dir()));
        if self.input_mode == InputMode::NewFolder || self.input_mode == InputMode::AddressPath || self.input_mode == InputMode::ArchivePassword {
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98); cr.set_font_size(11.0);
            let p = match self.input_mode {
                InputMode::NewFolder => format!("New Folder: {}_", self.input_buf),
                InputMode::ArchivePassword => format!("Archive Password: {}_", "*".repeat(self.input_buf.chars().count())),
                _ => format!("Path: {}_", self.input_buf),
            };
            cr.move_to(addr_x + 30.0, 64.0); let _ = cr.show_text(&p);
        } else {
            let mut cx = addr_x + 30.0; cr.set_font_size(11.0);
            for (ci, (clbl, _)) in self.breadcrumbs().iter().enumerate() {
                let cw = cr.text_extents(clbl).map(|e| e.x_advance()).unwrap_or(30.0) + 12.0;
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); cr.move_to(cx + 6.0, 64.0); let _ = cr.show_text(clbl);
                cx += cw; if ci + 1 < self.breadcrumbs().len() { cr.move_to(cx + 1.0, 64.0); let _ = cr.show_text(">"); cx += 12.0; }
            }
        }

        draw_rrect(cr, search_x, 45.0, search_w, 30.0, 15.0); cr.set_source_rgba(0.0, 0.0, 0.0, 0.22); let _ = cr.fill();
        cr.set_source_rgba(fg.0, fg.1, fg.2, 0.65); cr.set_font_size(11.0);
        let stxt = if self.input_mode == InputMode::Filter { format!("{}|", self.input_buf) } else { "Search files".into() };
        cr.move_to(search_x + 14.0, 64.0); let _ = cr.show_text(&stxt);

        for (i, &(bx, by, bw, bh, lbl)) in self.cmd_buttons().iter().enumerate() {
            if bx + bw > wf - 6.0 { continue; }
            let is_act = (i == 8 && self.show_preview) || (i == 9 && self.show_settings);
            if i == 0 || self.hover_cmd == Some(i) || is_act {
                draw_rrect(cr, bx, by, bw, bh, 9.0);
                cr.set_source_rgba(acc.0, acc.1, acc.2, if i == 0 { 0.32 } else if is_act { 0.24 } else { 0.12 }); let _ = cr.fill();
            }
            draw_win11_cmd_icon(cr, i, bx + 8.0, by + 6.5, fg, acc);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.94); cr.set_font_size(10.4); cr.move_to(bx + 27.0, by + 18.0); let _ = cr.show_text(lbl);
        }

        let (mut sy, mut drew_pc) = (134.0, false);
        for (i, pl) in self.places.iter().enumerate() {
            if pl.is_drive && !drew_pc { sy += 24.0; drew_pc = true; }
            let is_cur = pl.path.as_ref().map(|p| p == self.cur_dir()).unwrap_or(false);
            if is_cur || self.hover_place == Some(i) || self.drop_target_place == Some(i) {
                draw_rrect(cr, 16.0, sy, 184.0, 29.0, 9.0);
                cr.set_source_rgba(acc.0, acc.1, acc.2, if is_cur { 0.24 } else { 0.10 }); let _ = cr.fill();
            }
            draw_win11_place_icon(cr, &pl.label, pl.is_drive, pl.is_usb, pl.path.is_some(), 24.0, sy + 6.5, acc);
            let badge = if pl.label == "Recycle Bin" { let c = trash_item_count(); if c > 0 { format!("{}", c) } else { String::new() } } else { pl.sub_badge.clone() };
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); cr.set_font_size(10.6);
            cr.move_to(46.0, sy + 18.5); let _ = cr.show_text(&pl.label.chars().take(14).collect::<String>());
            if !badge.is_empty() { cr.set_source_rgba(acc.0, acc.1, acc.2, 0.90); cr.set_font_size(8.2); cr.move_to(172.0, sy + 18.0); let _ = cr.show_text(&badge); }
            sy += 30.5;
        }

        let (mx, my, mw, mh) = self.main_rect();
        let rects = self.item_rects();
        self.max_scroll = rects.last().map(|&(_, _, ly, _, lh)| (ly + self.scroll_y + lh + 14.0 - my - mh).max(0.0)).unwrap_or(0.0);

        let card_h = (hf - 153.0).max(100.0);
        draw_rrect(cr, mx + 4.0, 123.0, mw - 10.0, card_h, 12.0);
        cr.set_source_rgba(bg.0 * 0.98 + 0.01, bg.1 * 0.98 + 0.01, bg.2 * 1.01 + 0.015, op);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
        let _ = cr.save();
        draw_rrect(cr, mx + 4.0, 123.0, mw - 10.0, card_h, 12.0);
        cr.clip();
        let mut fx = mx + 12.0;
        for (fi, &flbl) in ["All", "Folders", "Images", "Docs", "Media"].iter().enumerate() {
            let fw = (flbl.len() as f64) * 6.5 + 16.0;
            let act = self.type_filter == fi;
            draw_rrect(cr, fx, my + 6.0, fw, 20.0, 10.0);
            cr.set_source_rgba(if act { acc.0 } else { 1.0 }, if act { acc.1 } else { 1.0 }, if act { acc.2 } else { 1.0 }, if act { 0.32 } else { 0.06 }); let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, if act { 1.0 } else { 0.72 }); cr.set_font_size(9.5);
            cr.move_to(fx + 8.0, my + 19.5); let _ = cr.show_text(flbl);
            fx += fw + 6.0;
        }
        if !self.grid_mode {
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.78); cr.set_font_size(10.5);
            cr.move_to(mx + 42.0, my + 44.0); let _ = cr.show_text("Name");
            if mw > 380.0 { cr.move_to(mx + mw - 210.0, my + 44.0); let _ = cr.show_text("Type"); }
            cr.move_to(mx + mw - 85.0, my + 44.0); let _ = cr.show_text("Size");
        }
        for &(item_idx, ix, iy, iw, ih) in &rects {
            if iy + ih < my || iy > my + mh { continue; }
            if !self.grid_mode && iy < my + 54.0 { continue; }
            let item = &self.items[item_idx];
            let is_sel = self.selected.contains(&item_idx);
            if is_sel || self.hover_item == Some(item_idx) || self.drop_target_item == Some(item_idx) {
                draw_rrect(cr, ix, iy, iw, ih, 10.0);
                cr.set_source_rgba(acc.0, acc.1, acc.2, if is_sel { 0.28 } else { 0.12 }); let _ = cr.fill();
            }
            let is_ren = self.input_mode == InputMode::Rename && self.rename_idx == Some(item_idx);
            let ext = item.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_uppercase();
            if self.grid_mode {
                let (ex, ey) = (ix + (iw - 46.0) * 0.5, iy + 10.0);
                if item.is_dir { draw_win11_folder(cr, ex, ey, 46.0, 36.0, self.folder_color_idx(&item.path)); }
                else { draw_win11_file(cr, ex + 7.0, ey + 1.0, 32.0, 38.0, &ext, acc); }
                if is_ren {
                    draw_rrect(cr, ix + 3.0, iy + 50.0, iw - 6.0, 21.0, 4.0);
                    cr.set_source_rgba(0.08, 0.10, 0.14, 0.96); let _ = cr.fill_preserve();
                    cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98); cr.set_line_width(1.3); let _ = cr.stroke();
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.99); cr.set_font_size(10.2); cr.move_to(ix + 7.0, iy + 64.5); let _ = cr.show_text(&self.input_buf);
                } else {
                    let sn: String = if item.name.chars().count() > 13 { format!("{}...", item.name.chars().take(11).collect::<String>()) } else { item.name.clone() };
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.set_font_size(10.5);
                    let nw = cr.text_extents(&sn).map(|e| e.x_advance()).unwrap_or(40.0);
                    cr.move_to(ix + ((iw - nw) * 0.5).max(4.0), iy + 63.0); let _ = cr.show_text(&sn);
                    let meta = if item.is_dir { "Folder".into() } else { format_size(item.size) };
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.58); cr.set_font_size(8.6);
                    let mw_t = cr.text_extents(&meta).map(|e| e.x_advance()).unwrap_or(28.0);
                    cr.move_to(ix + ((iw - mw_t) * 0.5).max(4.0), iy + 79.0); let _ = cr.show_text(&meta);
                }
            } else {
                if item.is_dir { draw_win11_folder(cr, ix + 10.0, iy + 7.0, 18.0, 15.0, self.folder_color_idx(&item.path)); }
                else { draw_win11_file(cr, ix + 11.0, iy + 6.0, 15.0, 18.0, "", acc); }
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.set_font_size(11.0);
                cr.move_to(ix + 36.0, iy + 19.0); let _ = cr.show_text(if is_ren { &self.input_buf } else { &item.name });
                let sz_s = if item.is_dir { String::new() } else { format_size(item.size) };
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.68); cr.set_font_size(10.0);
                if mw > 380.0 { cr.move_to(ix + iw - 210.0, iy + 19.0); let _ = cr.show_text(&file_type_label(item)); }
                cr.move_to(ix + iw - 85.0, iy + 19.0); let _ = cr.show_text(&sz_s);
            }
        }

        if self.drag_moving {
            let badge = if let Some(di) = self.drop_target_item { format!("Move {} -> {}", self.selected.len(), self.items[di].name) }
                else if let Some(pi) = self.drop_target_place { format!("Move {} -> {}", self.selected.len(), self.places[pi].label) }
                else { format!("Moving {} item(s)", self.selected.len()) };
            cr.set_font_size(10.5);
            let bw = cr.text_extents(&badge).map(|e| e.x_advance()).unwrap_or(100.0) + 20.0;
            let (bx, by) = ((self.drag_cur.0 + 14.0).min(wf - bw - 8.0), (self.drag_cur.1 + 14.0).min(hf - 34.0));
            draw_rrect(cr, bx, by, bw, 24.0, 6.0); cr.set_source_rgba(acc.0, acc.1, acc.2, 0.96); let _ = cr.fill();
            cr.set_source_rgba(0.06, 0.08, 0.12, 0.98); cr.move_to(bx + 10.0, by + 15.5); let _ = cr.show_text(&badge);
        }
        if self.dragging {
            let (rx, ry) = (self.drag_start.0.min(self.drag_cur.0), self.drag_start.1.min(self.drag_cur.1));
            let (rw, rh) = ((self.drag_start.0 - self.drag_cur.0).abs(), (self.drag_start.1 - self.drag_cur.1).abs());
            if rw > 3.0 || rh > 3.0 {
                cr.rectangle(rx, ry, rw, rh); cr.set_source_rgba(acc.0, acc.1, acc.2, 0.22); let _ = cr.fill_preserve();
                cr.set_source_rgba(acc.0, acc.1, acc.2, 0.85); cr.set_line_width(1.0); let _ = cr.stroke();
            }
        }
        let _ = cr.restore();

        if let Some((px, py, pw, ph)) = self.preview_rect() { self.render_preview_pane(cr, px, py, pw, ph, fg, acc); }

        let mut st_txt = format!("{} items", self.filtered_indices.len());
        if !self.selected.is_empty() { st_txt.push_str(&format!("   |   {} selected", self.selected.len())); }
        if !self.status_note.is_empty() { st_txt.push_str(&format!("   |   {}", self.status_note)); }
        cr.set_source_rgba(fg.0, fg.1, fg.2, 0.88); cr.set_font_size(10.5); cr.move_to(14.0, hf - 9.0); let _ = cr.show_text(&st_txt);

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

        if self.show_settings {
            let (sx, sy, sw, sh) = self.settings_rect();
            draw_rrect(cr, sx, sy, sw, sh, 14.0);
            cr.set_source_rgba(bg.0 * 1.16 + 0.02, bg.1 * 1.16 + 0.02, bg.2 * 1.22 + 0.03, 0.98); let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.16); cr.set_line_width(1.0); let _ = cr.stroke();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.set_font_size(11.8); cr.move_to(sx + 16.0, sy + 24.0); let _ = cr.show_text("Explorer Appearance");
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72); cr.set_font_size(10.0); cr.move_to(sx + 16.0, sy + 48.0); let _ = cr.show_text("Window Opacity");
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98); cr.move_to(sx + sw - 46.0, sy + 48.0); let _ = cr.show_text(&format!("{:.0}%", self.theme.opacity * 100.0));
            let (tx, ty, tw) = (sx + 16.0, sy + 60.0, sw - 32.0);
            let tn = ((self.theme.opacity - 0.45) / 0.55).clamp(0.0, 1.0);
            draw_rrect(cr, tx, ty, tw, 5.0, 2.5); cr.set_source_rgba(1.0, 1.0, 1.0, 0.14); let _ = cr.fill();
            draw_rrect(cr, tx, ty, tw * tn, 5.0, 2.5); cr.set_source_rgba(acc.0, acc.1, acc.2, 0.95); let _ = cr.fill();
            cr.new_sub_path(); cr.arc(tx + tw * tn, ty + 2.5, 7.0, 0.0, std::f64::consts::TAU); cr.set_source_rgba(1.0, 1.0, 1.0, 0.98); let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.72); cr.move_to(sx + 16.0, sy + 92.0); let _ = cr.show_text("Background Tint");
            for (ti, &tc) in [(0.26, 0.34, 0.46), (0.14, 0.14, 0.16), (0.09, 0.12, 0.20), (0.05, 0.05, 0.07), (0.20, 0.15, 0.14)].iter().enumerate() {
                cr.new_sub_path(); cr.arc(sx + 28.0 + (ti as f64) * 46.0, sy + 114.0, 12.0, 0.0, std::f64::consts::TAU);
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
        }

        if let Some((cx, cy, _)) = self.ctx_menu {
            let citems = self.ctx_items();
            let (cw, ch) = (216.0, (citems.len() as f64) * 29.0 + 10.0);
            let (px, py) = (cx.min(wf - cw - 8.0).max(8.0), cy.min(hf - ch - 8.0).max(8.0));
            draw_rrect(cr, px, py, cw, ch, 12.0);
            cr.set_source_rgba(bg.0 * 1.15 + 0.02, bg.1 * 1.15 + 0.02, bg.2 * 1.20 + 0.03, 0.98); let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.16); cr.set_line_width(1.0); let _ = cr.stroke();
            for (i, label) in citems.iter().enumerate() {
                let iy = py + 5.0 + (i as f64) * 29.0;
                if self.hover_ctx == Some(i) { draw_rrect(cr, px + 5.0, iy, cw - 10.0, 25.0, 8.0); cr.set_source_rgba(acc.0, acc.1, acc.2, 0.30); let _ = cr.fill(); }
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.set_font_size(11.0);
                cr.move_to(px + 14.0, iy + 16.5); let _ = cr.show_text(label.strip_prefix("Side: ").unwrap_or(label));
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn rs_render_frame(buf: *mut u8, width: i32, height: i32, stride: i32) {
    if buf.is_null() || width <= 0 || height <= 0 { return; }
    let slice = unsafe { std::slice::from_raw_parts_mut(buf, (stride as usize) * (height as usize)) };
    if let Ok(surf) = ImageSurface::create_for_data(slice, Format::ARgb32, width, height, stride) {
        if let Ok(cr) = Context::new(&surf) {
            STATE.with(|c| if let Some(ref mut st) = *c.borrow_mut() { st.w = width; st.h = height; st.render(&cr); });
        }
    }
}

#[no_mangle]
pub extern "C" fn rs_on_pointer_move(x: f64, y: f64) {
    STATE.with(|c| if let Some(ref mut st) = *c.borrow_mut() {
        st.check_hotplug_refresh();
        st.ptr_x = x; st.ptr_y = y;
        if st.dragging_opacity {
            let (sx, _, sw, _) = st.settings_rect();
            st.theme.opacity = 0.45 + ((x - (sx + 16.0)) / (sw - 32.0)).clamp(0.0, 1.0) * 0.55;
            unsafe { wl_request_redraw(); } return;
        }
        if let Some((cx, cy, _)) = st.ctx_menu {
            let citems = st.ctx_items();
            let (cw, ch) = (216.0, (citems.len() as f64) * 29.0 + 10.0);
            let (px, py) = (cx.min(st.w as f64 - cw - 8.0).max(8.0), cy.min(st.h as f64 - ch - 8.0).max(8.0));
            st.hover_ctx = if x >= px && x <= px + cw && y >= py + 5.0 && y <= py + ch - 5.0 { Some(((y - py - 5.0) / 29.0) as usize) } else { None };
            unsafe { wl_request_redraw(); } return;
        }
        if let Some(pidx) = st.drag_pending_item {
            if (x - st.drag_start.0).hypot(y - st.drag_start.1) > 6.0 {
                st.drag_moving = true; st.drag_pending_item = None;
                if !st.selected.contains(&pidx) { st.selected.clear(); st.selected.insert(pidx); }
            }
        }
        if st.drag_moving {
            st.drag_cur = (x, y); st.drop_target_item = None; st.drop_target_place = None; st.drop_target_tab = None;
            let (mx, my, mw, mh) = st.main_rect();
            if x >= mx && x <= mx + mw && y >= my && y <= my + mh {
                for (item_idx, ix, iy, iw, ih) in st.item_rects() {
                    if x >= ix && x <= ix + iw && y >= iy && y <= iy + ih && st.items[item_idx].is_dir && !st.selected.contains(&item_idx) { st.drop_target_item = Some(item_idx); break; }
                }
            }
            unsafe { wl_request_redraw(); } return;
        }
        if st.dragging {
            st.drag_cur = (x, y);
            let (rx0, ry0, rx1, ry1) = (st.drag_start.0.min(x), st.drag_start.1.min(y), st.drag_start.0.max(x), st.drag_start.1.max(y));
            if (st.mods & 3) == 0 { st.selected.clear(); }
            for (item_idx, ix, iy, iw, ih) in st.item_rects() {
                if ix + iw >= rx0 && ix <= rx1 && iy + ih >= ry0 && iy <= ry1 { st.selected.insert(item_idx); }
            }
            unsafe { wl_request_redraw(); } return;
        }
        let wf = st.w as f64;
        st.hover_dot = [wf - 62.0, wf - 42.0, wf - 22.0].iter().position(|&dx| (x - dx).hypot(y - 19.0) <= 8.5);
        st.hover_nav = st.nav_buttons().iter().position(|&(bx, by, bw, bh, _)| x >= bx && x <= bx + bw && y >= by && y <= by + bh);
        st.hover_cmd = st.cmd_buttons().iter().position(|&(bx, by, bw, bh, _)| x >= bx && x <= bx + bw && y >= by && y <= by + bh);
        st.hover_tab = if y >= 6.0 && y <= 38.0 { let mut f = None; let mut tx = 14.0; for i in 0..st.tabs.len() { if x >= tx && x <= tx + 180.0 { f = Some(i); break; } tx += 184.0; } if f.is_none() && st.tabs.len() < 5 && x >= tx && x <= tx + 28.0 { f = Some(99); } f } else { None };
        st.hover_place = if x >= 16.0 && x <= 200.0 && y >= 134.0 { let (mut sy, mut dpc, mut fp) = (134.0, false, None); for (i, pl) in st.places.iter().enumerate() { if pl.is_drive && !dpc { sy += 24.0; dpc = true; } if y >= sy && y <= sy + 29.0 { fp = Some(i); break; } sy += 30.5; } fp } else { None };
        let (mx, my, mw, mh) = st.main_rect();
        st.hover_item = if x >= mx && x <= mx + mw && y >= my && y <= my + mh { st.item_rects().into_iter().find(|&(_, ix, iy, iw, ih)| (st.grid_mode || iy >= my + 54.0) && x >= ix && x <= ix + iw && y >= iy && y <= iy + ih).map(|(idx, _, _, _, _)| idx) } else { None };
        unsafe { wl_request_redraw(); }
    });
}

#[no_mangle]
pub extern "C" fn rs_on_pointer_button(button: u32, state: u32, x: f64, y: f64) {
    STATE.with(|c| if let Some(ref mut st) = *c.borrow_mut() {
        if state != 1 {
            if button == 0x110 {
                if st.dragging_opacity { st.dragging_opacity = false; st.theme.save(); }
                st.drag_pending_item = None;
                if st.drag_moving {
                    if let Some(di) = st.drop_target_item {
                        if let Some(target_dir) = st.items.get(di).map(|it| it.path.clone()) {
                            let srcs: Vec<PathBuf> = st.selected.iter().filter_map(|&i| st.items.get(i).map(|it| it.path.clone())).collect();
                            for src in srcs { if src != target_dir { if let Some(fnm) = src.file_name() { let dst = target_dir.join(fnm); if !dst.exists() { let _ = fs::rename(&src, &dst); } } } }
                            st.reload();
                        }
                    }
                    st.drag_moving = false; st.drop_target_item = None;
                }
                st.dragging = false; unsafe { wl_request_redraw(); }
            }
            return;
        }
        if let Some((cx, cy, target)) = st.ctx_menu {
            let citems = st.ctx_items();
            let (cw, ch) = (216.0, (citems.len() as f64) * 29.0 + 10.0);
            let (px, py) = (cx.min(st.w as f64 - cw - 8.0).max(8.0), cy.min(st.h as f64 - ch - 8.0).max(8.0));
            st.ctx_menu = None;
            if button == 0x110 && x >= px && x <= px + cw && y >= py + 5.0 && y <= py + ch - 5.0 {
                if let Some(&act) = citems.get(((y - py - 5.0) / 29.0) as usize) { st.execute_action(act, target); }
            }
            unsafe { wl_request_redraw(); } return;
        }
        if button == 0x111 && x >= 8.0 && x <= 212.0 && y >= 122.0 { if let Some(pi) = st.hover_place { st.ctx_menu = Some((x, y, CtxTarget::SidebarPlace(pi))); unsafe { wl_request_redraw(); } } return; }
        if button == 0x113 { if let Some(p) = st.tabs[st.active_tab].history.pop() { let cur = st.cur_dir().clone(); st.tabs[st.active_tab].forward.push(cur); st.navigate(p, false); unsafe { wl_request_redraw(); } } return; }
        if button == 0x114 { if let Some(n) = st.tabs[st.active_tab].forward.pop() { let cur = st.cur_dir().clone(); st.tabs[st.active_tab].history.push(cur); st.navigate(n, false); unsafe { wl_request_redraw(); } } return; }
        if button == 0x112 {
            if let Some(ti) = st.hover_tab { if ti < st.tabs.len() && st.tabs.len() > 1 { st.tabs.remove(ti); if st.active_tab >= st.tabs.len() { st.active_tab = st.tabs.len() - 1; } st.reload(); unsafe { wl_request_redraw(); } } return; }
            if let Some(pi) = st.hover_place { st.open_place(pi, true); unsafe { wl_request_redraw(); } return; }
            if let Some(hi) = st.hover_item { st.selected.clear(); st.selected.insert(hi); st.execute_action("Open in New Tab", CtxTarget::MainItem(Some(hi))); unsafe { wl_request_redraw(); } return; }
        }
        if button == 0x110 {
            if st.show_properties { st.show_properties = false; unsafe { wl_request_redraw(); } return; }
            if st.chooser.active && y >= st.h as f64 - 68.0 && y <= st.h as f64 - 26.0 {
                let wf = st.w as f64;
                if x >= wf - 190.0 && x <= wf - 102.0 { st.chooser_confirm(); } else if x >= wf - 94.0 && x <= wf - 12.0 { st.chooser_cancel(); } else if x >= 84.0 && x < wf - 198.0 { st.input_mode = InputMode::PickerFilename; }
                unsafe { wl_request_redraw(); } return;
            }
            if st.input_mode == InputMode::Rename { st.commit_rename(); }
            if st.show_settings {
                let (sx, sy, sw, sh) = st.settings_rect();
                if x >= sx && x <= sx + sw && y >= sy && y <= sy + sh {
                    if y >= sy + 50.0 && y <= sy + 76.0 { st.theme.opacity = 0.45 + ((x - (sx + 16.0)) / (sw - 32.0)).clamp(0.0, 1.0) * 0.55; st.dragging_opacity = true; st.theme.save(); }
                    else if y >= sy + 98.0 && y <= sy + 132.0 { for ti in 0..5 { if (x - (sx + 28.0 + (ti as f64) * 46.0)).abs() <= 16.0 { st.theme.bg_preset = ti; st.theme.save(); } } }
                    else if y >= sy + 172.0 && y <= sy + 206.0 {
                        for fi in 0..6 {
                            if (x - (sx + 26.0 + (fi as f64) * 39.0)).abs() <= 16.0 {
                                let mut applied = false;
                                let sel_copy: Vec<usize> = st.selected.iter().copied().collect();
                                for idx in sel_copy {
                                    if let Some(it) = st.items.get(idx) {
                                        if it.is_dir {
                                            st.theme.set_folder_color(&it.path, fi);
                                            applied = true;
                                        }
                                    }
                                }
                                if !applied {
                                    let cur = st.cur_dir().clone();
                                    st.theme.set_folder_color(&cur, fi);
                                    for it in &st.items {
                                        if it.is_dir {
                                            st.theme.set_folder_color(&it.path, fi);
                                        }
                                    }
                                }
                                st.theme.save();
                                st.status_note = format!("Folder color: {}", FOLDER_PALETTES[fi].0);
                            }
                        }
                    }
                    else if y >= sy + 206.0 && y <= sy + 234.0 {
                        let cur = st.cur_dir().clone();
                        let active_c = st.selected.iter().next().and_then(|&i| st.items.get(i)).map(|it| st.theme.get_folder_color(&it.path)).filter(|&c| c > 0).unwrap_or_else(|| { let c = st.theme.get_folder_color(&cur); if c > 0 { c } else { 3 } });
                        let mut cnt = 0;
                        for it in &st.items {
                            if it.is_dir {
                                st.theme.set_folder_color(&it.path, active_c);
                                cnt += 1;
                            }
                        }
                        st.theme.save();
                        st.status_note = format!("Applied {} to {} folder(s)", FOLDER_PALETTES[active_c].0, cnt);
                    }
                    else if y >= sy + 242.0 && y <= sy + 272.0 { st.show_hidden = !st.show_hidden; st.reload(); }
                    else if y >= sy + 278.0 && y <= sy + 310.0 { st.show_preview = !st.show_preview; }
                    unsafe { wl_request_redraw(); } return;
                } else if st.hover_cmd != Some(9) { st.show_settings = false; }
            }
            if let Some(di) = st.hover_dot { match di { 0 => st.show_preview = !st.show_preview, 1 => st.selected.clear(), _ => unsafe { wl_request_close(); } } unsafe { wl_request_redraw(); } return; }
            if let Some(ti) = st.hover_tab { if ti == 99 && st.tabs.len() < 5 { let d = st.cur_dir().clone(); st.tabs.push(FolderTab { dir: d, history: Vec::new(), forward: Vec::new() }); st.active_tab = st.tabs.len() - 1; st.reload(); } else if ti < st.tabs.len() { st.active_tab = ti; st.reload(); } unsafe { wl_request_redraw(); } return; }
            if let Some(ni) = st.hover_nav { match ni { 0 => if let Some(p) = st.tabs[st.active_tab].history.pop() { let cur = st.cur_dir().clone(); st.tabs[st.active_tab].forward.push(cur); st.navigate(p, false); }, 1 => if let Some(n) = st.tabs[st.active_tab].forward.pop() { let cur = st.cur_dir().clone(); st.tabs[st.active_tab].history.push(cur); st.navigate(n, false); }, 2 => if let Some(par) = st.cur_dir().parent().map(|p| p.to_path_buf()) { st.navigate(par, true); }, _ => { st.places = scan_places_and_drives(&st.theme.pinned_folders); st.reload(); } } unsafe { wl_request_redraw(); } return; }
            let wf = st.w as f64;
            if x >= 152.0 && x < wf - 230.0 && y >= 45.0 && y <= 75.0 { st.input_mode = InputMode::AddressPath; st.input_buf = st.cur_dir().display().to_string(); unsafe { wl_request_redraw(); } return; }
            if x >= wf - 222.0 && x <= wf - 12.0 && y >= 45.0 && y <= 75.0 { st.input_mode = InputMode::Filter; st.input_buf.clear(); unsafe { wl_request_redraw(); } return; }
            if let Some(ci) = st.hover_cmd { let t = CtxTarget::MainItem(st.selected.iter().next().copied()); match ci { 0 => st.execute_action("New Folder", t), 1 => st.execute_action("Cut", t), 2 => st.execute_action("Copy", t), 3 => st.execute_action("Paste", t), 4 => st.execute_action("Rename (F2)", t), 5 => st.execute_action("Move to Trash", t), 6 => st.execute_action("Open in Terminal", t), 7 => { st.grid_mode = !st.grid_mode; st.scroll_y = 0.0; } 8 => st.show_preview = !st.show_preview, 9 => st.show_settings = !st.show_settings, _ => {} } unsafe { wl_request_redraw(); } return; }
            if let Some(pi) = st.hover_place { st.open_place(pi, false); unsafe { wl_request_redraw(); } return; }
        }
        let (mx, my, mw, mh) = st.main_rect();
        if x >= mx && x <= mx + mw && y >= my && y <= my + mh {
            if button == 0x110 && y >= my + 4.0 && y <= my + 28.0 {
                let mut fx = mx + 12.0;
                for (fi, &flbl) in ["All", "Folders", "Images", "Docs", "Media"].iter().enumerate() {
                    let fw = (flbl.len() as f64) * 6.5 + 16.0;
                    if x >= fx && x <= fx + fw { st.type_filter = fi; st.scroll_y = 0.0; st.apply_filter(); unsafe { wl_request_redraw(); } return; }
                    fx += fw + 6.0;
                }
            }
            if button == 0x111 {
                if let Some(hi) = st.hover_item { if !st.selected.contains(&hi) { st.selected.clear(); st.selected.insert(hi); } } else { st.selected.clear(); }
                st.ctx_menu = Some((x, y, CtxTarget::MainItem(st.hover_item))); unsafe { wl_request_redraw(); } return;
            }
            if button == 0x110 {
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
                    } else { if !st.selected.contains(&hi) { st.selected.clear(); st.selected.insert(hi); } st.anchor_idx = Some(hi); st.drag_pending_item = Some(hi); st.drag_start = (x, y); st.drag_cur = (x, y); }
                    if st.chooser.active {
                        let names: Vec<String> = st.filtered_indices.iter().filter(|idx| st.selected.contains(idx)).filter_map(|&idx| st.items.get(idx)).filter(|it| !it.is_dir || st.chooser.directory).map(|it| format!("\"{}\"", it.name)).collect();
                        if names.len() > 1 { st.chooser.filename_buf = names.join(" "); } else if names.len() == 1 { st.chooser.filename_buf = names[0].trim_matches('"').into(); }
                    }
                    if dbl { st.drag_pending_item = None; st.execute_action("Open", CtxTarget::MainItem(Some(hi))); }
                } else { if !ctrl && !shift { st.selected.clear(); } st.dragging = true; st.drag_start = (x, y); st.drag_cur = (x, y); }
                unsafe { wl_request_redraw(); }
            }
        }
    });
}

#[no_mangle]
pub extern "C" fn rs_on_scroll(dy: f64) { STATE.with(|c| if let Some(ref mut st) = *c.borrow_mut() { st.scroll_y = (st.scroll_y + dy * 2.8).clamp(0.0, st.max_scroll); unsafe { wl_request_redraw(); } }); }

#[no_mangle]
pub extern "C" fn rs_on_key(keysym: u32, utf32: u32, mods: u32) {
    let ctrl = (mods & 1) != 0;
    STATE.with(|c| if let Some(ref mut st) = *c.borrow_mut() {
        st.mods = mods;
        if st.input_mode != InputMode::None {
            if st.input_mode == InputMode::Rename {
                let mut chs: Vec<char> = st.input_buf.chars().collect();
                match keysym {
                    0xff1b => { st.input_mode = InputMode::None; st.input_buf.clear(); st.rename_idx = None; }
                    0xff0d => st.commit_rename(),
                    0xff51 => { st.rename_sel_all = false; if st.rename_cursor > 0 { st.rename_cursor -= 1; } }
                    0xff53 => { st.rename_sel_all = false; if st.rename_cursor < chs.len() { st.rename_cursor += 1; } }
                    0xff08 => { if st.rename_sel_all { chs.clear(); st.rename_cursor = 0; st.rename_sel_all = false; } else if st.rename_cursor > 0 { chs.remove(st.rename_cursor - 1); st.rename_cursor -= 1; } st.input_buf = chs.into_iter().collect(); }
                    0x0061 | 0x0041 if ctrl => { st.rename_sel_all = true; st.rename_cursor = chs.len(); }
                    _ if !ctrl && utf32 >= 0x20 => if let Some(ch) = char::from_u32(utf32) { if ch != '/' { if st.rename_sel_all { chs.clear(); st.rename_cursor = 0; st.rename_sel_all = false; } let p = st.rename_cursor.min(chs.len()); chs.insert(p, ch); st.rename_cursor = p + 1; st.input_buf = chs.into_iter().collect(); } }
                    _ => {}
                }
                unsafe { wl_request_redraw(); } return;
            }
            match keysym {
                0xff1b => { st.input_mode = InputMode::None; st.input_buf.clear(); st.apply_filter(); }
                0xff08 => { if st.input_mode == InputMode::PickerFilename { st.chooser.filename_buf.pop(); } else { st.input_buf.pop(); st.apply_filter(); } }
                0xff0d => { let (mode, val) = (st.input_mode, st.input_buf.trim().to_string()); st.input_mode = InputMode::None; st.input_buf.clear(); if mode == InputMode::PickerFilename { st.chooser_confirm(); }
                    else if mode == InputMode::ArchivePassword {
                        if let Some(it) = st.selected.iter().next().and_then(|&i| st.items.get(i).cloned()) {
                            let cur = st.cur_dir().clone();
                            match extract_archive_file(&it.path, &cur, Some(&val)) {
                                Ok(()) => { st.reload(); st.status_note = format!("Extracted {}", it.name); }
                                Err(e) => { st.status_note = e; }
                            }
                        }
                    } else if mode == InputMode::AddressPath && !val.is_empty() { let p = PathBuf::from(&val); if p.is_dir() { st.navigate(p, true); } } else if mode == InputMode::NewFolder && !val.is_empty() { let _ = fs::create_dir_all(st.cur_dir().join(&val)); st.reload(); } }
                _ if !ctrl && utf32 >= 0x20 => if let Some(ch) = char::from_u32(utf32) { if st.input_mode == InputMode::PickerFilename { if ch != '/' { st.chooser.filename_buf.push(ch); } } else { st.input_buf.push(ch); if st.input_mode == InputMode::Filter { st.apply_filter(); } } }
                _ => {}
            }
            unsafe { wl_request_redraw(); } return;
        }
        let t = CtxTarget::MainItem(st.selected.iter().next().copied());
        if ctrl {
            match keysym {
                0x0066 | 0x0046 => { st.input_mode = InputMode::Filter; st.input_buf.clear(); }
                0x0068 | 0x0048 => { st.show_hidden = !st.show_hidden; st.reload(); }
                0x0070 | 0x0050 => st.show_preview = !st.show_preview,
                0x0063 | 0x0043 => st.execute_action("Copy", t), 0x0078 | 0x0058 => st.execute_action("Cut", t), 0x0076 | 0x0056 => st.execute_action("Paste", t),
                0x0061 | 0x0041 => st.selected = st.filtered_indices.iter().copied().collect(),
                0x0071 | 0x0051 => unsafe { wl_request_close(); },
                _ => {}
            }
        } else {
            match keysym {
                0xff1b => if st.show_properties { st.show_properties = false; } else if st.chooser.active && st.ctx_menu.is_none() && !st.show_settings { st.chooser_cancel(); } else { st.show_settings = false; st.ctx_menu = None; st.selected.clear(); }
                0xff0d => if (mods & 4) != 0 { st.show_properties = !st.show_properties; } else if st.chooser.active { st.chooser_confirm(); } else { st.execute_action("Open", t); }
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
    let (mut dir, mut ch) = (None, ChooserConfig { active: false, save_mode: false, multiple: false, directory: false, out_file: None, filename_buf: String::new(), hover_btn: None });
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
    unsafe { wl_run_app(1080, 670); }
}
