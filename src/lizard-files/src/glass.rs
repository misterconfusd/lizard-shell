use cairo::{Context, LinearGradient};
use std::{collections::HashMap, env, f64::consts::PI, fs, path::Path};

#[derive(Clone)]
pub struct UiThemeConfig {
    pub opacity: f64,
    pub bg_preset: usize,
    pub default_folder_color: usize,
    pub folder_colors: HashMap<String, usize>,
    pub pinned_folders: Vec<String>,
    pub bookmarks: Vec<String>,
    pub preferred_term: String,
}

pub const BG_PRESET_NAMES: [&str; 6] = [
    "Translucent", "Matugen Auto", "Win11 Mica Dark", "Midnight Slate", "Obsidian Black", "Warm Espresso",
];

pub const FOLDER_PALETTES: [(&str, (f64, f64, f64), (f64, f64, f64)); 6] = [
    ("Win11 Gold", (0.86, 0.62, 0.10), (1.00, 0.82, 0.24)),
    ("Ocean Blue", (0.14, 0.44, 0.86), (0.30, 0.68, 1.00)),
    ("Emerald Green", (0.10, 0.60, 0.40), (0.24, 0.84, 0.58)),
    ("Coral Red", (0.78, 0.20, 0.26), (0.98, 0.38, 0.44)),
    ("Royal Purple", (0.48, 0.26, 0.82), (0.68, 0.48, 0.98)),
    ("Rose Pink", (0.80, 0.28, 0.60), (0.98, 0.48, 0.78)),
];

impl UiThemeConfig {
    pub fn load() -> Self {
        let mut cfg = Self {
            opacity: 0.88, bg_preset: 2, default_folder_color: 0, folder_colors: HashMap::new(),
            pinned_folders: Vec::new(), bookmarks: Vec::new(), preferred_term: String::new(),
        };
        let path = format!("{}/.config/lizard-files.conf", env::var("HOME").unwrap_or_default());
        if let Ok(txt) = fs::read_to_string(&path) {
            for line in txt.lines() {
                if let Some(v) = line.strip_prefix("opacity=") { if let Ok(o) = v.trim().parse::<f64>() { cfg.opacity = o.clamp(0.30, 1.0); } }
                else if let Some(v) = line.strip_prefix("default_folder=") { if let Ok(c) = v.trim().parse::<usize>() { cfg.default_folder_color = c % 6; } }
                else if let Some(v) = line.strip_prefix("bg_preset=") { if let Ok(p) = v.trim().parse::<usize>() { cfg.bg_preset = p % BG_PRESET_NAMES.len(); } }
                else if let Some(v) = line.strip_prefix("term=") { cfg.preferred_term = v.trim().to_string(); }
                else if let Some(v) = line.strip_prefix("pin=") { let p = v.trim(); if !p.is_empty() && !cfg.pinned_folders.iter().any(|x| x == p) { cfg.pinned_folders.push(p.into()); } }
                else if let Some(v) = line.strip_prefix("bookmark=") { let p = v.trim(); if !p.is_empty() && !cfg.bookmarks.iter().any(|x| x == p) { cfg.bookmarks.push(p.into()); } }
                else if let Some(v) = line.strip_prefix("folder=") {
                    if let Some((fp, ci)) = v.rsplit_once('|') {
                        if let Ok(c) = ci.trim().parse::<usize>() {
                            let clean = fp.trim().trim_end_matches('/');
                            if !clean.is_empty() { cfg.folder_colors.insert(clean.to_string(), c % 6); }
                        }
                    }
                }
            }
        }
        cfg
    }
    pub fn save(&self) {
        let path = format!("{}/.config/lizard-files.conf", env::var("HOME").unwrap_or_default());
        let mut out = format!("opacity={:.2}\nbg_preset={}\ndefault_folder={}\nterm={}\n", self.opacity, self.bg_preset, self.default_folder_color, self.preferred_term);
        for (k, v) in &self.folder_colors { out.push_str(&format!("folder={}|{}\n", k, v)); }
        for p in &self.pinned_folders { out.push_str(&format!("pin={}\n", p)); }
        for b in &self.bookmarks { out.push_str(&format!("bookmark={}\n", b)); }
        let _ = fs::write(path, out);
    }
    pub fn clean_key(path: &Path) -> String {
        let s = path.to_string_lossy();
        let trimmed = s.trim_end_matches('/');
        if trimmed.is_empty() { "/".to_string() } else { trimmed.to_string() }
    }
    pub fn get_folder_color(&self, path: &Path) -> usize {
        let ck = Self::clean_key(path);
        if let Some(&v) = self.folder_colors.get(&ck) { return v; }
        if let Ok(canon) = path.canonicalize() {
            if let Some(&v) = self.folder_colors.get(&Self::clean_key(&canon)) { return v; }
        }
        self.default_folder_color
    }
    pub fn set_folder_color(&mut self, path: &Path, idx: usize) {
        let v = idx % 6;
        self.folder_colors.insert(Self::clean_key(path), v);
        if let Ok(canon) = path.canonicalize() {
            self.folder_colors.insert(Self::clean_key(&canon), v);
        }
    }
    pub fn colors(&self) -> ((f64, f64, f64), (f64, f64, f64), (f64, f64, f64)) {
        let (m_bg, m_fg, m_acc) = read_matugen();
        let bg = match self.bg_preset {
            0 => (0.10, 0.12, 0.16), // Translucent cool glass tint
            1 => m_bg,
            2 => (0.125, 0.125, 0.133),
            3 => (0.085, 0.105, 0.155),
            4 => (0.055, 0.058, 0.068),
            _ => (0.145, 0.120, 0.115),
        };
        (bg, m_fg, m_acc)
    }
}

