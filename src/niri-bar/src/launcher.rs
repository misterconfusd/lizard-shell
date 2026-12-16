use std::cell::Cell;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CssProvider, Entry, EventControllerKey,
    GestureClick, Image as GtkImage, Label, ListBox, ListBoxRow, Orientation, PolicyType,
    Popover, Revealer, RevealerTransitionType, ScrolledWindow, SelectionMode, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::RefCell,
    collections::HashSet,
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    os::unix::net::UnixListener,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    rc::Rc,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug)]
struct AppEntry {
    id: String,
    path: PathBuf,
    name: String,
    name_lc: String,
    generic: String,
    generic_lc: String,
    exec: String,
    exec_lc: String,
    icon: String,
    keywords_lc: String,
    terminal: bool,
    pinned: bool,
}

#[derive(Clone, Debug)]
enum ResultItem {
    Math { expr: String, value: String },
    File { name: String, path: PathBuf, is_dir: bool },
    App(AppEntry),
}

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

window, window.background, window.csd, window.sm-window, window.sm-window.background {
    background: transparent;
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
    outline: none;
}
.sm-card { padding: 10px; border-radius: 20px; min-width: 340px; min-height: 0px; }
.sm-header-title { font-size: 9; font-weight: bold; }
.sm-header-sub { font-size: 9; opacity: 0.6; }
.sm-place-chip { border-radius: 999px; padding: 4px 10px; font-size: 9; font-weight: 600; border: none; outline: none; box-shadow: none; background-image: none; }
.sm-ascii-pill { font-family: monospace; font-size: 9; font-weight: bold; padding: 3px 10px; border-radius: 999px; }
.sm-section-card { border-radius: 12px; padding: 8px; }
.sm-pin-btn { border-radius: 10px; padding: 6px 4px; border: none; outline: none; box-shadow: none; background: transparent; background-image: none; }
.sm-pin-lbl { font-size: 9; font-weight: 600; margin-top: 4px; }
.sm-list { background: transparent; }
.sm-row { padding: 7px 10px; border-radius: 10px; transition: all 140ms cubic-bezier(0.22, 1, 0.36, 1); }
.sm-search-badge { font-size: 9; font-weight: bold; padding: 2px 8px; border-radius: 999px; }
.sm-clear-btn { min-width: 22px; max-width: 22px; min-height: 22px; max-height: 22px; border-radius: 999px; padding: 0; border: none; outline: none; box-shadow: none; background: transparent; }
.sm-row-title { font-size: 9; font-weight: 600; }
.sm-row-sub { font-size: 9; opacity: 0.62; }
.sm-math-val { font-size: 9; font-weight: bold; }
.sm-search-pill, .sm-search-pill:focus-within { border-radius: 999px; padding: 0 10px 0 12px; min-height: 36px; border: 0px solid transparent; outline: none; box-shadow: none; }
.sm-search-pill entry,
.sm-search-pill entry:focus,
.sm-search-pill entry:focus-visible,
.sm-search-pill entry text {
    background: transparent;
    background-color: transparent;
    background-image: none;
    border: none;
    border-radius: 0;
    box-shadow: none;
    outline: none;
    min-height: 24px;
    padding: 0 6px;
    margin: 0;
    font-size: 9;
}
.sm-search-pill button.sm-dock-btn, .sm-dock-btn {
    min-width: 24px; min-height: 24px;
    border-radius: 999px;
    padding: 0; margin: 0;
    border: none; outline: none;
    box-shadow: none; background-image: none;
}
.sm-dock-btn image { -gtk-icon-style: symbolic; }
popover, popover.background, popover > contents, popover.background > contents {
    background: transparent;
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
    padding: 0;
}
.sm-ctx-box { padding: 6px; border-radius: 12px; }
.sm-ctx-btn { border-radius: 8px; padding: 6px 10px; font-size: 9; border: none; background: transparent; background-image: none; outline: none; box-shadow: none; }
.sm-ctx-btn image { -gtk-icon-style: symbolic; }
.sm-ctx-btn.danger { color: #f38ba8; }
scrollbar, scrollbar trough, scrollbar slider { min-width: 0; min-height: 0; opacity: 0; background: transparent; border: none; }
scrolledwindow, viewport,
scrolledwindow undershoot.top, scrolledwindow undershoot.bottom,
scrolledwindow overshoot.top, scrolledwindow overshoot.bottom {
    background: transparent;
    background-image: none;
    box-shadow: none;
    border: none;
}
";

fn hex_to_rgba(hx: &str, a: f32) -> String {
    let h = hx.trim_start_matches('#');
    if h.len() >= 6 {
        let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(30);
        let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(30);
        let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(46);
        return format!("rgba({}, {}, {}, {})", r, g, b, a);
    }
    format!("rgba(30, 30, 46, {})", a)
}

fn live_colors() -> (String, String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut bg = "#1e1e2e".to_string();
    let mut surf = "#313244".to_string();
    let mut fg = "#cdd6f4".to_string();
    let mut acc = "#cba6f7".to_string();
    let mut brd = "#45475a".to_string();

    if let Ok(txt) = fs::read_to_string(format!("{}/.config/waybar/colors.css", home)) {
        for line in txt.lines() {
            let parts: Vec<&str> = line.trim().trim_end_matches(';').split_whitespace().collect();
            if parts.len() >= 3 && parts[0] == "@define-color" {
                let val = parts[2].to_string();
                match parts[1] {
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

fn apply_live_css(provider: &CssProvider) {
    let (bg, surf, fg, acc, brd) = live_colors();
    let css = format!(
        "
        window.sm-window, window.sm-window.background, window.sm-window.csd {{ background: transparent; background-image: none; border: none; box-shadow: none; }}
        .sm-card {{ background-color: {bg}; background-clip: padding-box; color: {fg}; border: 2px solid {brd}; border-radius: 20px; }}
        .sm-ascii-pill, .sm-search-badge {{ background-color: {acc_soft}; color: {acc}; border: 1px solid {acc_mid}; }}
        .sm-clear-btn {{ color: {fg}; opacity: 0.7; }}
        .sm-clear-btn:hover {{ background-color: {surf_hover}; opacity: 1.0; }}
        .sm-section-card {{ background-color: {surf_card}; border: 1px solid {brd_soft}; }}
        .sm-place-chip {{ background-color: {surf}; color: {fg}; }}
        .sm-place-chip:hover {{ background-color: {acc}; color: {bg}; }}
        .sm-pin-btn {{ color: {fg}; }}
        .sm-pin-btn:hover {{ background-color: {surf}; color: {acc}; }}
        list.sm-list row {{
            background: transparent;
            background-image: none;
            color: {fg};
            border-radius: 10px;
            padding: 0;
            margin: 1px 0;
            outline-style: none;
            border: 1px solid transparent;
            box-shadow: none;
        }}
        list.sm-list row:hover {{ background-color: {surf_hover}; }}
        list.sm-list row:selected {{
            background-color: {acc_soft};
            color: {fg};
            border: 1px solid {acc_mid};
        }}
        list.sm-list row:selected .sm-row-title {{ color: {acc}; }}
        .sm-math-val {{ color: {acc}; }}
        .sm-search-pill, .sm-search-pill:focus-within {{ background-color: {surf}; border: none; outline: none; box-shadow: none; }}
        .sm-search-pill entry {{ color: {fg}; caret-color: {acc}; }}
        .sm-search-pill button.sm-dock-btn, .sm-dock-btn {{ background-color: {surf}; color: {fg}; }}
        .sm-dock-btn:hover {{ background-color: {acc}; color: {bg}; }}
        .sm-ctx-box {{ background-color: {bg}; color: {fg}; border: 2px solid {acc}; }}
        .sm-ctx-btn {{ color: {fg}; }}
        .sm-ctx-btn:hover {{ background-color: {surf}; color: {acc}; }}
        .sm-ctx-btn.danger:hover {{ background-color: rgba(243, 139, 168, 0.2); color: #f38ba8; }}
        tooltip, tooltip.background, tooltip.csd {{ background: transparent; border: none; box-shadow: none; padding: 0; }}
        tooltip > box {{ background-color: {bg}; background-clip: padding-box; color: {fg}; border: 1px solid {brd_soft}; border-radius: 999px; padding: 3px 10px; box-shadow: none; }}
        tooltip label {{ color: {fg}; font-size: 7.8pt; font-weight: 500; padding: 0; }}
        ",
        bg = bg,
        surf = surf,
        fg = fg,
        acc = acc,
        brd = brd,
        surf_card = hex_to_rgba(&surf, 0.38),
        surf_hover = hex_to_rgba(&surf, 0.55),
        brd_soft = hex_to_rgba(&brd, 0.45),
        acc_soft = hex_to_rgba(&acc, 0.18),
        acc_mid = hex_to_rgba(&acc, 0.50),
    );
    provider.load_from_data(&css);
}

// Lightweight recursive descent math evaluator for expressions like 1+1, (25*4)/2, 2^10
fn eval_math(expr: &str) -> Option<String> {
    let s: String = expr.chars().filter(|c| !c.is_whitespace()).collect();
    if s.len() < 3 || !s.chars().any(|c| "+-*/^%".contains(c)) {
        return None;
    }
    if !s.chars().all(|c| c.is_ascii_digit() || "+-*/^%.()".contains(c)) {
        return None;
    }
    let bytes = s.as_bytes();
    let mut pos = 0;

    fn parse_expr(b: &[u8], p: &mut usize) -> Option<f64> {
        let mut val = parse_term(b, p)?;
        while *p < b.len() {
            match b[*p] {
                b'+' => { *p += 1; val += parse_term(b, p)?; }
                b'-' => { *p += 1; val -= parse_term(b, p)?; }
                _ => break,
            }
        }
        Some(val)
    }

    fn parse_term(b: &[u8], p: &mut usize) -> Option<f64> {
        let mut val = parse_pow(b, p)?;
        while *p < b.len() {
            match b[*p] {
                b'*' => { *p += 1; val *= parse_pow(b, p)?; }
                b'/' => {
                    *p += 1;
                    let d = parse_pow(b, p)?;
                    if d == 0.0 { return None; }
                    val /= d;
                }
                b'%' => {
                    *p += 1;
                    let d = parse_pow(b, p)?;
                    if d == 0.0 { return None; }
                    val %= d;
                }
                _ => break,
            }
        }
        Some(val)
    }

    fn parse_pow(b: &[u8], p: &mut usize) -> Option<f64> {
        let base = parse_factor(b, p)?;
        if *p < b.len() && b[*p] == b'^' {
            *p += 1;
let exp = parse_pow(b, p)?;
return Some(base.powf(exp));
}
Some(base)
}
fn parse_factor(b: &[u8], p: &mut usize) -> Option<f64> {
if *p >= b.len() { return None; }
if b[*p] == b'-' {
*p += 1;
return Some(-parse_factor(b, p)?);
}
if b[*p] == b'(' {
*p += 1;
let val = parse_expr(b, p)?;
if *p >= b.len() || b[*p] != b')' { return None; }
*p += 1;
return Some(val);
}
let start = *p;
while *p < b.len() && (b[*p].is_ascii_digit() || b[*p] == b'.') {
*p += 1;
}
if start == *p { return None; }
std::str::from_utf8(&b[start..*p]).ok()?.parse::<f64>().ok()
}
let res = parse_expr(bytes, &mut pos)?;
if pos != bytes.len() || !res.is_finite() {
return None;
}
if (res.fract()).abs() < 1e-9 {
Some(format!("{}", res.round() as i64))
} else {
let formatted = format!("{:.6}", res);
Some(formatted.trim_end_matches('0').trim_end_matches('.').to_string())
}
}
static FILE_INDEX: std::sync::OnceLock<std::sync::Mutex<Vec<(String, String, PathBuf, bool)>>> = std::sync::OnceLock::new();
static INDEX_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn ensure_file_index() {
    if INDEX_STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let home = std::env::var("HOME").unwrap_or_default();
        let roots = [
            format!("{}/Music", home),
            format!("{}/Documents", home),
            format!("{}/Downloads", home),
            format!("{}/Pictures", home),
            format!("{}/Videos", home),
            format!("{}/Desktop", home),
            format!("{}/niri-mocha-dotfiles", home),
        ];
        let mut idx = Vec::with_capacity(4096);
        for root in &roots {
            let p = Path::new(root);
            if !p.exists() { continue; }
            let mut stack = vec![(p.to_path_buf(), 0usize)];
            while let Some((dir, depth)) = stack.pop() {
                if depth > 5 { continue; }
                if let Ok(entries) = fs::read_dir(&dir) {
                    for entry in entries.flatten() {
                        let fname = entry.file_name().to_string_lossy().to_string();
                        if fname.starts_with('.') || fname == "target" || fname == "node_modules" || fname == "__pycache__" {
                            continue;
                        }
                        let path = entry.path();
                        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                        let fname_lc = fname.to_lowercase();
                        idx.push((fname, fname_lc, path.clone(), is_dir));
                        if is_dir && depth < 5 {
                            stack.push((path, depth + 1));
                        }
                    }
                }
            }
        }
        idx.shrink_to_fit();
        let store = FILE_INDEX.get_or_init(|| std::sync::Mutex::new(Vec::new()));
        if let Ok(mut guard) = store.lock() {
            *guard = idx;
        }
        unsafe { libc::malloc_trim(0); }
    });
}

fn search_files(query: &str) -> Vec<(String, PathBuf, bool)> {
    ensure_file_index();
    let q = query.trim().trim_start_matches('/').to_lowercase();
    if q.len() < 2 {
        return Vec::new();
    }
    let store = FILE_INDEX.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    let mut results = Vec::new();
    if let Ok(guard) = store.lock() {
        for (fname, fname_lc, path, is_dir) in guard.iter() {
            if fname_lc.contains(&q) {
                results.push((fname.clone(), path.clone(), *is_dir));
                if results.len() >= 12 {
                    break;
                }
            }
        }
    }
    results
}

fn make_app_icon(icon_str: &str, size: i32) -> GtkImage {
    let img = if icon_str.starts_with('/') && Path::new(icon_str).exists() {
        GtkImage::from_file(icon_str)
    } else if let Some(disp) = gtk4::gdk::Display::default() {
        let theme = gtk4::IconTheme::for_display(&disp);
        if theme.has_icon(icon_str) {
            GtkImage::from_icon_name(icon_str)
        } else {
            GtkImage::from_icon_name("application-x-executable-symbolic")
        }
    } else {
        GtkImage::from_icon_name("application-x-executable-symbolic")
    };
    img.set_pixel_size(size);
    img
}

fn pinned_file() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(format!("{}/.config/start-menu/pinned.txt", home))
}

fn load_pinned() -> HashSet<String> {
    let path = pinned_file();
    if !path.exists() {
        let defaults = ["foot.desktop", "thunar.desktop", "brave-browser.desktop", "btop.desktop"];
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&path, defaults.join("\n"));
    }
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn toggle_pin(app_id: &str) {
    let mut set = load_pinned();
    if !set.remove(app_id) {
        set.insert(app_id.to_string());
    }
    let path = pinned_file();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut list: Vec<String> = set.into_iter().collect();
    list.sort();
    let _ = fs::write(path, list.join("\n"));
}

fn add_to_desktop(app: &AppEntry) {
    let home = std::env::var("HOME").unwrap_or_default();
    let desktop_dir = PathBuf::from(format!("{}/Desktop", home));
    let _ = fs::create_dir_all(&desktop_dir);
    let dst = desktop_dir.join(&app.id);
    if fs::copy(&app.path, &dst).is_ok() {
        if let Ok(meta) = fs::metadata(&dst) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(&dst, perms);
        }
        spawn_bg("notify-send", &["Start Menu", &format!("Added {} to Desktop", app.name)]);
    }
}

fn hide_app_entry(app: &AppEntry) {
    let home = std::env::var("HOME").unwrap_or_default();
    let local_apps = PathBuf::from(format!("{}/.local/share/applications", home));
    let _ = fs::create_dir_all(&local_apps);
    let dst = local_apps.join(&app.id);
    if let Ok(mut content) = fs::read_to_string(&app.path) {
        if !content.contains("NoDisplay=") {
            content.push_str("\nNoDisplay=true\n");
        } else {
            content = content.replace("NoDisplay=false", "NoDisplay=true");
        }
        let _ = fs::write(dst, content);
        spawn_bg("notify-send", &["Start Menu", &format!("Hidden {} from menu", app.name)]);
    }
}

fn uninstall_app(app: &AppEntry) {
    let real_path = fs::canonicalize(&app.path).unwrap_or_else(|_| app.path.clone());
    let path_str = real_path.to_string_lossy().to_string();
    let out = Command::new("pacman")
        .args(["-Qoq", &path_str])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    if out.is_empty() {
        spawn_bg("notify-send", &["Uninstall", &format!("No pacman package owns {}", app.id)]);
    } else {
        let cmd = format!("echo 'Uninstalling {} ({})...'; sudo pacman -Rns {}; read -p 'Press Enter to close...'", app.name, out, out);
        spawn_bg("foot", &["-e", "sh", "-c", &cmd]);
    }
}

fn clean_exec_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = raw.chars().peekable();

    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == '\\' {
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    }
                } else if c == q {
                    quote = None;
                } else {
                    cur.push(c);
                }
            }
            None => {
                if c == '\'' || c == '"' {
                    quote = Some(c);
                } else if c == '\\' {
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    }
                } else if c.is_whitespace() {
                    if !cur.is_empty() {
                        if !cur.starts_with('%') {
                            args.push(std::mem::take(&mut cur));
                        } else {
                            cur.clear();
                        }
                    }
                } else {
                    cur.push(c);
                }
            }
        }
    }
    if !cur.is_empty() && !cur.starts_with('%') {
        args.push(cur);
    }
    args
}

