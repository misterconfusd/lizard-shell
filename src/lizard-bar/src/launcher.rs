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
    #[allow(dead_code)]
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
button, .sm-place-chip, .sm-pin-btn, .sm-dock-btn, .sm-ctx-btn, .sm-page-dot {{ min-width: 7px; min-height: 7px; padding: 0; border-radius: 999px; background-color: rgba(255,255,255,0.22); border: none; }}
.sm-page-dot.active {{ background-color: rgba(255,255,255,0.85); }}
.sm-clear-btn {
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
.sm-card { padding: 10px; border-radius: 10px; min-width: 340px; min-height: 0px; }
.sm-header-title { font-size: 9; font-weight: bold; }
.sm-header-sub { font-size: 9; opacity: 0.6; }
.sm-place-chip { border-radius: 999px; padding: 4px 10px; font-size: 9; font-weight: 600; border: none; outline: none; box-shadow: none; background-image: none; }
.sm-ascii-pill { font-family: monospace; font-size: 9; font-weight: bold; padding: 3px 10px; border-radius: 999px; }
.sm-section-card { background: transparent; background-color: transparent; background-image: none; border: none; border-radius: 20px; padding: 10px; }
.sm-pin-btn { min-width: 50px; min-height: 50px; padding: 4px; border-radius: 6px; background-color: rgba(255,255,255,0.05); border: 1px solid rgba(255,255,255,0.09);  border-radius: 6px; padding: 6px 4px; border: none; outline: none; box-shadow: none; background: transparent; background-image: none; }
.sm-pin-lbl { font-size: 9; font-weight: 600; margin-top: 4px; }
.sm-list { background: transparent; }
.sm-row { padding: 7px 10px; border-radius: 6px; transition: all 140ms cubic-bezier(0.22, 1, 0.36, 1); }
.sm-search-badge { font-size: 9; font-weight: bold; padding: 2px 8px; border-radius: 999px; }
.sm-page-dot {{ min-width: 7px; min-height: 7px; padding: 0; border-radius: 999px; background-color: rgba(255,255,255,0.22); border: none; }}
.sm-page-dot.active {{ background-color: rgba(255,255,255,0.85); }}
.sm-clear-btn { min-width: 28px; max-width: 28px; min-height: 28px; max-height: 28px; border-radius: 8px; padding: 0; border: none; outline: none; box-shadow: none; background: transparent; }
.sm-row-title { font-size: 9; font-weight: 600; }
.sm-row-sub { font-size: 9; opacity: 0.62; }
.sm-math-val { font-size: 9; font-weight: bold; }
.sm-search-pill { border-radius: 999px; padding: 3px 8px 3px 14px; min-height: 36px; outline: none; box-shadow: none; }
.sm-search-pill:focus-within { border-radius: 999px; padding: 3px 8px 3px 14px; min-height: 36px; outline: none; box-shadow: none; }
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
    padding: 0 2px;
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
.sm-ctx-box { padding: 6px; border-radius: 6px; }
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

fn apply_hex_alpha(hex: &str, app_id: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut pct = 100i32;
    if let Ok(raw) = std::fs::read_to_string(format!("{}/.config/lizard-shell/opacity.conf", home)) {
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == app_id {
                    if let Ok(n) = v.trim().parse::<i32>() {
                        pct = n.clamp(15, 100);
                    }
                }
            }
        }
    }
    if pct >= 100 { return hex.to_string(); }
    let h = hex.trim().trim_start_matches('#');
    if h.len() >= 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return format!("rgba({}, {}, {}, {:.2})", r, g, b, (pct as f64) / 100.0);
        }
    }
    hex.to_string()
}