pub fn read_matugen() -> ((f64, f64, f64), (f64, f64, f64), (f64, f64, f64)) {
    let p = format!("{}/.config/matugen/colors.json", env::var("HOME").unwrap_or_default());
    let (mut bg, mut fg, mut acc) = ((0.125, 0.125, 0.133), (0.95, 0.96, 0.98), (0.38, 0.72, 0.98));
    let parse_hex = |hex: &str| -> Option<(f64, f64, f64)> {
        let h = hex.trim_start_matches('#');
        if h.len() < 6 { return None; }
        Some((u8::from_str_radix(&h[0..2], 16).ok()? as f64 / 255.0, u8::from_str_radix(&h[2..4], 16).ok()? as f64 / 255.0, u8::from_str_radix(&h[4..6], 16).ok()? as f64 / 255.0))
    };
    if let Ok(txt) = fs::read_to_string(&p) {
        let extract = |k: &str| -> Option<(f64, f64, f64)> {
            let idx = txt.find(&format!("\"{}\"", k))?;
            let rest = &txt[idx + k.len() + 2..];
            let hash = rest.find('#')?;
            parse_hex(&rest[hash..hash + 7])
        };
        if let Some(v) = extract("surface") { bg = v; }
        if let Some(v) = extract("on_surface") { fg = v; }
        if let Some(v) = extract("primary") { acc = v; }
    }
    (bg, fg, acc)
}

pub fn draw_rrect(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);
    cr.new_path();
    cr.arc(x + w - rad, y + rad, rad, -0.5 * PI, 0.0);
    cr.arc(x + w - rad, y + h - rad, rad, 0.0, 0.5 * PI);
    cr.arc(x + rad, y + h - rad, rad, 0.5 * PI, PI);
    cr.arc(x + rad, y + rad, rad, PI, 1.5 * PI);
    cr.close_path();
}

#[allow(dead_code)]
pub fn draw_chrome_tab(cr: &Context, x: f64, y: f64, w: f64, h: f64) {
    let (r, sk) = (10.0, 6.0);
    cr.new_sub_path();
    cr.move_to(x - sk, y + h); cr.arc_negative(x - sk, y + h - sk, sk, 0.5 * PI, 0.0);
    cr.line_to(x, y + r); cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.line_to(x + w - r, y); cr.arc(x + w - r, y + r, r, -0.5 * PI, 0.0);
    cr.line_to(x + w, y + h - sk); cr.arc_negative(x + w + sk, y + h - sk, sk, PI, 0.5 * PI);
}