fn clean_exec(raw: &str) -> String {
    clean_exec_args(raw).join(" ")
}

fn parse_desktop_file(path: &Path, id: &str, pinned: bool) -> Option<AppEntry> {
    let content = fs::read_to_string(path).ok()?;
    let mut in_entry = false;
    let mut name = String::new();
    let mut generic = String::new();
    let mut exec = String::new();
    let mut icon = String::from("application-x-executable-symbolic");
    let mut keywords = String::new();
    let mut no_display = false;
    let mut hidden = false;
    let mut terminal = false;
    let mut entry_type = String::new();

    for line in content.lines() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            in_entry = t == "[Desktop Entry]";
            continue;
        }
        if !in_entry || t.starts_with('#') || !t.contains('=') {
            continue;
        }
        let (k, v) = t.split_once('=')?;
        match k.trim() {
            "Type" => entry_type = v.trim().to_string(),
            "Name" if name.is_empty() => name = v.trim().to_string(),
            "GenericName" if generic.is_empty() => generic = v.trim().to_string(),
            "Comment" if generic.is_empty() => generic = v.trim().to_string(),
            "Exec" if exec.is_empty() => exec = clean_exec(v.trim()),
            "Icon" => icon = v.trim().to_string(),
            "Keywords" => keywords = v.trim().to_string(),
            "NoDisplay" => no_display = v.trim().eq_ignore_ascii_case("true"),
            "Hidden" => hidden = v.trim().eq_ignore_ascii_case("true"),
            "Terminal" => terminal = v.trim().eq_ignore_ascii_case("true"),
            _ => {}
        }
    }

    if entry_type != "Application" || no_display || hidden || name.is_empty() || exec.is_empty() {
        return None;
    }

    let name_lc = name.to_lowercase();
    let generic_lc = generic.to_lowercase();
    let exec_lc = exec.to_lowercase();
    let keywords_lc = keywords.to_lowercase();
    Some(AppEntry {
        id: id.to_string(),
        path: path.to_path_buf(),
        name,
        name_lc,
        generic,
        generic_lc,
        exec,
        exec_lc,
        icon,
        keywords_lc,
        terminal,
        pinned,
    })
}