fn live_colors() -> (String, String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut bg = "#1e1e2e".to_string();
    let mut surf = "#313244".to_string();
    let mut fg = "#cdd6f4".to_string();
    let mut acc = "#cba6f7".to_string();
    let mut brd = "#45475a".to_string();

    if let Ok(txt) = fs::read_to_string(format!("{}/.config/lizard-shell/colors.css", home)) {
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
    (apply_hex_alpha(&bg, "lizard-menu"), surf, fg, acc, brd)
}

fn apply_live_css(provider: &CssProvider) {
    let (bg, surf, fg, acc, brd) = live_colors();
    let css = format!(
        "
        window.sm-window, window.sm-window.background, window.sm-window.csd {{ background: transparent; background-image: none; border: none; box-shadow: none; }}
        window.sm-window list.sm-list,
        window.sm-window list.sm-list row,
        window.sm-window list.sm-list row:hover,
        window.sm-window list.sm-list row:active,
        window.sm-window list.sm-list row:focus,
        window.sm-window list.sm-list row:focus-visible,
        window.sm-window list.sm-list row:selected,
        window.sm-window list.sm-list row:selected:hover,
        window.sm-window list.sm-list row:selected:focus,
        window.sm-window list.sm-list row:selected:focus-visible {{
            background: transparent;
            background-color: transparent;
            background-image: none;
            border: none;
            outline: none;
            outline-width: 0;
            box-shadow: none;
        }}

        scrollbar, scrollbar trough, scrollbar slider {{ min-width: 0; min-height: 0; opacity: 0; background: transparent; border: none; }}
        .sm-card {{ background-color: #0a0a0d; background-image: none; color: #f4f4f6; border: 1px solid rgba(255, 255, 255, 0.11); border-radius: 10px; }}
        .sm-ascii-pill {{ background-color: {acc_soft}; color: {acc}; border: 1px solid {acc_mid}; }}
        .sm-search-badge {{ background: transparent; border: none; color: {fg}; opacity: 0.55; font-size: 8.5pt; padding: 0 4px; }}
        .sm-page-dot {{ min-width: 7px; min-height: 7px; padding: 0; border-radius: 999px; background-color: rgba(255,255,255,0.22); border: none; }}
.sm-page-dot.active {{ background-color: rgba(255,255,255,0.85); }}
.sm-clear-btn {{ color: {fg}; opacity: 0.7; }}
        .sm-clear-btn:hover {{ background-color: {surf_hover}; opacity: 1.0; }}
        .sm-section-card {{ background-color: #131317; background-image: none; border: 1px solid rgba(255, 255, 255, 0.08); border-radius: 10px; border-radius: 20px; padding: 12px; }}
        .sm-dock-shelf {{ background-color: #131317; background-image: none; border: 1px solid rgba(255, 255, 255, 0.08); border-radius: 10px; border-radius: 16px; padding: 6px 8px; }}
        .sm-bento-card {{ background-color: #131317; background-image: none; border: 1px solid rgba(255, 255, 255, 0.08); border-radius: 10px; border-radius: 20px; padding: 14px; }}
        .sm-dock-rail {{ background-color: #131317; background-image: none; border: 1px solid rgba(255, 255, 255, 0.08); border-radius: 10px; border-radius: 999px; padding: 10px 7px; }}
        .sm-list-rail {{ background-color: #131317; background-image: none; border: 1px solid rgba(255, 255, 255, 0.08); border-radius: 10px; border-radius: 20px; padding: 10px 8px; }}
        .sm-app-ico-box {{ background: transparent; border: none; min-width: 30px; max-width: 30px; min-height: 30px; max-height: 30px; }}
        .sm-pin-ico-box {{ background: transparent; border: none; min-width: 44px; min-height: 44px; }}
        .sm-row {{ background-color: transparent; background-image: none; border: none; border-radius: 12px; padding: 4px 8px; }}
        .sm-app-name-pill {{ background: transparent; border: none; padding: 0 4px; min-height: 30px; }}
        .sm-search-ico-box {{ background-color: transparent; border: none; min-width: 24px; min-height: 24px; padding-left: 4px; }}
        .sm-bento-clock {{ font-size: 26pt; font-weight: 800; color: {fg}; }}
        .sm-clock-digit {{ font-size: 22pt; font-weight: 800; color: {fg}; }}
        .sm-clock-colon {{ font-size: 20pt; font-weight: 800; color: {acc}; opacity: 0.90; }}
        .sm-clock-date-pill {{ background-color: rgba(255, 255, 255, 0.08); border: 1px solid rgba(255, 255, 255, 0.16); border-radius: 999px; padding: 2px 10px; }}

        .sm-bento-date {{ font-size: 9.2pt; font-weight: 600; color: {fg}; opacity: 0.75; }}
        .sm-bento-hdr {{ font-size: 8.5pt; font-weight: 700; letter-spacing: 0.04em; color: {fg}; opacity: 0.65; }}
        .sm-bento-val {{ font-size: 9.5pt; font-weight: 700; color: {fg}; }}
        .sm-bento-sub {{ font-size: 8.5pt; color: {fg}; opacity: 0.72; }}
        progressbar.sm-sys-bar trough {{
            background-color: rgba(255, 255, 255, 0.10);
            border-radius: 999px;
            min-height: 6px;
        }}
        progressbar.sm-sys-bar progress {{
            background-color: {acc};
            border-radius: 999px;
            min-height: 6px;
        }}
        .sm-sys-row-lbl {{ font-size: 8.5pt; font-weight: 600; color: {fg}; opacity: 0.78; }}
        .sm-sys-row-val {{ font-size: 8.5pt; font-weight: 700; color: {fg}; }}


        .sm-place-chip {{ background-color: rgba(255, 255, 255, 0.08); border: 1px solid rgba(255, 255, 255, 0.14); color: {fg}; }}
        .sm-place-chip:hover {{ background-color: {acc}; color: {bg}; }}
        .sm-grid-tile {{ min-width: 66px; min-height: 66px; padding: 4px; border-radius: 15px; background-color: transparent; background-image: none; border: 1px solid transparent; color: {fg}; }}
        .sm-grid-tile:hover {{ background-color: rgba(255, 255, 255, 0.14); border: 1px solid rgba(255, 255, 255, 0.24); }}
        .sm-pin-btn {{ min-width: 68px; min-height: 68px; padding: 6px; border-radius: 14px; background-color: rgba(255, 255, 255, 0.05); background-image: none; border: 1px solid rgba(255, 255, 255, 0.10); color: {fg}; }}
        .sm-pin-btn:hover {{ background-color: rgba(255,255,255,0.12); border-color: rgba(255,255,255,0.22); background-color: {surf}; color: {acc}; }}
        list.sm-list row {{
            background: transparent;
            background-image: none;
            color: {fg};
            border-radius: 6px;
            padding: 0;
            margin: 1px 0;
            outline-style: none;
            border: 1px solid transparent;
            box-shadow: none;
        }}
        list.sm-list row:hover {{ background-color: {surf_hover}; }}
        window.sm-window list.sm-list > row:selected, window.sm-window list.sm-list > row:selected:focus, window.sm-window list.sm-list > row:selected:hover {{ background: transparent; background-color: transparent; background-image: none; box-shadow: none; outline: none; color: {fg}; border: none; border-radius: 14px; }}
        list.sm-list row:selected .sm-row-title {{ color: {acc}; }}
        .sm-math-val {{ color: {acc}; }}
        .sm-search-pill {{ background-color: transparent; background-image: none; border: none; border-radius: 999px; padding: 4px 12px 4px 14px; min-height: 40px; }}
        .sm-search-pill:focus-within {{ background-color: rgba(255, 255, 255, 0.05); background-image: none; border: none; border-radius: 999px; padding: 4px 12px 4px 14px; min-height: 40px; }}
        .sm-search-box {{ min-width: 28px; max-width: 28px; min-height: 28px; max-height: 28px; padding: 0; margin: 0; border-radius: 8px; background: transparent; background-image: none; border: none; box-shadow: none; color: {fg}; opacity: 0.65; }}
        .sm-search-pill entry {{ color: {fg}; caret-color: {acc}; }}
        .sm-search-pill button.sm-dock-btn, .sm-dock-btn {{ background-color: transparent; background-image: none; color: {fg}; border: none; border-radius: 999px; padding: 0; min-width: 40px; min-height: 40px; }}
        .sm-dock-btn:hover {{ background-color: rgba(255, 255, 255, 0.15); color: #ffffff; }}
        .sm-dock-btn.danger:hover {{ background-color: rgba(243, 139, 168, 0.24); color: #f38ba8; }}
        .sm-ctx-box {{ background-color: rgba(14, 17, 26, 0.92); color: {fg}; border: 1px solid rgba(255, 255, 255, 0.22); border-radius: 14px; }}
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
            format!("{}/lizard-shell", home),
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
    PathBuf::from(format!("{}/.config/lizard-menu/pinned.txt", home))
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

fn read_usage() -> std::collections::HashMap<String, u32> {
    let mut map = std::collections::HashMap::new();
    let p = format!("{}/.cache/lizard-menu-usage.txt", std::env::var("HOME").unwrap_or_default());
    if let Ok(txt) = fs::read_to_string(&p) {
        for l in txt.lines() {
            if let Some((k, v)) = l.split_once('=') {
                if let Ok(n) = v.trim().parse::<u32>() { map.insert(k.to_string(), n); }
            }
        }
    }
    map
}
fn record_usage(id: &str) {
    let mut map = read_usage();
    *map.entry(id.to_string()).or_insert(0) += 1;
    let p = format!("{}/.cache/lizard-menu-usage.txt", std::env::var("HOME").unwrap_or_default());
    let mut out = String::new();
    for (k, v) in map { out.push_str(&format!("{}={}\n", k, v)); }
    let _ = fs::write(&p, out);
}
fn launch_app(app: &AppEntry, force_terminal: bool) {
    record_usage(&app.id);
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
fn render_grid_page(
    grid_flow: &gtk4::FlowBox,
    dots_box: &GtkBox,
    apps: &[AppEntry],
    page_rc: &Rc<Cell<usize>>,
    on_reload: &Rc<dyn Fn()>,
    hide_panel: &Rc<dyn Fn()>,
) {
    while let Some(c) = grid_flow.first_child() { grid_flow.remove(&c); }
    while let Some(c) = dots_box.first_child() { dots_box.remove(&c); }
    let per_page = 16usize;
    let total_pages = (apps.len().max(1) + per_page - 1) / per_page;
    let cur = page_rc.get().min(total_pages.saturating_sub(1));
    page_rc.set(cur);

    for app in apps.iter().skip(cur * per_page).take(per_page) {
        let tile = Button::new();
        tile.add_css_class("sm-grid-tile");
        tile.set_size_request(80, 80);
        tile.set_halign(Align::Center);
        tile.set_valign(Align::Center);
        let vb = GtkBox::new(Orientation::Vertical, 4);
        vb.set_halign(Align::Center); vb.set_valign(Align::Center);
        let ico = make_app_icon(&app.icon, 32);
        let lbl = Label::new(Some(&app.name));
        lbl.add_css_class("sm-pin-lbl");
        lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        lbl.set_max_width_chars(7);
        vb.append(&ico); vb.append(&lbl);
        tile.set_child(Some(&vb));
        let (ac, hp) = (app.clone(), hide_panel.clone());
        tile.connect_clicked(move |_| { launch_app(&ac, false); hp(); });
        attach_ctx_menu(&tile, app, on_reload.clone(), hide_panel.clone());
        grid_flow.insert(&tile, -1);
    }

    for p_idx in 0..total_pages.min(8) {
        let dot = Button::new();
        dot.add_css_class("sm-page-dot");
        if p_idx == cur { dot.add_css_class("active"); }
        dot.set_size_request(if p_idx == cur { 14 } else { 7 }, 7);
        dot.set_valign(Align::Center);
        let (gf, db, ap, pr, or_c, hp_c) = (grid_flow.clone(), dots_box.clone(), apps.to_vec(), page_rc.clone(), on_reload.clone(), hide_panel.clone());
        dot.connect_clicked(move |_| {
            pr.set(p_idx);
            render_grid_page(&gf, &db, &ap, &pr, &or_c, &hp_c);
        });
        dots_box.append(&dot);
    }
}

fn rebuild_ui(
    _grid_flow: &gtk4::FlowBox,
    _grid_scroll: &ScrolledWindow,
    scroll: &ScrolledWindow,
    _dots_row: &GtkBox,
    _page_rc: &Rc<Cell<usize>>,
    _paged_apps_rc: &Rc<RefCell<Vec<AppEntry>>>,
pinned_row: &gtk4::FlowBox,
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
let usage = read_usage();
let mut ranked_apps = apps_snapshot.clone();
ranked_apps.sort_by(|a, b| {
    let ua = usage.get(&a.id).copied().unwrap_or(0);
    let ub = usage.get(&b.id).copied().unwrap_or(0);
    ub.cmp(&ua).then_with(|| b.pinned.cmp(&a.pinned)).then_with(|| a.name_lc.cmp(&b.name_lc))
});
let pinned_apps: Vec<AppEntry> = ranked_apps.into_iter().take(4).collect();
if pinned_apps.is_empty() {
if let Some(p) = pinned_row.parent() { p.set_visible(false); }
} else {
if let Some(p) = pinned_row.parent() { p.set_visible(true); }
for app in &pinned_apps {
let btn = Button::new();
btn.add_css_class("sm-grid-tile");
btn.set_size_request(68, 68);
btn.set_halign(Align::Center);
btn.set_valign(Align::Center);
let vb = GtkBox::new(Orientation::Vertical, 4);
vb.set_halign(Align::Center);
vb.set_valign(Align::Center);
let pin_ico_box = GtkBox::new(Orientation::Horizontal, 0);
pin_ico_box.add_css_class("sm-pin-ico-box");
pin_ico_box.set_size_request(44, 44);
pin_ico_box.set_halign(Align::Center);
pin_ico_box.set_valign(Align::Center);
let ico = make_app_icon(&app.icon, 24);
ico.set_halign(Align::Center);
ico.set_valign(Align::Center);
ico.set_hexpand(true);
pin_ico_box.append(&ico);
let lbl = Label::new(Some(&app.name));
lbl.add_css_class("sm-pin-lbl");
lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
lbl.set_max_width_chars(8);
vb.append(&pin_ico_box);
vb.append(&lbl);
btn.set_child(Some(&vb));
let app_c = app.clone();
let h = hide_panel.clone();
btn.connect_clicked(move |_btn| {
launch_app(&app_c, false);
h();
});
attach_ctx_menu(&btn, app, on_reload.clone(), hide_panel.clone());
pinned_row.insert(&btn, -1);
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
        scroll.set_visible(true);
        let limit = if query.trim().is_empty() { 80 } else { 32 };
        for item in items.iter().take(limit) {
            let row = ListBoxRow::new();
            let hb = GtkBox::new(Orientation::Horizontal, 8);
            hb.add_css_class("sm-row");
            match item {
                ResultItem::Math { expr, value } => {
                    hb.set_spacing(10);
                    hb.set_halign(Align::Fill);
                    let ico_box = GtkBox::new(Orientation::Horizontal, 0);
                    ico_box.add_css_class("sm-app-ico-box");
                    ico_box.set_size_request(30, 30);
                    ico_box.set_hexpand(false);
                    ico_box.set_halign(Align::Start);
                    ico_box.set_valign(Align::Center);
                    let ico = GtkImage::from_icon_name("accessories-calculator-symbolic"); ico.set_pixel_size(18); ico.set_halign(Align::Center); ico.set_valign(Align::Center); ico.set_hexpand(true); ico_box.append(&ico);
                    hb.append(&ico_box);
                    let title = Label::new(Some(&format!("= {} ({})", value, expr))); title.add_css_class("sm-math-val"); title.set_xalign(1.0); title.set_halign(Align::End); title.set_valign(Align::Center); title.set_hexpand(true); title.set_ellipsize(gtk4::pango::EllipsizeMode::End); hb.append(&title);
                }
                ResultItem::File { name, is_dir, .. } => {
                    hb.set_spacing(10);
                    hb.set_halign(Align::Fill);
                    let ico_box = GtkBox::new(Orientation::Horizontal, 0);
                    ico_box.add_css_class("sm-app-ico-box");
                    ico_box.set_size_request(30, 30);
                    ico_box.set_hexpand(false);
                    ico_box.set_halign(Align::Start);
                    ico_box.set_valign(Align::Center);
                    let ico = GtkImage::from_icon_name(if *is_dir { "folder-symbolic" } else { "text-x-generic-symbolic" }); ico.set_pixel_size(18); ico.set_halign(Align::Center); ico.set_valign(Align::Center); ico.set_hexpand(true); ico_box.append(&ico);
                    hb.append(&ico_box);
                    let title = Label::new(Some(name)); title.add_css_class("sm-row-title"); title.set_xalign(1.0); title.set_halign(Align::End); title.set_valign(Align::Center); title.set_hexpand(true); title.set_ellipsize(gtk4::pango::EllipsizeMode::End); hb.append(&title);
                }
                ResultItem::App(app) => {
                    hb.set_spacing(10);
                    hb.set_halign(Align::Fill);
                    let ico_box = GtkBox::new(Orientation::Horizontal, 0);
                    ico_box.add_css_class("sm-app-ico-box");
                    ico_box.set_size_request(30, 30);
                    ico_box.set_hexpand(false);
                    ico_box.set_halign(Align::Start);
                    ico_box.set_valign(Align::Center);
                    let ico = make_app_icon(&app.icon, 20);
                    ico.set_halign(Align::Center);
                    ico.set_valign(Align::Center);
                    ico.set_hexpand(true);
                    ico_box.append(&ico);
                    hb.append(&ico_box);
                    let name_pill = GtkBox::new(Orientation::Horizontal, 0);
                    name_pill.add_css_class("sm-app-name-pill");
                    name_pill.set_hexpand(true);
                    name_pill.set_halign(Align::Fill);
                    let title = Label::new(Some(&app.name));
                    title.add_css_class("sm-row-title");
                    title.set_xalign(1.0);
                    title.set_halign(Align::End);
                    title.set_valign(Align::Center);
                    title.set_hexpand(true);
                    title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                    name_pill.append(&title);
                    hb.append(&name_pill);
                    attach_ctx_menu(&row, app, on_reload.clone(), hide_panel.clone());
                }
            }
            row.set_child(Some(&hb));
            list.append(&row);
        }
        if !query.trim().is_empty() {
            if let Some(first) = list.row_at_index(0) { list.select_row(Some(&first)); }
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
.decorated(false)
.build();
win.add_css_class("sm-window");
win.init_layer_shell();
win.set_layer(Layer::Top);
win.set_anchor(Edge::Top, true);
win.set_anchor(Edge::Bottom, true);
win.set_anchor(Edge::Left, true);
win.set_anchor(Edge::Right, true);
if let Ok(txt) = fs::read_to_string(format!("{}/.cache/layout-tuner.conf", std::env::var("HOME").unwrap_or_default())) {
    let (mut _bp, mut _bh, mut _bm) = (0, 41, 5);
    for l in txt.lines() {
        if let Some((k, v)) = l.split_once('=') {
            if let Ok(n) = v.trim().parse::<i32>() {
                match k.trim() { "bar_pos" => _bp = n, "bar_h" => _bh = n, "bar_margin_v" => _bm = n, _ => {} }
            }
        }
    }
}
win.set_margin(Edge::Bottom, 0);
win.set_margin(Edge::Left, 0);
win.set_keyboard_mode(KeyboardMode::OnDemand);

let card = GtkBox::new(Orientation::Horizontal, 10);
card.add_css_class("sm-card");
card.set_margin_start(14);
card.set_margin_bottom(14);

let main_left = GtkBox::new(Orientation::Vertical, 10);
main_left.set_hexpand(true);
main_left.set_vexpand(true);

let top_workspace = GtkBox::new(Orientation::Horizontal, 10);
top_workspace.set_hexpand(true);
top_workspace.set_vexpand(true);

let right_bar = GtkBox::new(Orientation::Vertical, 0);
right_bar.set_valign(Align::Fill);
right_bar.add_css_class("sm-dock-rail");
right_bar.set_vexpand(true);

let make_side_btn = |icons: &[&str], tip: &str| -> Button {
    let b = Button::new();
    b.add_css_class("sm-dock-btn");
    b.set_size_request(40, 40);
    b.set_halign(Align::Center);
    b.set_valign(Align::Center);
    b.set_tooltip_text(Some(tip));
    let chosen = if let Some(disp) = gtk4::gdk::Display::default() {
        let theme = gtk4::IconTheme::for_display(&disp);
        icons.iter().copied().find(|n| theme.has_icon(n)).unwrap_or(icons[0])
    } else { icons[0] };
    let img = GtkImage::from_icon_name(chosen);
    img.set_pixel_size(18);
    b.set_child(Some(&img));
    b
};

let btn_profile = make_side_btn(&["avatar-default-symbolic", "system-users-symbolic"], "Profile");
let btn_settings = make_side_btn(&["emblem-system-symbolic", "preferences-system-symbolic"], "Settings");
let btn_sleep = make_side_btn(&["weather-clear-night-symbolic"], "Sleep");
let btn_reboot = make_side_btn(&["system-reboot-symbolic"], "Reboot");
let btn_restart = make_side_btn(&["preferences-desktop-wallpaper-symbolic", "application-x-executable-symbolic", "system-run-symbolic"], "Restart Shell");
let btn_power = make_side_btn(&["system-shutdown-symbolic"], "Power Off");
btn_power.add_css_class("danger");

let dock_btns_list = [&btn_profile, &btn_settings, &btn_sleep, &btn_reboot, &btn_restart, &btn_power];
for (i, b) in dock_btns_list.iter().enumerate() {
    right_bar.append(*b);
    if i + 1 < dock_btns_list.len() {
        let sp = GtkBox::new(Orientation::Vertical, 0);
        sp.set_vexpand(true);
        right_bar.append(&sp);
    }
}
top_workspace.append(&right_bar);

let bento_grid = GtkBox::new(Orientation::Horizontal, 10);
bento_grid.set_hexpand(true);
bento_grid.set_vexpand(true);

let bento_col_l = GtkBox::new(Orientation::Vertical, 10);
bento_col_l.set_hexpand(true);
bento_col_l.set_vexpand(true);

let w_clock = GtkBox::new(Orientation::Vertical, 6);
w_clock.add_css_class("sm-bento-card");
w_clock.set_size_request(182, 134);
w_clock.set_hexpand(true);
let lbl_clock_hdr = Label::new(Some("CLOCK"));
lbl_clock_hdr.add_css_class("sm-bento-hdr");
lbl_clock_hdr.set_xalign(0.5);
lbl_clock_hdr.set_halign(Align::Center);

let clock_digits_row = GtkBox::new(Orientation::Horizontal, 6);
clock_digits_row.set_halign(Align::Center);
clock_digits_row.set_valign(Align::Center);
clock_digits_row.set_vexpand(true);

let hr_box = GtkBox::new(Orientation::Horizontal, 0);
hr_box.add_css_class("sm-pin-ico-box");
hr_box.set_size_request(62, 56);
hr_box.set_halign(Align::Center);
hr_box.set_valign(Align::Center);
let lbl_clock_hr = Label::new(Some("00"));
lbl_clock_hr.add_css_class("sm-clock-digit");
lbl_clock_hr.set_xalign(0.5);
lbl_clock_hr.set_halign(Align::Center);
lbl_clock_hr.set_valign(Align::Center);
lbl_clock_hr.set_hexpand(true);
hr_box.append(&lbl_clock_hr);

let lbl_clock_colon = Label::new(Some(":"));
lbl_clock_colon.add_css_class("sm-clock-colon");
lbl_clock_colon.set_valign(Align::Center);

let min_box = GtkBox::new(Orientation::Horizontal, 0);
min_box.add_css_class("sm-pin-ico-box");
min_box.set_size_request(62, 56);
min_box.set_halign(Align::Center);
min_box.set_valign(Align::Center);
let lbl_clock_min = Label::new(Some("00"));
lbl_clock_min.add_css_class("sm-clock-digit");
lbl_clock_min.set_xalign(0.5);
lbl_clock_min.set_halign(Align::Center);
lbl_clock_min.set_valign(Align::Center);
lbl_clock_min.set_hexpand(true);
min_box.append(&lbl_clock_min);

clock_digits_row.append(&hr_box);
clock_digits_row.append(&lbl_clock_colon);
clock_digits_row.append(&min_box);

let date_pill = GtkBox::new(Orientation::Horizontal, 0);
date_pill.add_css_class("sm-clock-date-pill");
date_pill.set_halign(Align::Center);
let lbl_clock_date = Label::new(Some("Sunday, Dec 27"));
lbl_clock_date.add_css_class("sm-bento-date");
lbl_clock_date.set_xalign(0.5);
lbl_clock_date.set_halign(Align::Center);
date_pill.append(&lbl_clock_date);

w_clock.append(&lbl_clock_hdr);
w_clock.append(&clock_digits_row);
w_clock.append(&date_pill);
{
    let (w_c, hr_c, min_c, dt_c) = (win.clone(), lbl_clock_hr.clone(), lbl_clock_min.clone(), lbl_clock_date.clone());
    let sync_clock = move || {
        if let Ok(now) = glib::DateTime::now_local() {
            if let Ok(h) = now.format("%H") { hr_c.set_text(&h); }
            if let Ok(mi) = now.format("%M") { min_c.set_text(&mi); }
            if let Ok(d) = now.format("%a, %b %d · %Ss") { dt_c.set_text(&d); }
        }
    };
    sync_clock();
    glib::timeout_add_local(Duration::from_millis(450), move || {
        if w_c.is_visible() {
            sync_clock();
        }
        glib::ControlFlow::Continue
    });
}

let w_sys = GtkBox::new(Orientation::Vertical, 8);
w_sys.add_css_class("sm-bento-card");
w_sys.set_size_request(182, 226);
w_sys.set_hexpand(true);
w_sys.set_vexpand(true);
let lbl_sys_hdr = Label::new(Some("SYSTEM"));
lbl_sys_hdr.add_css_class("sm-bento-hdr");
lbl_sys_hdr.set_xalign(0.5);
lbl_sys_hdr.set_halign(Align::Center);

let cpu_frac = Rc::new(Cell::new(0.25f64));
let ram_frac = Rc::new(Cell::new(0.45f64));
let bat_frac = Rc::new(Cell::new(1.0f64));
let up_frac = Rc::new(Cell::new(0.65f64));

let make_glass_gauge = |title: &str, init_val: &str, frac_rc: Rc<Cell<f64>>, tint: (f64, f64, f64)| -> (gtk4::Overlay, Label, gtk4::DrawingArea) {
    let ov = gtk4::Overlay::new();
    ov.add_css_class("sm-pin-ico-box");
    ov.set_size_request(72, 72);
    ov.set_halign(Align::Center);
    ov.set_valign(Align::Center);

    let da = gtk4::DrawingArea::new();
    da.set_size_request(72, 72);
    let f_draw = frac_rc.clone();
    da.set_draw_func(move |_, cr, w, h| {
        let cx = w as f64 * 0.5;
        let cy = h as f64 * 0.5;
        let r = (w.min(h) as f64 * 0.5) - 6.5;
        let pi = std::f64::consts::PI;
        let start = -pi * 0.5;
        let frac = f_draw.get().clamp(0.03, 1.0);

        cr.set_line_width(4.2);
        cr.set_line_cap(gtk4::cairo::LineCap::Round);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
        cr.arc(cx, cy, r, 0.0, 2.0 * pi);
        let _ = cr.stroke();

        cr.set_source_rgba(tint.0, tint.1, tint.2, 0.92);
        cr.arc(cx, cy, r, start, start + 2.0 * pi * frac);
        let _ = cr.stroke();
    });
    ov.set_child(Some(&da));

    let vb = GtkBox::new(Orientation::Vertical, 1);
    vb.set_halign(Align::Center);
    vb.set_valign(Align::Center);
    let val_lbl = Label::new(Some(init_val));
    val_lbl.add_css_class("sm-sys-row-val");
    val_lbl.set_xalign(0.5);
    let sub_lbl = Label::new(Some(title));
    sub_lbl.add_css_class("sm-sys-row-lbl");
    sub_lbl.set_xalign(0.5);
    vb.append(&val_lbl);
    vb.append(&sub_lbl);
    ov.add_overlay(&vb);
    (ov, val_lbl, da)
};

let (g_cpu, lbl_cpu, da_cpu) = make_glass_gauge("CPU", "0%", cpu_frac.clone(), (0.54, 0.71, 0.98));
let (g_ram, lbl_ram, da_ram) = make_glass_gauge("RAM", "0%", ram_frac.clone(), (0.80, 0.65, 0.97));
let (g_bat, lbl_bat, da_bat) = make_glass_gauge("BAT", "AC", bat_frac.clone(), (0.65, 0.89, 0.63));
let (g_up, lbl_up, da_up) = make_glass_gauge("UP", "0h", up_frac.clone(), (0.98, 0.70, 0.53));

let sys_grid = gtk4::FlowBox::new();
sys_grid.set_max_children_per_line(2);
sys_grid.set_min_children_per_line(2);
sys_grid.set_homogeneous(true);
sys_grid.set_column_spacing(10);
sys_grid.set_row_spacing(10);
sys_grid.set_selection_mode(SelectionMode::None);
sys_grid.set_halign(Align::Center);
sys_grid.set_valign(Align::Center);
sys_grid.set_hexpand(true);
sys_grid.set_vexpand(true);
sys_grid.insert(&g_cpu, -1);
sys_grid.insert(&g_ram, -1);
sys_grid.insert(&g_bat, -1);
sys_grid.insert(&g_up, -1);

w_sys.append(&lbl_sys_hdr);
w_sys.append(&sys_grid);

bento_col_l.append(&w_clock);
bento_col_l.append(&w_sys);

let bento_col_r = GtkBox::new(Orientation::Vertical, 10);
bento_col_r.set_hexpand(true);
bento_col_r.set_vexpand(true);

let w_pinned = GtkBox::new(Orientation::Vertical, 8);
w_pinned.add_css_class("sm-bento-card");
w_pinned.set_size_request(182, 226);
w_pinned.set_hexpand(true);
w_pinned.set_vexpand(true);
let lbl_pin_hdr = Label::new(Some("PINNED"));
lbl_pin_hdr.add_css_class("sm-bento-hdr");
lbl_pin_hdr.set_xalign(0.5);
lbl_pin_hdr.set_halign(Align::Center);
let pinned_row = gtk4::FlowBox::new();
pinned_row.set_max_children_per_line(2);
pinned_row.set_min_children_per_line(2);
pinned_row.set_homogeneous(true);
pinned_row.set_column_spacing(10);
pinned_row.set_row_spacing(10);
pinned_row.set_selection_mode(SelectionMode::None);
pinned_row.set_halign(Align::Center);
pinned_row.set_valign(Align::Center);
pinned_row.set_hexpand(true);
pinned_row.set_vexpand(true);
w_pinned.append(&lbl_pin_hdr);
w_pinned.append(&pinned_row);

let w_media = GtkBox::new(Orientation::Vertical, 6);
w_media.add_css_class("sm-bento-card");
w_media.set_size_request(182, 134);
w_media.set_hexpand(true);
let lbl_med_hdr = Label::new(Some("NOW PLAYING"));
lbl_med_hdr.add_css_class("sm-bento-hdr");
lbl_med_hdr.set_xalign(0.5);
lbl_med_hdr.set_halign(Align::Center);
let lbl_med_title = Label::new(Some("No active media"));
lbl_med_title.add_css_class("sm-bento-val");
lbl_med_title.set_xalign(0.5);
lbl_med_title.set_halign(Align::Center);
lbl_med_title.set_valign(Align::Center);
lbl_med_title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
lbl_med_title.set_vexpand(true);
let med_btns = GtkBox::new(Orientation::Horizontal, 10);
med_btns.set_halign(Align::Center);
med_btns.set_valign(Align::Center);
let btn_prev = make_side_btn(&["media-skip-backward-symbolic"], "Previous");
btn_prev.set_size_request(32, 32);
let btn_play = make_side_btn(&["media-playback-start-symbolic"], "Play/Pause");
btn_play.set_size_request(32, 32);
let btn_next = make_side_btn(&["media-skip-forward-symbolic"], "Next");
btn_next.set_size_request(32, 32);
btn_prev.connect_clicked(|_| spawn_bg("playerctl", &["previous"]));
btn_play.connect_clicked(|_| spawn_bg("playerctl", &["play-pause"]));
btn_next.connect_clicked(|_| spawn_bg("playerctl", &["next"]));
med_btns.append(&btn_prev);
med_btns.append(&btn_play);
med_btns.append(&btn_next);
w_media.append(&lbl_med_hdr);
w_media.append(&lbl_med_title);
w_media.append(&med_btns);

bento_col_r.append(&w_pinned);
bento_col_r.append(&w_media);

bento_grid.append(&bento_col_l);
bento_grid.append(&bento_col_r);
top_workspace.append(&bento_grid);
main_left.append(&top_workspace);

let search_pill = GtkBox::new(Orientation::Horizontal, 6);
search_pill.add_css_class("sm-search-pill");
search_pill.set_hexpand(true);
let search_icon = GtkImage::from_icon_name("system-search-symbolic");
search_icon.set_pixel_size(15);
search_icon.set_hexpand(false);
search_icon.set_valign(Align::Center);

let search = Entry::new();
search.set_placeholder_text(Some("Search apps, files, math..."));
gtk4::prelude::EditableExt::set_alignment(&search, 0.0);
search.set_halign(Align::Fill);
search.set_hexpand(true);
search.set_width_chars(1);
let match_badge = Label::new(Some("")); match_badge.add_css_class("sm-search-badge"); match_badge.set_visible(false);
let clear_btn = Button::new(); clear_btn.add_css_class("sm-clear-btn"); clear_btn.set_has_frame(false); clear_btn.set_can_focus(false); clear_btn.set_size_request(28, 28); clear_btn.set_valign(Align::Center); clear_btn.set_halign(Align::Center); clear_btn.set_visible(false);
let clear_ico = GtkImage::from_icon_name("window-close-symbolic"); clear_ico.set_pixel_size(13); clear_btn.set_child(Some(&clear_ico));
{ let s_c = search.clone(); clear_btn.connect_clicked(move |_| { s_c.set_text(""); s_c.grab_focus(); }); }
let search_box_btn = Button::new(); search_box_btn.set_visible(false);

search_pill.append(&search_icon);
search_pill.append(&search);
search_pill.append(&match_badge);
search_pill.append(&clear_btn);
main_left.append(&search_pill);

let right_list_rail = GtkBox::new(Orientation::Vertical, 6);
right_list_rail.add_css_class("sm-list-rail");
right_list_rail.set_size_request(228, -1);
right_list_rail.set_vexpand(true);

let grid_flow = gtk4::FlowBox::new();
grid_flow.set_visible(false);
let grid_scroll = ScrolledWindow::new();
grid_scroll.set_visible(false);
let dots_row = GtkBox::new(Orientation::Horizontal, 0);
dots_row.set_visible(false);

let scroll = ScrolledWindow::new();
scroll.set_vexpand(true);
scroll.set_hexpand(true);
scroll.set_policy(PolicyType::Never, PolicyType::External);
scroll.set_kinetic_scrolling(true);
let list = ListBox::new();
list.set_selection_mode(SelectionMode::Single);
list.add_css_class("sm-list");
scroll.set_child(Some(&list));
right_list_rail.append(&scroll);

card.append(&main_left);
card.append(&right_list_rail);

let ascii_badge = Label::new(None);
let top_revealer = Revealer::new();
let btn_files = Button::new();
let btn_term = Button::new();
let btn_theme = Button::new();
let page_rc: Rc<Cell<usize>> = Rc::new(Cell::new(0));
let paged_apps_rc: Rc<RefCell<Vec<AppEntry>>> = Rc::new(RefCell::new(Vec::new()));
let slide_rev = Revealer::builder().transition_type(RevealerTransitionType::Crossfade).transition_duration(190).reveal_child(false).build();
let overlay = gtk4::Overlay::new();
let backdrop = gtk4::DrawingArea::new();
backdrop.set_hexpand(true);
backdrop.set_vexpand(true);
backdrop.set_can_target(false);

type MenuGlassCache = (i32, i32, i32, i32, String, gtk4::cairo::ImageSurface);
let menu_cache: Rc<RefCell<Vec<MenuGlassCache>>> = Rc::new(RefCell::new(Vec::new()));
let menu_cache_show = menu_cache.clone();
{
    let cache_c = menu_cache.clone();
    let card_ref = card.clone();
    backdrop.set_draw_func(move |area, cr, w, h| {
        if w <= 4 || h <= 4 { return; }
        let Some(cb) = card_ref.compute_bounds(area) else { return; };
        let bx = cb.x() as f64;
        let by = cb.y() as f64;
        let bw = cb.width() as f64;
        let bh = cb.height() as f64;
        if bw <= 20.0 || bh <= 20.0 { return; }

        cr.set_antialias(gtk4::cairo::Antialias::Best);

        let mut sw = w;
        let mut sh = h;
        if let Some(d) = gtk4::gdk::Display::default() {
            if let Some(mon) = d.monitors().item(0).and_downcast::<gtk4::gdk::Monitor>() {
                let g = mon.geometry();
                if g.width() > 0 && g.height() > 0 { sw = g.width(); sh = g.height(); }
            }
        }
        let off_x = ((sw - w) / 2).max(0);
        let off_y = ((sh - h) / 2).max(0);
        let wstamp = crate::glass::cc_wall_stamp();
        let wall_opt = crate::glass::cc_get_wallpaper(sw, sh);

        let pi = std::f64::consts::PI;
        let draw_rrect = |cr: &gtk4::cairo::Context, x: f64, y: f64, rw: f64, rh: f64, rr: f64| {
            let r = rr.min(rw * 0.5).min(rh * 0.5).max(0.0);
            cr.new_sub_path();
            cr.arc(x + rw - r, y + r, r, -0.5 * pi, 0.0);
            cr.arc(x + rw - r, y + rh - r, r, 0.0, 0.5 * pi);
            cr.arc(x + r, y + rh - r, r, 0.5 * pi, pi);
            cr.arc(x + r, y + r, r, pi, 1.5 * pi);
            cr.close_path();
        };

                let mut next_cache: Vec<MenuGlassCache> = Vec::new();
        let mut section_cards: Vec<(f64, f64, f64, f64)> = Vec::new();
        let mut search_pills: Vec<(f64, f64, f64, f64)> = Vec::new();
        let mut sel_items: Vec<(f64, f64, f64, f64, bool)> = Vec::new();
        let mut dock_btns: Vec<(f64, f64, f64, f64)> = Vec::new();
        let mut icon_droplets: Vec<(f64, f64, f64, f64, f64, bool)> = Vec::new();
        let mut list_vp: Option<(f64, f64, f64, f64)> = None;

        let mut stack: Vec<gtk4::Widget> = vec![card_ref.clone().upcast()];
        while let Some(node) = stack.pop() {
            let mut ch_w = node.first_child();
            while let Some(child) = ch_w {
                if child.is_visible() {
                    if child.has_css_class("sm-bento-card") || child.has_css_class("sm-dock-rail") || child.has_css_class("sm-list-rail") {
                        if let Some(b) = child.compute_bounds(area) {
                            if b.width() >= 20.0 && b.height() >= 20.0 {
                                section_cards.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64));
                            }
                        }
                        stack.push(child.clone());
                    } else if child.has_css_class("sm-search-pill") || child.has_css_class("sm-dock-shelf") {
                        if let Some(b) = child.compute_bounds(area) {
                            if b.width() >= 20.0 && b.height() >= 20.0 {
                                search_pills.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64));
                            }
                        }
                    } else if child.is::<gtk4::ListBoxRow>() && (child.state_flags().contains(gtk4::StateFlags::SELECTED) || child.state_flags().contains(gtk4::StateFlags::PRELIGHT)) {
                        if let Some(b) = child.compute_bounds(area) {
                            if b.width() >= 20.0 && b.height() >= 20.0 {
                                sel_items.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64, true));
                            }
                        }
                    } else if (child.has_css_class("sm-grid-tile") || child.has_css_class("sm-pin-btn"))
                        && (child.has_focus() || child.state_flags().contains(gtk4::StateFlags::PRELIGHT))
                    {
                        if let Some(b) = child.compute_bounds(area) {
                            if b.width() >= 20.0 && b.height() >= 20.0 {
                                sel_items.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64, false));
                            }
                        }
                    } else if child.has_css_class("sm-pin-ico-box") {
                        if let Some(b) = child.compute_bounds(area) {
                            if b.width() >= 20.0 && b.height() >= 20.0 {
                                let r = if b.width() >= 70.0 && (b.width() - b.height()).abs() < 2.0 { (b.width() as f64) * 0.5 } else { 14.0 }; icon_droplets.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64, r, false));
                            }
                        }
                    } else if child.has_css_class("sm-app-ico-box") {
                        if let Some(b) = child.compute_bounds(area) {
                            if b.width() >= 18.0 && b.height() >= 18.0 {
                                icon_droplets.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64, 9.0, true));
                            }
                        }
                    } else if child.has_css_class("sm-dock-btn") {
                        if let Some(b) = child.compute_bounds(area) {
                            if b.width() >= 18.0 && b.height() >= 18.0 {
                                dock_btns.push((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64));
                            }
                        }
                    } else if child.is::<gtk4::ScrolledWindow>() {
                        if let Some(b) = child.compute_bounds(area) {
                            if b.width() >= 20.0 && b.height() >= 20.0 {
                                list_vp = Some((b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64));
                            }
                        }
                        stack.push(child.clone());
                    } else {
                        stack.push(child.clone());
                    }
                }
                ch_w = child.next_sibling();
            }
        }

        if section_cards.is_empty() {
            section_cards.push((bx, by, bw, bh));
        }

        let draw_specular_rim = |cr: &gtk4::cairo::Context, rx: f64, ry: f64, rw: f64, rh: f64, rr: f64, alpha: f64| {
            cr.save().ok();
            draw_rrect(cr, rx + 0.5, ry + 0.5, rw - 1.0, rh - 1.0, (rr - 0.5).max(1.0));
            let rim = gtk4::cairo::LinearGradient::new(rx, ry, rx + rw, ry + rh);
            rim.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, alpha);
            rim.add_color_stop_rgba(0.26, 1.0, 1.0, 1.0, alpha * 0.40);
            rim.add_color_stop_rgba(0.55, 1.0, 1.0, 1.0, 0.04);
            rim.add_color_stop_rgba(0.80, 0.85, 0.94, 1.0, alpha * 0.16);
            rim.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, alpha * 0.48);
            let _ = cr.set_source(&rim);
            cr.set_line_width(1.0);
            let _ = cr.stroke();
            cr.restore().ok();
        };

        for &(sx, sy, sw_c, sh_c) in &section_cards {
            let cx = off_x + sx.round() as i32;
            let cy = off_y + sy.round() as i32;
            let cw = sw_c.round() as i32;
            let ch = sh_c.round() as i32;

            if let Some(surf) = cache_c
                .borrow()
                .iter()
                .find(|(ox, oy, ow, oh, ws, _)| *ox == cx && *oy == cy && *ow == cw && *oh == ch && ws == &wstamp)
                .map(|(_, _, _, _, _, s)| s.clone())
                .or_else(|| crate::glass::render_cc_liquid_glass(wall_opt.as_deref(), sw, sh, cx, cy, cw, ch, 20.0))
            {
                cr.save().ok();
                draw_rrect(cr, sx, sy, sw_c, sh_c, 20.0);
                cr.clip();
                let _ = cr.set_source_surface(&surf, sx, sy);
                let _ = cr.paint();
                cr.restore().ok();

                draw_specular_rim(cr, sx, sy, sw_c, sh_c, 20.0, 0.88);
                next_cache.push((cx, cy, cw, ch, wstamp.clone(), surf));
            }
        }

        let mut render_droplet = |cr: &gtk4::cairo::Context, ix: f64, iy: f64, iw: f64, ih: f64, ir: f64| {
            let dcx = off_x + ix.round() as i32;
            let dcy = off_y + iy.round() as i32;
            let dcw = iw.round() as i32;
            let dch = ih.round() as i32;
            let qx = dcx & !3;
            let qy = dcy & !3;

            let dsurf = if let Some((_, _, _, _, _, s)) = cache_c
                .borrow()
                .iter()
                .find(|(ox, oy, ow, oh, ws, _)| *ox == qx && *oy == qy && *ow == dcw && *oh == dch && ws == &wstamp)
            {
                s.clone()
            } else if let Some(s) = crate::glass::render_cc_droplet_glass(wall_opt.as_deref(), sw, sh, qx, qy, dcw, dch, ir) {
                s
            } else {
                return;
            };

            cr.save().ok();
            draw_rrect(cr, ix, iy, iw, ih, ir);
            cr.clip();
            let _ = cr.set_source_surface(&dsurf, ix, iy);
            let _ = cr.paint();
            cr.restore().ok();

            next_cache.push((qx, qy, dcw, dch, wstamp.clone(), dsurf));
        };

        for &(sx, sy, sw_p, sh_p) in &search_pills {
            let srad = if sh_p <= 46.0 { sh_p * 0.5 } else { 16.0 };
            render_droplet(cr, sx, sy, sw_p, sh_p, srad);
            draw_specular_rim(cr, sx, sy, sw_p, sh_p, srad, 0.84);
        }



        for &(dx, dy, dw_p, dh_p) in &dock_btns {
            let drad = dw_p.min(dh_p) * 0.5;
            render_droplet(cr, dx, dy, dw_p, dh_p, drad);
            draw_specular_rim(cr, dx, dy, dw_p, dh_p, drad, 0.78);
        }

        for &(ix, iy, iw, ih, irad, in_list) in &icon_droplets {
            if in_list {
                if let Some((vx, vy, vw, vh)) = list_vp {
                    if iy + ih <= vy || iy >= vy + vh {
                        continue;
                    }
                    cr.save().ok();
                    draw_rrect(cr, vx, vy, vw, vh, 14.0);
                    cr.clip();
                    render_droplet(cr, ix, iy, iw, ih, irad);
                    draw_specular_rim(cr, ix, iy, iw, ih, irad, 0.72);
                    cr.restore().ok();
                }
            } else {
                render_droplet(cr, ix, iy, iw, ih, irad);
                draw_specular_rim(cr, ix, iy, iw, ih, irad, 0.80);
            }
        }

        for &(tx, ty, tw_p, th_p, is_row) in &sel_items {
            if is_row {
                if let Some((vx, vy, vw, vh)) = list_vp {
                    if ty + th_p <= vy || ty >= vy + vh {
                        continue;
                    }
                    cr.save().ok();
                    draw_rrect(cr, vx, vy, vw, vh, 14.0);
                    cr.clip();
                    render_droplet(cr, tx + 2.0, ty + 1.0, tw_p - 4.0, th_p - 2.0, 13.0);
                    draw_specular_rim(cr, tx + 2.0, ty + 1.0, tw_p - 4.0, th_p - 2.0, 13.0, 0.92);
                    cr.restore().ok();
                }
            } else {
                render_droplet(cr, tx, ty, tw_p, th_p, 15.0);
                draw_specular_rim(cr, tx, ty, tw_p, th_p, 15.0, 0.74);
            }
        }

*cache_c.borrow_mut() = next_cache;
});
}
overlay.set_child(Some(&backdrop));
{
    let bd_sel = backdrop.clone();
    list.connect_selected_rows_changed(move |_| {
        bd_sel.queue_draw();
    });
    let bd_scr = backdrop.clone();
    scroll.vadjustment().connect_value_changed(move |_| {
        bd_scr.queue_draw();
    });
}
{
let bd_tick = backdrop.clone();
let card_tick = card.clone();
let win_tick = win.clone();
let last_sig = Rc::new(RefCell::new(String::new()));
let wctr = Rc::new(Cell::new(0u32));
let cached_ws = Rc::new(RefCell::new(crate::glass::cc_wall_stamp()));
backdrop.add_tick_callback(move |area, _| {
if !win_tick.is_visible() {
return gtk4::glib::ControlFlow::Continue;
}
let wt = wctr.get().wrapping_add(1);
wctr.set(wt);
if wt % 45 == 0 {
*cached_ws.borrow_mut() = crate::glass::cc_wall_stamp();
}
let mut sig = cached_ws.borrow().clone();
let mut st: Vec<gtk4::Widget> = vec![card_tick.clone().upcast()];
while let Some(nd) = st.pop() {
let mut ch = nd.first_child();
while let Some(c) = ch {
if c.is_visible() {
                    let is_active_sel = (c.is::<gtk4::ListBoxRow>() && (c.state_flags().contains(gtk4::StateFlags::SELECTED) || c.state_flags().contains(gtk4::StateFlags::PRELIGHT)))
|| ((c.has_css_class("sm-grid-tile") || c.has_css_class("sm-pin-btn"))
&& (c.has_focus() || c.state_flags().contains(gtk4::StateFlags::PRELIGHT)));
if c.has_css_class("sm-bento-card") || c.has_css_class("sm-dock-rail") || c.has_css_class("sm-list-rail")
|| c.has_css_class("sm-search-pill") || c.has_css_class("sm-dock-shelf")
|| c.has_css_class("sm-dock-btn") || c.has_css_class("sm-pin-ico-box") || c.has_css_class("sm-app-ico-box")
|| is_active_sel
{
if let Some(b) = c.compute_bounds(area) {
sig.push_str(&format!("|{}:{:.1},{:.1},{:.1}x{:.1}", if is_active_sel { 1 } else { 0 }, b.x(), b.y(), b.width(), b.height()));
}
}
st.push(c.clone());
}
ch = c.next_sibling();
}
}
if *last_sig.borrow() != sig {
*last_sig.borrow_mut() = sig;
bd_tick.queue_draw();
}
gtk4::glib::ControlFlow::Continue
});
}
card.set_size_request(668, 444);
card.set_halign(Align::Start);
card.set_valign(Align::End);
overlay.add_overlay(&card);
slide_rev.set_child(Some(&overlay));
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

    {
        let bg_click = GestureClick::new();
        let (hp_bg, pf_bg) = (hide_panel.clone(), popover_open.clone());
        bg_click.connect_released(move |_, _, _, _| {
            if !pf_bg.get() { hp_bg(); }
        });
        backdrop.add_controller(bg_click);
    }
    let hide = hide_panel.clone();
    let pop_flag = popover_open.clone();
    win.connect_is_active_notify(move |w| {
        if w.is_visible() && !w.is_active() && !pop_flag.get() {
            hide();
        }
    });

let on_reload: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
let reload_fn: Rc<dyn Fn()> = {
let (grid_flow, grid_scroll, scroll, dots_row, page_rc, paged_apps_rc) = (grid_flow.clone(), grid_scroll.clone(), scroll.clone(), dots_row.clone(), page_rc.clone(), paged_apps_rc.clone());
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
rebuild_ui(&grid_flow, &grid_scroll, &scroll, &dots_row, &page_rc, &paged_apps_rc, &pinned_row, &list, &all_apps, &search.text(), &shown_items, cb, &hide_panel);
}
})
};
*on_reload.borrow_mut() = Some(reload_fn.clone());
{
    let all_apps_bg = all_apps.clone();
    let (gf_bg, gs_bg, sc_bg, dr_bg, pr_bg, pa_bg, pinned_bg) = (grid_flow.clone(), grid_scroll.clone(), scroll.clone(), dots_row.clone(), page_rc.clone(), paged_apps_rc.clone(), pinned_row.clone());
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
            rebuild_ui(&gf_bg, &gs_bg, &sc_bg, &dr_bg, &pr_bg, &pa_bg, &pinned_bg, &list_bg, &all_apps_bg, "", &shown_bg, &reload_bg, &hide_bg);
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
btn_theme.connect_clicked(move |_btn| { hide(); spawn_bg("lizard-settings", &["--appearance"]); });
}
// Native rounded Power Menu popover directly on the Power button
{
let hide = hide_panel.clone();
{
    let sc_page = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL | gtk4::EventControllerScrollFlags::HORIZONTAL);
    let (gf_w, db_w, pa_w, pr_w, or_w, hp_w) = (grid_flow.clone(), dots_row.clone(), paged_apps_rc.clone(), page_rc.clone(), on_reload.clone(), hide_panel.clone());
    sc_page.connect_scroll(move |_, dx, dy| {
        let delta = if dx.abs() > dy.abs() { dx } else { dy };
        let apps = pa_w.borrow().clone();
        let total = (apps.len().max(1) + 15) / 16;
        let cur = pr_w.get();
        let next = if delta > 0.0 { (cur + 1).min(total.saturating_sub(1)) } else { cur.saturating_sub(1) };
        if next != cur { pr_w.set(next); render_grid_page(&gf_w, &db_w, &apps, &pr_w, or_w.borrow().as_ref().unwrap(), &hp_w); }
        glib::Propagation::Stop
    });
    grid_scroll.add_controller(sc_page);
}
{ let h = hide_panel.clone(); btn_profile.connect_clicked(move |_| { h(); spawn_bg("lizard-settings", &[]); }); }
{ let h = hide_panel.clone(); btn_settings.connect_clicked(move |_| { h(); spawn_bg("lizard-settings", &["--appearance"]); }); }
{ let h = hide_panel.clone(); btn_restart.connect_clicked(move |_| { h(); spawn_bg("sh", &["-c", "pkill -9 lizard-bar lizard-widgets 2>/dev/null; nohup ~/.local/bin/lizard-bar >/dev/null 2>&1 & nohup ~/.local/bin/lizard-widgets >/dev/null 2>&1 &"]); }); }
let refresh_bento_slot: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
let refresh_bento: Rc<dyn Fn()> = {
    let (lhr_t, lmin_t, ld_t, lcpu_t, fcpu_t, dcpu_t, lram_t, fram_t, dram_t, lbat_t, fbat_t, dbat_t, lup_t, fup_t, dup_t, lmed_t) = (
        lbl_clock_hr.clone(), lbl_clock_min.clone(), lbl_clock_date.clone(),
        lbl_cpu.clone(), cpu_frac.clone(), da_cpu.clone(),
        lbl_ram.clone(), ram_frac.clone(), da_ram.clone(),
        lbl_bat.clone(), bat_frac.clone(), da_bat.clone(),
        lbl_up.clone(), up_frac.clone(), da_up.clone(),
        lbl_med_title.clone()
    );
    Rc::new(move || {
        if let Ok(out) = std::process::Command::new("date").args(["+%H|%M|%a, %b %d · %Ss"]).output() {
            let s = String::from_utf8_lossy(&out.stdout);
            let parts: Vec<&str> = s.trim().split('|').collect();
            if parts.len() == 3 {
                lhr_t.set_text(parts[0]);
                lmin_t.set_text(parts[1]);
                ld_t.set_text(parts[2]);
            }
        }
        if let Ok(mem) = fs::read_to_string("/proc/meminfo") {
            let (mut tot, mut avail) = (0u64, 0u64);
            for line in mem.lines() {
                if line.starts_with("MemTotal:") {
                    tot = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
                } else if line.starts_with("MemAvailable:") {
                    avail = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
                }
            }
            if tot > 0 {
                let used = tot.saturating_sub(avail);
                let frac = (used as f64 / tot as f64).clamp(0.0, 1.0);
                lram_t.set_text(&format!("{:.0}%", frac * 100.0));
                fram_t.set(frac);
                dram_t.queue_draw();
            }
        }
        if let Ok(load) = fs::read_to_string("/proc/loadavg") {
            if let Some(l1) = load.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()) {
                let ncpu = std::thread::available_parallelism().map(|n| n.get() as f64).unwrap_or(4.0);
                let frac = (l1 / ncpu).clamp(0.04, 1.0);
                lcpu_t.set_text(&format!("{:.0}%", frac * 100.0));
                fcpu_t.set(frac);
                dcpu_t.queue_draw();
            }
        }
        if let Ok(up) = fs::read_to_string("/proc/uptime") {
            if let Some(secs_s) = up.split_whitespace().next() {
                let secs = secs_s.parse::<f64>().unwrap_or(0.0) as u64;
                let hrs = secs / 3600;
                let mins = (secs % 3600) / 60;
                if hrs > 0 {
                    lup_t.set_text(&format!("{}h{}m", hrs, mins));
                } else {
                    lup_t.set_text(&format!("{}m", mins));
                }
                fup_t.set(((mins as f64) / 60.0).clamp(0.08, 1.0));
                dup_t.queue_draw();
            }
        }
        let mut found_bat = false;
        for bat in ["BAT0", "BAT1"] {
            if let Ok(cap) = fs::read_to_string(format!("/sys/class/power_supply/{}/capacity", bat)) {
                if let Ok(pct) = cap.trim().parse::<f64>() {
                    lbat_t.set_text(&format!("{:.0}%", pct));
                    fbat_t.set((pct / 100.0).clamp(0.0, 1.0));
                    dbat_t.queue_draw();
                    found_bat = true;
                    break;
                }
            }
        }
        if !found_bat {
            lbat_t.set_text("AC");
            fbat_t.set(1.0);
            dbat_t.queue_draw();
        }
        if let Ok(med) = std::process::Command::new("playerctl").args(["metadata", "--format", "{{title}}"]).output() {
            let t = String::from_utf8_lossy(&med.stdout).trim().to_string();
            if !t.is_empty() {
                lmed_t.set_text(&t);
            } else {
                lmed_t.set_text("No active media");
            }
        }
    })
};
*refresh_bento_slot.borrow_mut() = Some(refresh_bento.clone());
refresh_bento();
{
    let win_t = win.clone();
    let rb = refresh_bento.clone();
    glib::timeout_add_local(Duration::from_millis(400), move || {
        if win_t.is_visible() {
            rb();
        }
        glib::ControlFlow::Continue
    });
}
{ let h = hide_panel.clone(); btn_sleep.connect_clicked(move |_| { h(); spawn_bg("lizard-power", &["suspend"]); }); }
{ let h = hide_panel.clone(); btn_reboot.connect_clicked(move |_| { h(); spawn_bg("lizard-power", &["reboot"]); }); }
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
b_susp.connect_clicked(move |_btn| { pop.popdown(); h(); spawn_bg("lizard-power", &["suspend"]); });
}
{
let pop = pop.clone(); let h = hide.clone();
b_reb.connect_clicked(move |_btn| { pop.popdown(); h(); spawn_bg("lizard-power", &["reboot"]); });
}
{
let pop = pop.clone(); let h = hide.clone();
b_off.connect_clicked(move |_btn| { pop.popdown(); h(); spawn_bg("lizard-power", &["poweroff"]); });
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
        let (grid_flow, grid_scroll, scroll, dots_row, page_rc, paged_apps_rc) = (grid_flow.clone(), grid_scroll.clone(), scroll.clone(), dots_row.clone(), page_rc.clone(), paged_apps_rc.clone());
        glib::timeout_add_local_once(Duration::from_millis(0), move || {
            if search_gen_c.get() != gen {
                return;
            }
            rebuild_ui(&grid_flow, &grid_scroll, &scroll, &dots_row, &page_rc, &paged_apps_rc, &pinned_row, &list, &all_apps, &txt, &shown_c, &reload, &hide);
            if is_searching {
                let cnt = shown_c.borrow().len();
                badge.set_text(&format!("{}", cnt));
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
        win.set_margin(Edge::Left, 0);
        win.set_keyboard_mode(KeyboardMode::Exclusive);
                menu_cache_show.borrow_mut().clear();

        win.set_visible(true);
        win.present();
        let sr = slide_rev.clone();
        let sc = search.clone();
        let bd_show = backdrop.clone();
        glib::timeout_add_local_once(Duration::from_millis(10), move || {
            bd_show.queue_draw();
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
let sp = format!("{}/.cache/lizard-menu.sock", std::env::var("HOME").unwrap_or_default());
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