pub fn draw_win11_folder_named(cr: &Context, x: f64, y: f64, w: f64, h: f64, color_idx: usize, _name: &str) {
    cr.new_path();
    cr.set_antialias(cairo::Antialias::Best);
    let (_, back, front) = FOLDER_PALETTES[color_idx % FOLDER_PALETTES.len()];
    let r = w * 0.11;
    draw_rrect(cr, x + 1.0, y + h * 0.20, w - 2.0, h * 0.82, r);
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.22); let _ = cr.fill();
    cr.set_source_rgb(back.0, back.1, back.2);
    draw_rrect(cr, x, y + h * 0.04, w * 0.46, h * 0.34, r * 0.8); let _ = cr.fill();
    draw_rrect(cr, x, y + h * 0.15, w, h * 0.83, r); let _ = cr.fill();
    let shade = cairo::LinearGradient::new(x, y + h * 0.30, x, y + h);
    let lift = |c: f64| c + (1.0 - c) * 0.28;
    shade.add_color_stop_rgb(0.0, lift(front.0), lift(front.1), lift(front.2));
    shade.add_color_stop_rgb(1.0, front.0, front.1, front.2);
    draw_rrect(cr, x, y + h * 0.29, w, h * 0.69, r);
    let _ = cr.set_source(&shade); let _ = cr.fill();
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.45);
    cr.rectangle(x + r, y + h * 0.29 + 0.5, w - 2.0 * r, 1.0); let _ = cr.fill();
}

pub fn draw_win11_folder(cr: &Context, x: f64, y: f64, w: f64, h: f64, color_idx: usize) {
    draw_win11_folder_named(cr, x, y, w, h, color_idx, "");
}

pub fn draw_win11_file(cr: &Context, x: f64, y: f64, w: f64, h: f64, ext: &str, acc: (f64, f64, f64)) {
    cr.new_path();
    cr.set_antialias(cairo::Antialias::Best);
    let (fold, r) = ((w * 0.30).max(5.0), 4.0);
    if w >= 22.0 { draw_rrect(cr, x + 1.0, y + 2.0, w, h, r); cr.set_source_rgba(0.0, 0.0, 0.0, 0.22); let _ = cr.fill(); }
    cr.new_sub_path();
    cr.move_to(x + r, y); cr.line_to(x + w - fold, y); cr.line_to(x + w, y + fold);
    cr.line_to(x + w, y + h - r); cr.arc(x + w - r, y + h - r, r, 0.0, 0.5 * PI);
    cr.line_to(x + r, y + h); cr.arc(x + r, y + h - r, r, 0.5 * PI, PI);
    cr.line_to(x, y + r); cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
    let grad = LinearGradient::new(x, y, x, y + h);
    grad.add_color_stop_rgba(0.0, 0.99, 0.995, 1.0, 0.99);
    grad.add_color_stop_rgba(1.0, 0.87, 0.90, 0.96, 0.99);
    let _ = cr.set_source(&grad); let _ = cr.fill();
    cr.new_sub_path(); cr.move_to(x + w - fold, y); cr.line_to(x + w - fold, y + fold); cr.line_to(x + w, y + fold); cr.close_path();
    cr.set_source_rgba(0.72, 0.78, 0.88, 0.98); let _ = cr.fill();
    if w >= 22.0 && !ext.is_empty() {
        let badge_col = match ext {
            "ZIP" | "7Z" | "RAR" | "TAR" | "GZ" | "XZ" | "ISO" => (0.88, 0.54, 0.12),
            "PNG" | "JPG" | "JPEG" | "WEBP" | "GIF" | "SVG" => (0.10, 0.64, 0.76),
            "MP4" | "MKV" | "WEBM" | "MOV" | "MP3" | "FLAC" => (0.56, 0.28, 0.86),
            "PDF" | "MD" | "TXT" | "DOC" | "DOCX" => (0.14, 0.48, 0.90),
            "RS" | "PY" | "SH" | "JS" | "TS" | "JSON" | "KDL" => (0.14, 0.64, 0.44),
            _ => acc,
        };
        let bh = 12.0; let by = y + h - bh - 3.0;
        draw_rrect(cr, x + 2.5, by, w - 5.0, bh, 3.5);
        cr.set_source_rgba(badge_col.0, badge_col.1, badge_col.2, 0.98); let _ = cr.fill();
        let short_ext: String = ext.chars().take(4).collect::<String>();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.99); cr.set_font_size(7.6);
        let ew = cr.text_extents(&short_ext).map(|e| e.x_advance()).unwrap_or(14.0);
        cr.move_to((x + (w - ew) * 0.5).round(), (by + 9.0).round()); let _ = cr.show_text(&short_ext);
    }
}