fn load_apps() -> Vec<AppEntry> {
    let home = std::env::var("HOME").unwrap_or_default();
    let dirs = vec![
        PathBuf::from(format!("{}/.local/share/applications", home)),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/usr/share/applications"),
    ];

    let pinned_set = load_pinned();
    let mut seen = HashSet::new();
    let mut apps = Vec::new();

    for dir in dirs {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) == Some("desktop") {
                    if let Some(fname) = p.file_name().and_then(|s| s.to_str()) {
                        if seen.contains(fname) {
                            continue;
                        }
                        seen.insert(fname.to_string());
                        if let Some(app) = parse_desktop_file(&p, fname, pinned_set.contains(fname)) {
                            apps.push(app);
                        }
                    }
                }
            }
        }
    }

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

fn launch_app(app: &AppEntry, force_terminal: bool) {
    let mut parts = clean_exec_args(&app.exec);
    if parts.is_empty() {
        return;
    }
    if app.terminal || force_terminal {
        let mut term_args = vec!["-e".to_string()];
        term_args.append(&mut parts);
        let _ = Command::new("foot")
            .args(&term_args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    } else {
        let prog = parts.remove(0);
        let _ = Command::new(prog)
            .args(&parts)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

fn spawn_bg(prog: &str, args: &[&str]) {
    let _ = Command::new(prog)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn make_ctx_btn(icon_name: &str, label: &str, danger: bool) -> Button {
    let btn = Button::new();
    btn.add_css_class("sm-ctx-btn");
    if danger {
        btn.add_css_class("danger");
    }
    let hb = GtkBox::new(Orientation::Horizontal, 8);
    let ico = GtkImage::from_icon_name(icon_name);
    ico.set_pixel_size(15);
    let lbl = Label::new(Some(label));
    lbl.set_xalign(0.0);
    hb.append(&ico);
    hb.append(&lbl);
    btn.set_child(Some(&hb));
    btn
}

fn attach_ctx_menu(
    widget: &impl IsA<gtk4::Widget>,
    app: &AppEntry,
    on_reload: Rc<dyn Fn()>,
    hide_panel: Rc<dyn Fn()>,
) {
    let gesture = GestureClick::new();
    gesture.set_button(3);
    let app_clone = app.clone();
    let parent_w = widget.clone().upcast::<gtk4::Widget>();

    gesture.connect_pressed(move |_, _, _, _| {
        let pop = Popover::new();
        pop.set_parent(&parent_w);
        pop.set_has_arrow(false);

        let menu_box = GtkBox::new(Orientation::Vertical, 2);
        menu_box.add_css_class("sm-ctx-box");

        let pin_txt = if app_clone.pinned { "Unpin" } else { "Pin to Top" };
        let b_pin = make_ctx_btn("view-pin-symbolic", pin_txt, false);
        let b_desk = make_ctx_btn("user-desktop-symbolic", "Add to Desktop", false);
        let b_term = make_ctx_btn("utilities-terminal-symbolic", "Run in Terminal", false);
        let b_hide = make_ctx_btn("view-conceal-symbolic", "Hide App", false);
        let b_uninst = make_ctx_btn("edit-delete-symbolic", "Uninstall", true);

        menu_box.append(&b_pin);
        menu_box.append(&b_desk);
        menu_box.append(&b_term);
        menu_box.append(&b_hide);
        menu_box.append(&b_uninst);
        pop.set_child(Some(&menu_box));

        {
            let pop = pop.clone();
            let id = app_clone.id.clone();
            let reload = on_reload.clone();
            b_pin.connect_clicked(move |_btn| { pop.popdown(); toggle_pin(&id); reload(); });
        }
        {
            let pop = pop.clone();
            let app_c = app_clone.clone();
            let h = hide_panel.clone();
            b_desk.connect_clicked(move |_btn| { pop.popdown(); add_to_desktop(&app_c); h(); });
        }
        {
            let pop = pop.clone();
let app_c = app_clone.clone();
let h = hide_panel.clone();
b_term.connect_clicked(move |_btn| { pop.popdown(); launch_app(&app_c, true); h(); });
}
{
let pop = pop.clone();
let app_c = app_clone.clone();
let reload = on_reload.clone();
b_hide.connect_clicked(move |_btn| { pop.popdown(); hide_app_entry(&app_c); reload(); });
}
{
let pop = pop.clone();
let app_c = app_clone.clone();
let h = hide_panel.clone();
b_uninst.connect_clicked(move |_btn| { pop.popdown(); uninstall_app(&app_c); h(); });
}
pop.popup();
});
widget.add_controller(gesture);
}
fn activate_result(item: &ResultItem, hide_panel: &Rc<dyn Fn()>) {
match item {
ResultItem::Math { value, .. } => {
if let Ok(mut child) = Command::new("wl-copy").stdin(Stdio::piped()).spawn() {
if let Some(mut stdin) = child.stdin.take() {
let _ = stdin.write_all(value.as_bytes());
}
}
spawn_bg("notify-send", &["Calculator", &format!("Copied {} to clipboard", value)]);
hide_panel();
}
ResultItem::File { path, .. } => {
let p_str = path.to_string_lossy().to_string();
spawn_bg("xdg-open", &[&p_str]);
hide_panel();
}
ResultItem::App(app) => {
launch_app(app, false);
hide_panel();
}
}
}
fn rebuild_ui(
pinned_row: &GtkBox,
list: &ListBox,
all_apps: &Rc<RefCell<Vec<AppEntry>>>,
query: &str,
shown_items: &Rc<RefCell<Vec<ResultItem>>>,
on_reload: &Rc<dyn Fn()>,
hide_panel: &Rc<dyn Fn()>,
) {
while let Some(c) = pinned_row.first_child() {
pinned_row.remove(&c);
}
while let Some(c) = list.first_child() {
list.remove(&c);
}
let apps_snapshot = all_apps.borrow().clone();
let pinned_apps: Vec<AppEntry> = apps_snapshot.iter().filter(|a| a.pinned).take(14).cloned().collect();
if pinned_apps.is_empty() || !query.trim().is_empty() {
if let Some(p) = pinned_row.parent() { p.set_visible(false); }
} else {
if let Some(p) = pinned_row.parent() { p.set_visible(true); }
for app in &pinned_apps {
let btn = Button::new();
btn.add_css_class("sm-pin-btn");
let vb = GtkBox::new(Orientation::Vertical, 0);
vb.set_halign(Align::Center);
let ico = make_app_icon(&app.icon, 30);
let lbl = Label::new(Some(&app.name));
lbl.add_css_class("sm-pin-lbl");
lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
lbl.set_max_width_chars(8);
vb.append(&ico);
vb.append(&lbl);
btn.set_child(Some(&vb));
let app_c = app.clone();
let h = hide_panel.clone();
btn.connect_clicked(move |_btn| {
launch_app(&app_c, false);
h();
});
attach_ctx_menu(&btn, app, on_reload.clone(), hide_panel.clone());
pinned_row.append(&btn);
}
}
let mut items: Vec<ResultItem> = Vec::new();
let q = query.trim().to_lowercase();
// 1. Math expression check (e.g. 1+1, 25*4, 2^10)
if let Some(ans) = eval_math(query) {
items.push(ResultItem::Math {
expr: query.trim().to_string(),
value: ans,
});
}
// 2. Matching applications (using precomputed lowercase fields)
let mut filtered_apps: Vec<AppEntry> = apps_snapshot
.into_iter()
.filter(|a| {
if q.is_empty() {
return true;
}
if q.starts_with('/') {
return false;
}
a.name_lc.contains(&q)
|| a.generic_lc.contains(&q)
|| a.keywords_lc.contains(&q)
|| a.exec_lc.contains(&q)
})
.collect();
if !q.is_empty() {
filtered_apps.sort_by_key(|a| {
if a.name_lc.starts_with(&q) { 0 } else if a.name_lc.contains(&q) { 1 } else { 2 }
});
}
for app in filtered_apps {
items.push(ResultItem::App(app));
}
// 3. Matching folders & files when searching
if q.len() >= 2 {
for (fname, fpath, is_dir) in search_files(&q) {
items.push(ResultItem::File {
name: fname,
path: fpath,
is_dir,
});
}
}
*shown_items.borrow_mut() = items.clone();
for item in items.iter().take(24) {
let row = ListBoxRow::new();
let hb = GtkBox::new(Orientation::Horizontal, 10);
hb.add_css_class("sm-row");
match item {
ResultItem::Math { expr, value } => {
let ico = GtkImage::from_icon_name("accessories-calculator-symbolic");
ico.set_pixel_size(22);
hb.append(&ico);
let title = Label::new(Some(&format!("= {}", value)));
title.add_css_class("sm-math-val");
title.set_xalign(0.0);
title.set_hexpand(true);
hb.append(&title);
let desc = Label::new(Some(&format!("{} (Enter to copy)", expr)));
desc.add_css_class("sm-row-sub");
hb.append(&desc);
}
ResultItem::File { name, path, is_dir } => {
let icon_name = if *is_dir { "folder-symbolic" } else { "text-x-generic-symbolic" };
let ico = GtkImage::from_icon_name(icon_name);
ico.set_pixel_size(22);
hb.append(&ico);
let title = Label::new(Some(&name));
title.add_css_class("sm-row-title");
title.set_xalign(0.0);
title.set_hexpand(true);
title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
hb.append(&title);
let parent_hint = path
.parent()
.and_then(|p| p.file_name())
.map(|n| n.to_string_lossy().to_string())
.unwrap_or_default();
let desc = Label::new(Some(&parent_hint));
desc.add_css_class("sm-row-sub");
hb.append(&desc);
}
ResultItem::App(app) => {
let ico = make_app_icon(&app.icon, 22);
hb.append(&ico);
let title = Label::new(Some(&app.name));
title.add_css_class("sm-row-title");
title.set_xalign(0.0);
title.set_hexpand(true);
title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
hb.append(&title);
if !app.generic.is_empty() {
let desc = Label::new(Some(&app.generic));
desc.add_css_class("sm-row-sub");
desc.set_xalign(1.0);
desc.set_ellipsize(gtk4::pango::EllipsizeMode::End);
desc.set_max_width_chars(18);
hb.append(&desc);
}
attach_ctx_menu(&row, &app, on_reload.clone(), hide_panel.clone());
}
}
row.set_child(Some(&hb));
list.append(&row);
}
if let Some(first) = list.row_at_index(0) {
list.select_row(Some(&first));
}
}
pub fn mount(app: &Application) {
    let start_hidden = true;

let display = gtk4::gdk::Display::default().expect("No display");
let static_provider = CssProvider::new();
static_provider.load_from_data(STATIC_CSS);
gtk4::style_context_add_provider_for_display(
&display,
&static_provider,
gtk4::STYLE_PROVIDER_PRIORITY_USER,
);
let dynamic_provider = CssProvider::new();
apply_live_css(&dynamic_provider);
gtk4::style_context_add_provider_for_display(
&display,
&dynamic_provider,
gtk4::STYLE_PROVIDER_PRIORITY_USER + 1,
);
let win = Window::builder()
.application(app)
.default_width(360)
.default_height(1)
.resizable(false)
.decorated(false)
.build();
win.add_css_class("sm-window");
win.init_layer_shell();
win.set_layer(Layer::Overlay);
win.set_anchor(Edge::Bottom, false);
win.set_anchor(Edge::Left, false);
win.set_margin(Edge::Bottom, 0);
win.set_margin(Edge::Left, 0);
win.set_keyboard_mode(KeyboardMode::OnDemand);
let card = GtkBox::new(Orientation::Vertical, 6);
card.add_css_class("sm-card");

let pinned_row = GtkBox::new(Orientation::Horizontal, 0);
pinned_row.set_visible(false);
let ascii_badge = Label::new(None);
let top_revealer = Revealer::new();

let list_card = GtkBox::new(Orientation::Vertical, 0);
list_card.add_css_class("sm-section-card");
list_card.set_vexpand(true);
let scroll = ScrolledWindow::new(); scroll.set_min_content_height(276); scroll.set_vexpand(true); scroll.set_hexpand(true);
scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
scroll.set_kinetic_scrolling(true);
scroll.set_vexpand(true);
let list = ListBox::new();
list.set_selection_mode(SelectionMode::Single);
list.add_css_class("sm-list");
scroll.set_child(Some(&list));
list_card.append(&scroll);
card.append(&list_card);
let search_pill = GtkBox::new(Orientation::Horizontal, 4);
search_pill.add_css_class("sm-search-pill");
search_pill.set_hexpand(true);
search_pill.set_valign(Align::Center);
let search_icon = GtkImage::from_icon_name("system-search-symbolic");
search_icon.set_pixel_size(15);
let search = Entry::new();
search.set_placeholder_text(Some("Apps, files, or 1+1..."));
search.set_hexpand(true);
search.set_width_chars(1);

let match_badge = Label::new(Some(""));
match_badge.add_css_class("sm-search-badge");
match_badge.set_valign(Align::Center);
match_badge.set_visible(false);

let clear_btn = Button::new();
clear_btn.add_css_class("sm-clear-btn");
clear_btn.set_can_focus(false);
clear_btn.set_valign(Align::Center);
clear_btn.set_visible(false);
let clear_ico = GtkImage::from_icon_name("edit-clear-symbolic");
clear_ico.set_pixel_size(13);
clear_btn.set_child(Some(&clear_ico));
{
    let s_c = search.clone();
    clear_btn.connect_clicked(move |_btn| {
        s_c.set_text("");
        s_c.grab_focus();
    });
}

search_pill.append(&search_icon);
search_pill.append(&search);
search_pill.append(&match_badge);
search_pill.append(&clear_btn);
card.append(&search_pill);
let make_dock_btn = |icons: &[&str], tip: &str| -> Button {
            let b = Button::new();
            b.add_css_class("sm-dock-btn");
            b.set_size_request(24, 24);
            b.set_valign(Align::Center);
            b.set_halign(Align::Center);
            b.set_tooltip_text(Some(tip));

            let chosen = if let Some(disp) = gtk4::gdk::Display::default() {
                let theme = gtk4::IconTheme::for_display(&disp);
                icons.iter().copied().find(|name| theme.has_icon(name)).unwrap_or(icons[0])
            } else {
                icons[0]
            };

            let center_box = GtkBox::new(Orientation::Horizontal, 0);
            center_box.set_hexpand(false);
            center_box.set_vexpand(true);
            center_box.set_halign(Align::Center);
            center_box.set_valign(Align::Center);

            let img = GtkImage::from_icon_name(chosen);
            img.set_pixel_size(16);
            img.set_halign(Align::Center);
            img.set_valign(Align::Center);
            center_box.append(&img);
            b.set_child(Some(&center_box));
            b
        };

        let btn_files = make_dock_btn(&["system-file-manager-symbolic", "folder-open-symbolic", "folder-symbolic"], "Files");
        let btn_term = make_dock_btn(&["terminal-symbolic", "utilities-terminal-symbolic"], "Terminal");
        let btn_theme = make_dock_btn(&["preferences-desktop-theme-symbolic", "preferences-color-symbolic", "applications-graphics-symbolic"], "Theme Studio");
        let btn_power = make_dock_btn(&["system-shutdown-symbolic"], "Power Menu");

        search_pill.append(&btn_power);
let slide_rev = Revealer::builder().transition_type(RevealerTransitionType::Crossfade).transition_duration(150).reveal_child(false).build();
slide_rev.set_child(Some(&card));
win.set_child(Some(&slide_rev));
let all_apps = Rc::new(RefCell::new(load_apps()));
let shown_items: Rc<RefCell<Vec<ResultItem>>> = Rc::new(RefCell::new(Vec::new()));
let last_hide = Rc::new(RefCell::new(Instant::now() - Duration::from_secs(5)));
let popover_open = Rc::new(Cell::new(false));
let panel_gen = Rc::new(Cell::new(0u64));
// Animate ASCII wave + clock only when window is visible (0% CPU when hidden)
{
let win_c = win.clone();
let badge_c = ascii_badge.clone();
let frames = ["⣾⣽⣻⢿", "⣽⣻⢿⡿", "⣻⢿⡿⣟", "⢿⡿⣟⣯", "⡿⣟⣯⣷", "⣟⣯⣷⣾", "⣯⣷⣾⣽", "⣷⣾⣽⣻"];
let mut tick: usize = 0;
glib::timeout_add_local(Duration::from_millis(140), move || {
if win_c.is_visible() {
let now_secs = std::time::SystemTime::now()
.duration_since(std::time::UNIX_EPOCH)
.map(|d| d.as_secs())
.unwrap_or(0);
// Format local HH:MM via libc localtime
let mut tm: libc::tm = unsafe { std::mem::zeroed() };
let t_val = now_secs as libc::time_t;
unsafe { libc::localtime_r(&t_val, &mut tm); }
let text = format!("{}  {:02}:{:02}:{:02}", frames[tick % frames.len()], tm.tm_hour, tm.tm_min, tm.tm_sec);
badge_c.set_text(&text);
tick = tick.wrapping_add(1);
}
glib::ControlFlow::Continue
});
}
let hide_panel: Rc<dyn Fn()> = {
    let win = win.clone();
    let slide_rev = slide_rev.clone();
    let search = search.clone();
    let last_hide = last_hide.clone();
    let panel_gen = panel_gen.clone();
    Rc::new(move || {
        if win.is_visible() {
            let gen = panel_gen.get().wrapping_add(1);
            panel_gen.set(gen);
            *last_hide.borrow_mut() = Instant::now();
            win.set_keyboard_mode(KeyboardMode::None);
            slide_rev.set_reveal_child(false);
            let w_c = win.clone();
            let s_c = search.clone();
            let gen_c = panel_gen.clone();
            glib::timeout_add_local_once(Duration::from_millis(150), move || {
                if gen_c.get() != gen {
                    return;
                }
                w_c.set_visible(false);
                if !s_c.text().is_empty() { s_c.set_text(""); }
            });
        }
    })
};

    let hide = hide_panel.clone();
    let pop_flag = popover_open.clone();
    win.connect_is_active_notify(move |w| {
        if w.is_visible() && !w.is_active() && !pop_flag.get() {
            hide();
        }
    });

let on_reload: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
let reload_fn: Rc<dyn Fn()> = {
let pinned_row = pinned_row.clone();
let list = list.clone();
let all_apps = all_apps.clone();
let shown_items = shown_items.clone();
let search = search.clone();
let hide_panel = hide_panel.clone();
let on_reload_ref = on_reload.clone();
Rc::new(move || {
*all_apps.borrow_mut() = load_apps();
if let Some(cb) = on_reload_ref.borrow().as_ref() {
rebuild_ui(&pinned_row, &list, &all_apps, &search.text(), &shown_items, cb, &hide_panel);
}
})
};
*on_reload.borrow_mut() = Some(reload_fn.clone());
{
    let all_apps_bg = all_apps.clone();
    let pinned_bg = pinned_row.clone();
    let list_bg = list.clone();
    let shown_bg = shown_items.clone();
    let reload_bg = reload_fn.clone();
    let hide_bg = hide_panel.clone();
    let (tx, rx) = std::sync::mpsc::channel::<Vec<AppEntry>>();
    ensure_file_index();
    std::thread::spawn(move || {
        let _ = tx.send(load_apps());
    });
    glib::timeout_add_local(Duration::from_millis(15), move || {
        if let Ok(apps) = rx.try_recv() {
            *all_apps_bg.borrow_mut() = apps;
            rebuild_ui(&pinned_bg, &list_bg, &all_apps_bg, "", &shown_bg, &reload_bg, &hide_bg);
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}
{
let hide = hide_panel.clone();
btn_files.connect_clicked(move |_btn| { hide(); spawn_bg("thunar", &[]); });
}
{
let hide = hide_panel.clone();
btn_term.connect_clicked(move |_btn| { hide(); spawn_bg("foot", &[]); });
}
{
let hide = hide_panel.clone();
btn_theme.connect_clicked(move |_btn| { hide(); spawn_bg("theme-studio", &[]); });
}
// Native rounded Power Menu popover directly on the Power button
{
let hide = hide_panel.clone();
let p_btn = btn_power.clone();
let pop_flag = popover_open.clone();
btn_power.connect_clicked(move |_btn| {
pop_flag.set(true);
let pop = Popover::new();
{
    let pf = pop_flag.clone();
    pop.connect_closed(move |_| {
        pf.set(false);
    });
}
pop.set_parent(&p_btn);
pop.set_has_arrow(false);
let box_p = GtkBox::new(Orientation::Vertical, 2);
box_p.add_css_class("sm-ctx-box");
let b_susp = make_ctx_btn("weather-clear-night-symbolic", "Suspend", false);
let b_reb = make_ctx_btn("view-refresh-symbolic", "Reboot", false);
let b_off = make_ctx_btn("system-shutdown-symbolic", "Shutdown", true);
let b_out = make_ctx_btn("system-log-out-symbolic", "Logout Niri", false);
box_p.append(&b_susp);
box_p.append(&b_reb);
box_p.append(&b_off);
box_p.append(&b_out);
pop.set_child(Some(&box_p));
{
let pop = pop.clone(); let h = hide.clone();
b_susp.connect_clicked(move |_btn| { pop.popdown(); h(); spawn_bg("sh", &["-c", "systemctl suspend || loginctl suspend"]); });
}
{
let pop = pop.clone(); let h = hide.clone();
b_reb.connect_clicked(move |_btn| { pop.popdown(); h(); spawn_bg("sh", &["-c", "systemctl reboot || loginctl reboot"]); });
}
{
let pop = pop.clone(); let h = hide.clone();
b_off.connect_clicked(move |_btn| { pop.popdown(); h(); spawn_bg("sh", &["-c", "systemctl poweroff || loginctl poweroff"]); });
}
{
let pop = pop.clone(); let h = hide.clone();
b_out.connect_clicked(move |_btn| { pop.popdown(); h(); spawn_bg("niri", &["msg", "action", "quit"]); });
}
pop.popup();
});
}
{
let pinned_row = pinned_row.clone();
let list = list.clone();
let all_apps = all_apps.clone();
let shown_items = shown_items.clone();
let reload = reload_fn.clone();
let hide = hide_panel.clone();
{
    let top_rev = top_revealer.clone();
    let badge = match_badge.clone();
    let clr = clear_btn.clone();
    let shown_c = shown_items.clone();
    let search_gen = Rc::new(Cell::new(0u64));
    search.connect_changed(move |entry| {
        let txt = entry.text().to_string();
        let is_searching = !txt.trim().is_empty();
        top_rev.set_reveal_child(!is_searching);
        clr.set_visible(is_searching);
        let gen = search_gen.get().wrapping_add(1);
        search_gen.set(gen);
        let search_gen_c = search_gen.clone();
        let pinned_row = pinned_row.clone();
        let list = list.clone();
        let all_apps = all_apps.clone();
        let shown_c = shown_c.clone();
        let reload = reload.clone();
        let hide = hide.clone();
        let badge = badge.clone();
        glib::timeout_add_local_once(Duration::from_millis(0), move || {
            if search_gen_c.get() != gen {
                return;
            }
            rebuild_ui(&pinned_row, &list, &all_apps, &txt, &shown_c, &reload, &hide);
            if is_searching {
                let cnt = shown_c.borrow().len();
                badge.set_text(&format!("{} found", cnt));
                badge.set_visible(true);
            } else {
                badge.set_visible(false);
            }
        });
    });
}
}
{
let list = list.clone();
let shown_items = shown_items.clone();
let hide = hide_panel.clone();
search.connect_activate(move |_| {
if let Some(row) = list.selected_row() {
let idx = row.index() as usize;
if let Some(item) = shown_items.borrow().get(idx) {
activate_result(item, &hide);
}
}
});
}
{
let shown_items = shown_items.clone();
let hide = hide_panel.clone();
list.connect_row_activated(move |_, row| {
let idx = row.index() as usize;
if let Some(item) = shown_items.borrow().get(idx) {
activate_result(item, &hide);
}
});
}
{
let key_ctrl = EventControllerKey::new();
let list = list.clone();
let hide = hide_panel.clone();
key_ctrl.connect_key_pressed(move |_, key, _, _| match key {
gtk4::gdk::Key::Escape => {
hide();
glib::Propagation::Stop
}
gtk4::gdk::Key::Down => {
let count = list.observe_children().n_items() as i32;
if count > 0 {
let next = list.selected_row().map(|r| (r.index() + 1).min(count - 1)).unwrap_or(0);
if let Some(row) = list.row_at_index(next) {
list.select_row(Some(&row));
}
}
glib::Propagation::Stop
}
gtk4::gdk::Key::Up => {
let count = list.observe_children().n_items() as i32;
if count > 0 {
let prev = list.selected_row().map(|r| (r.index() - 1).max(0)).unwrap_or(0);
if let Some(row) = list.row_at_index(prev) {
list.select_row(Some(&row));
}
}
glib::Propagation::Stop
}
_ => glib::Propagation::Proceed,
});
win.add_controller(key_ctrl);
}
let show_panel = {
    let win = win.clone();
    let slide_rev = slide_rev.clone();
    let search = search.clone();
    let dynamic_provider = dynamic_provider.clone();
    let reload = reload_fn.clone();
    let panel_gen = panel_gen.clone();
    move || {
        panel_gen.set(panel_gen.get().wrapping_add(1));
        apply_live_css(&dynamic_provider);
        match_badge.set_visible(false);
        clear_btn.set_visible(false);
        if all_apps.borrow().is_empty() {
            reload();
        }
        card.set_opacity(1.0);
        card.set_margin_top(0);
        slide_rev.set_transition_type(RevealerTransitionType::Crossfade);
        slide_rev.set_transition_duration(150);
        slide_rev.set_reveal_child(false);
        let home = std::env::var("HOME").unwrap_or_default();
        let (mut menu_pos, mut bar_pos, mut bar_h, mut bar_mv) = (0u32, 0u32, 41i32, 5i32);
        if let Ok(txt) = fs::read_to_string(format!("{}/.cache/layout-tuner.conf", home)) {
            for line in txt.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    if let Ok(n) = v.trim().parse::<i32>() {
                        match k.trim() {
                            "menu_pos" => menu_pos = n as u32,
                            "bar_pos" => bar_pos = n as u32,
                            "bar_h" => bar_h = n,
                            "bar_margin_v" => bar_mv = n,
                            _ => {}
                        }
                    }
                }
            }
        }
        let _bar_clearance = if bar_pos != 2 { bar_h + bar_mv + 14 } else { 14 };
        let (anc_t, anc_b, anc_r, anc_l) = match menu_pos {
            1 => (true, false, false, false),  // Top-Center
            2 => (false, true, false, false),  // Bottom-Center
            3 => (false, false, true, false),  // Right-Center
            4 => (false, false, false, true),  // Left-Center
            5 => (true, false, true, false),   // Top-Right
            6 => (true, false, false, true),   // Top-Left
            7 => (false, true, true, false),   // Bottom-Right
            8 => (false, true, false, true),   // Bottom-Left
            _ => (false, false, false, false), // Center
        };
        win.set_anchor(Edge::Top, anc_t);
        win.set_anchor(Edge::Bottom, anc_b);
        win.set_anchor(Edge::Right, anc_r);
        win.set_anchor(Edge::Left, anc_l);
        win.set_margin(Edge::Top, if anc_t { 14 } else { 0 });
        win.set_margin(Edge::Bottom, if anc_b { 14 } else { 0 });
        win.set_margin(Edge::Right, if anc_r { 14 } else { 0 });
        win.set_margin(Edge::Left, if anc_l { 14 } else { 0 });
        win.set_keyboard_mode(KeyboardMode::Exclusive);
        win.set_visible(true);
        win.present();
        let sr = slide_rev.clone();
        let sc = search.clone();
        glib::timeout_add_local_once(Duration::from_millis(12), move || {
            sr.set_reveal_child(true);
            sc.grab_focus();
        });
    }
};

if !start_hidden {
show_panel();
} else {
win.set_visible(false);
}
let sp = format!("{}/.cache/start-menu.sock", std::env::var("HOME").unwrap_or_default());
let _ = fs::remove_file(&sp);
if let Ok(listener) = UnixListener::bind(&sp) {
let (tx_s, rx_s) = mpsc::channel::<()>();
thread::spawn(move || {
for stream in listener.incoming().flatten() {
drop(stream);
let _ = tx_s.send(());
}
});
glib::timeout_add_local(Duration::from_millis(25), move || {
while rx_s.try_recv().is_ok() {
if win.is_visible() {
hide_panel();
} else if last_hide.borrow().elapsed() > Duration::from_millis(250) {
show_panel();
}
}
glib::ControlFlow::Continue
});
}
}