pub fn draw_win11_cmd_icon(cr: &Context, idx: usize, x: f64, y: f64, fg: (f64, f64, f64), acc: (f64, f64, f64)) {
    let _ = cr.save();
    cr.translate(x - 0.5, y - 0.5);
    cr.new_path();
    cr.set_antialias(cairo::Antialias::Best);
    cr.set_line_width(1.4);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    let line = |p: &[(f64, f64)]| { cr.new_sub_path(); for &(a, b) in p { cr.line_to(a, b); } };
    let ring = |a: f64, b: f64, r: f64| { cr.new_sub_path(); cr.arc(a, b, r, 0.0, 2.0 * PI); };
    let bx = |a: f64, b: f64, w: f64, h: f64| {
        let r = 1.8;
        cr.new_sub_path();
        cr.arc(a + w - r, b + r, r, -0.5 * PI, 0.0);
        cr.arc(a + w - r, b + h - r, r, 0.0, 0.5 * PI);
        cr.arc(a + r, b + h - r, r, 0.5 * PI, PI);
        cr.arc(a + r, b + r, r, PI, 1.5 * PI);
        cr.close_path();
    };
    if idx == 0 { cr.set_source_rgb(acc.0, acc.1, acc.2); } else { cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); }
    match idx {
        0 => { line(&[(8.0, 2.5), (8.0, 13.5)]); line(&[(2.5, 8.0), (13.5, 8.0)]); cr.set_line_width(1.9); }
        1 => { ring(4.0, 12.0, 2.2); ring(12.0, 12.0, 2.2); line(&[(5.4, 10.3), (12.0, 2.0)]); line(&[(10.6, 10.3), (4.0, 2.0)]); }
        2 => { bx(5.5, 5.0, 8.5, 9.5); line(&[(3.5, 11.0), (2.0, 11.0), (2.0, 1.5), (10.5, 1.5), (10.5, 3.0)]); }
        3 => { bx(2.5, 3.0, 11.0, 11.5); bx(5.5, 1.5, 5.0, 3.0); }
        4 => { line(&[(8.0, 4.5), (1.5, 4.5), (1.5, 11.5), (8.0, 11.5)]); line(&[(12.0, 4.5), (14.5, 4.5), (14.5, 11.5), (12.0, 11.5)]); line(&[(10.0, 2.0), (10.0, 14.0)]); line(&[(8.5, 2.0), (11.5, 2.0)]); line(&[(8.5, 14.0), (11.5, 14.0)]); }
        5 => { line(&[(2.0, 4.0), (14.0, 4.0)]); line(&[(6.0, 4.0), (6.0, 2.0), (10.0, 2.0), (10.0, 4.0)]); line(&[(3.5, 4.0), (4.3, 14.0), (11.7, 14.0), (12.5, 4.0)]); line(&[(6.5, 7.0), (6.7, 11.0)]); line(&[(9.5, 7.0), (9.3, 11.0)]); }
        6 => { bx(1.5, 2.5, 13.0, 11.0); line(&[(4.0, 5.5), (6.5, 8.0), (4.0, 10.5)]); line(&[(8.5, 10.5), (11.5, 10.5)]); }
        7 => { for (a, b) in [(2.0, 2.0), (9.0, 2.0), (2.0, 9.0), (9.0, 9.0)] { bx(a, b, 5.0, 5.0); } }
        8 => { bx(1.5, 2.5, 13.0, 11.0); line(&[(10.0, 2.5), (10.0, 13.5)]); }
        _ => { for (k, knob) in [(4.0, 10.5), (8.0, 5.5), (12.0, 9.0)] { line(&[(2.0, k), (14.0, k)]); ring(knob, k, 1.7); } }
    }
    let _ = cr.stroke();
    let _ = cr.restore();
}

pub fn draw_win11_place_icon(cr: &Context, label: &str, badge: &str, is_drive: bool, is_usb: bool, is_mounted: bool, x: f64, y: f64, acc: (f64, f64, f64)) {
    cr.new_path();
    cr.set_antialias(cairo::Antialias::Best);
    if badge == "BMK" {
        cr.new_sub_path(); cr.set_source_rgba(0.98, 0.78, 0.22, 0.98);
        let (cx, cy) = (x + 8.0, y + 8.0);
        for i in 0..10 {
            let r = if i % 2 == 0 { 7.0 } else { 3.1 };
            let a = (i as f64) * PI / 5.0 - 0.5 * PI;
            if i == 0 { cr.move_to(cx + r * a.cos(), cy + r * a.sin()); } else { cr.line_to(cx + r * a.cos(), cy + r * a.sin()); }
        }
        cr.close_path(); let _ = cr.fill(); return;
    }
    if is_drive {
        if is_usb { draw_rrect(cr, x + 4.5, y + 0.5, 7.0, 4.5, 1.2); cr.set_source_rgba(0.84, 0.88, 0.94, 0.98); let _ = cr.fill(); draw_rrect(cr, x + 2.5, y + 4.5, 11.0, 10.5, 3.0); cr.set_source_rgba(0.20, 0.60, 0.98, 0.98); let _ = cr.fill(); }
        else { draw_rrect(cr, x + 0.5, y + 3.5, 15.0, 9.0, 3.0); cr.set_source_rgba(0.72, 0.78, 0.86, 0.98); let _ = cr.fill(); cr.new_sub_path(); if is_mounted { cr.set_source_rgba(0.22, 0.90, 0.52, 0.99); } else { cr.set_source_rgba(0.98, 0.66, 0.20, 0.99); } cr.arc(x + 12.6, y + 8.0, 1.7, 0.0, 2.0 * PI); let _ = cr.fill(); }
        return;
    }
    match label {
        "Home" => {
            draw_rrect(cr, x + 2.6, y + 6.6, 10.8, 8.2, 2.2);
            cr.set_source_rgba(0.92, 0.96, 1.0, 0.98);
            let _ = cr.fill();
            draw_rrect(cr, x + 6.4, y + 9.6, 3.2, 5.2, 1.2);
            cr.set_source_rgba(0.20, 0.62, 1.0, 0.98);
            let _ = cr.fill();
            cr.new_sub_path();
            cr.set_source_rgba(0.22, 0.65, 1.0, 0.99);
            cr.set_line_width(2.2);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_line_join(cairo::LineJoin::Round);
            cr.move_to(x + 1.4, y + 7.4);
            cr.line_to(x + 8.0, y + 1.6);
            cr.line_to(x + 14.6, y + 7.4);
            let _ = cr.stroke();
            cr.new_sub_path();
            cr.move_to(x + 8.0, y + 2.0);
            cr.line_to(x + 2.6, y + 6.8);
            cr.line_to(x + 13.4, y + 6.8);
            cr.close_path();
            let _ = cr.fill();
        }
        "Desktop" => { draw_rrect(cr, x + 0.8, y + 1.2, 14.4, 10.2, 2.8); cr.set_source_rgba(0.20, 0.62, 0.98, 0.99); let _ = cr.fill(); draw_rrect(cr, x + 4.5, y + 12.4, 7.0, 2.2, 1.0); cr.set_source_rgba(0.78, 0.84, 0.92, 0.96); let _ = cr.fill(); }
        "Downloads" => { draw_rrect(cr, x + 6.2, y + 0.8, 3.6, 8.0, 1.5); cr.set_source_rgba(0.20, 0.68, 1.0, 0.99); let _ = cr.fill(); cr.new_sub_path(); cr.move_to(x + 2.8, y + 7.2); cr.line_to(x + 8.0, y + 12.6); cr.line_to(x + 13.2, y + 7.2); cr.close_path(); let _ = cr.fill(); }
        "Documents" => draw_win11_file(cr, x + 1.8, y + 0.5, 12.4, 14.8, "", acc),
        "Pictures" => {
            draw_rrect(cr, x + 0.8, y + 1.4, 14.4, 13.0, 3.0);
            cr.set_source_rgba(0.18, 0.68, 0.96, 0.99);
            let _ = cr.fill();
            let _ = cr.save();
            draw_rrect(cr, x + 0.8, y + 1.4, 14.4, 13.0, 3.0);
            cr.clip();
            cr.new_sub_path();
            cr.arc(x + 11.4, y + 4.8, 1.7, 0.0, 2.0 * PI);
            cr.set_source_rgba(1.0, 0.90, 0.38, 0.99);
            let _ = cr.fill();
            cr.new_sub_path();
            cr.set_source_rgba(0.10, 0.44, 0.72, 0.98);
            cr.move_to(x + 5.5, y + 14.4);
            cr.line_to(x + 10.6, y + 8.4);
            cr.line_to(x + 15.6, y + 14.4);
            cr.close_path();
            let _ = cr.fill();
            cr.new_sub_path();
            cr.set_source_rgba(0.92, 0.97, 1.0, 0.96);
            cr.move_to(x + 0.4, y + 14.4);
            cr.line_to(x + 6.2, y + 7.6);
            cr.line_to(x + 11.8, y + 14.4);
            cr.close_path();
            let _ = cr.fill();
            let _ = cr.restore();
        }
        "Music" => {
            cr.set_source_rgba(0.98, 0.36, 0.60, 0.99);
            for (nx, ny) in [(4.0, 12.6), (11.6, 11.0)] {
                let _ = cr.save();
                cr.translate(x + nx, y + ny);
                cr.rotate(-0.32);
                cr.scale(1.25, 0.92);
                cr.new_sub_path();
                cr.arc(0.0, 0.0, 2.2, 0.0, 2.0 * PI);
                let _ = cr.fill();
                let _ = cr.restore();
            }
            cr.set_line_width(1.75);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.new_sub_path();
            cr.move_to(x + 5.8, y + 12.2);
            cr.line_to(x + 5.8, y + 3.0);
            cr.line_to(x + 13.6, y + 1.4);
            cr.line_to(x + 13.6, y + 10.6);
            let _ = cr.stroke();
            cr.new_sub_path();
            cr.move_to(x + 5.8, y + 2.6);
            cr.line_to(x + 13.6, y + 1.0);
            cr.line_to(x + 13.6, y + 3.6);
            cr.line_to(x + 5.8, y + 5.2);
            cr.close_path();
            let _ = cr.fill();
        }
        "Videos" => { draw_rrect(cr, x + 0.8, y + 1.5, 14.4, 12.5, 3.0); cr.set_source_rgba(0.58, 0.36, 0.98, 0.99); let _ = cr.fill(); cr.new_sub_path(); cr.set_source_rgba(1.0, 1.0, 1.0, 0.98); cr.move_to(x + 6.2, y + 4.6); cr.line_to(x + 11.4, y + 7.8); cr.line_to(x + 6.2, y + 11.0); cr.close_path(); let _ = cr.fill(); }
        "Recycle Bin" => { cr.set_source_rgba(0.80, 0.86, 0.94, 0.96); draw_rrect(cr, x + 2.2, y + 2.5, 11.6, 2.2, 1.0); let _ = cr.fill(); draw_rrect(cr, x + 3.4, y + 5.2, 9.2, 9.2, 2.2); cr.set_source_rgba(0.68, 0.76, 0.88, 0.88); let _ = cr.fill(); }
        _ => draw_win11_folder(cr, x + 0.8, y + 1.8, 14.4, 12.4, 0),
    }
}
