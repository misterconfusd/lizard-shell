use cairo::{Context, LinearGradient};
use std::{collections::HashMap, env, f64::consts::PI, fs, path::Path};

#[derive(Clone)]
pub struct UiThemeConfig {
    pub opacity: f64,
    pub bg_preset: usize,
    pub folder_colors: HashMap<String, usize>,
    pub pinned_folders: Vec<String>,
}

pub const BG_PRESET_NAMES: [&str; 5] = ["Matugen Auto", "Win11 Mica Dark", "Midnight Slate", "Obsidian Black", "Warm Espresso"];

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
        let mut cfg = Self { opacity: 0.94, bg_preset: 1, folder_colors: HashMap::new(), pinned_folders: Vec::new() };
        let path = format!("{}/.config/lizard-files.conf", env::var("HOME").unwrap_or_default());
        if let Ok(txt) = fs::read_to_string(&path) {
            for line in txt.lines() {
                if let Some(v) = line.strip_prefix("opacity=") { if let Ok(o) = v.trim().parse::<f64>() { cfg.opacity = o.clamp(0.45, 1.0); } }
                else if let Some(v) = line.strip_prefix("bg_preset=") { if let Ok(p) = v.trim().parse::<usize>() { cfg.bg_preset = p % 5; } }
                else if let Some(v) = line.strip_prefix("pin=") { let p = v.trim(); if !p.is_empty() { cfg.pinned_folders.push(p.into()); } }
                else if let Some(v) = line.strip_prefix("folder=") {
                    if let Some((fp, ci)) = v.rsplit_once('|') { if let Ok(c) = ci.trim().parse::<usize>() { cfg.folder_colors.insert(fp.into(), c % 6); } }
                }
            }
        }
        cfg
    }
    pub fn save(&self) {
        let path = format!("{}/.config/lizard-files.conf", env::var("HOME").unwrap_or_default());
        let mut out = format!("opacity={:.2}\nbg_preset={}\n", self.opacity, self.bg_preset);
        for (k, v) in &self.folder_colors { out.push_str(&format!("folder={}|{}\n", k, v)); }
        for p in &self.pinned_folders { out.push_str(&format!("pin={}\n", p)); }
        let _ = fs::write(path, out);
    }
    pub fn norm_key(path: &Path) -> String { path.canonicalize().unwrap_or_else(|_| path.to_path_buf()).display().to_string() }
    pub fn get_folder_color(&self, path: &Path) -> usize {
        self.folder_colors.get(&Self::norm_key(path)).or_else(|| self.folder_colors.get(&path.display().to_string())).copied().unwrap_or(0)
    }
    pub fn set_folder_color(&mut self, path: &Path, idx: usize) {
        let v = idx % 6;
        self.folder_colors.insert(Self::norm_key(path), v);
        self.folder_colors.insert(path.display().to_string(), v);
    }
    pub fn colors(&self) -> ((f64, f64, f64), (f64, f64, f64), (f64, f64, f64)) {
        let (m_bg, m_fg, m_acc) = read_matugen();
        let bg = match self.bg_preset { 0 => m_bg, 1 => (0.125, 0.125, 0.133), 2 => (0.085, 0.105, 0.155), 3 => (0.055, 0.058, 0.068), _ => (0.145, 0.120, 0.115) };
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
    cr.new_sub_path();
    cr.arc(x + w - rad, y + rad, rad, -0.5 * PI, 0.0);
    cr.arc(x + w - rad, y + h - rad, rad, 0.0, 0.5 * PI);
    cr.arc(x + rad, y + h - rad, rad, 0.5 * PI, PI);
    cr.arc(x + rad, y + rad, rad, PI, 1.5 * PI);
    cr.close_path();
}

pub fn draw_chrome_tab(cr: &Context, x: f64, y: f64, w: f64, h: f64) {
    let (r, sk) = (10.0, 6.0);
    cr.new_sub_path();
    cr.move_to(x - sk, y + h); cr.arc_negative(x - sk, y + h - sk, sk, 0.5 * PI, 0.0);
    cr.line_to(x, y + r); cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.line_to(x + w - r, y); cr.arc(x + w - r, y + r, r, -0.5 * PI, 0.0);
    cr.line_to(x + w, y + h - sk); cr.arc_negative(x + w + sk, y + h - sk, sk, PI, 0.5 * PI);
    cr.close_path();
}

pub fn stroke_tab_rim(cr: &Context, x: f64, y: f64, w: f64, h: f64) {
    draw_chrome_tab(cr, x, y, w, h);
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.16); cr.set_line_width(1.0); let _ = cr.stroke();
}

pub fn draw_win11_folder_named(cr: &Context, x: f64, y: f64, w: f64, h: f64, color_idx: usize, name: &str) {
    let (_, back_c, front_c) = FOLDER_PALETTES[color_idx % FOLDER_PALETTES.len()];
    let (tab_w, tab_h, r) = (w * 0.44, h * 0.22, (w * 0.12).max(3.0));
    if w >= 24.0 {
        draw_rrect(cr, x + 1.0, y + h * 0.88, w - 2.0, h * 0.16, 3.0);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.24); let _ = cr.fill();
    }
    draw_rrect(cr, x, y, tab_w, tab_h + 4.0, (w * 0.09).max(2.0));
    cr.set_source_rgba(back_c.0, back_c.1, back_c.2, 0.99); let _ = cr.fill();
    draw_rrect(cr, x, y + tab_h * 0.48, w, h - tab_h * 0.48, r);
    cr.set_source_rgba(back_c.0, back_c.1, back_c.2, 0.99); let _ = cr.fill();
    if w >= 22.0 {
        draw_rrect(cr, x + w * 0.08, y + tab_h * 0.78, w * 0.84, h * 0.34, 2.5);
        cr.set_source_rgba(0.98, 0.99, 1.0, 0.95); let _ = cr.fill();
    }
    let (fy, fh) = (y + tab_h * 1.14, (h - tab_h * 1.14).max(6.0));
    draw_rrect(cr, x, fy, w, fh, r);
    let grad = LinearGradient::new(x, fy, x + w * 0.25, fy + fh);
    grad.add_color_stop_rgba(0.0, (front_c.0 + 0.12).min(1.0), (front_c.1 + 0.12).min(1.0), (front_c.2 + 0.12).min(1.0), 0.99);
    grad.add_color_stop_rgba(1.0, front_c.0 * 0.85, front_c.1 * 0.85, front_c.2 * 0.85, 0.99);
    let _ = cr.set_source(&grad); let _ = cr.fill();
    if w >= 22.0 {
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.36);
        cr.rectangle(x + r * 0.6, fy + 0.8, w - r * 1.2, 1.1); let _ = cr.fill();
        let (cx, cy) = (x + w * 0.5, fy + fh * 0.54);
        cr.set_source_rgba(0.14, 0.10, 0.04, 0.42);
        match name.to_lowercase().as_str() {
            "downloads" => {
                cr.rectangle(cx - 1.5, cy - 5.5, 3.0, 6.5); let _ = cr.fill();
                cr.new_sub_path(); cr.move_to(cx - 5.0, cy + 0.5); cr.line_to(cx, cy + 5.8); cr.line_to(cx + 5.0, cy + 0.5); cr.close_path(); let _ = cr.fill();
            }
            "pictures" | "wallpapers" | "screenshots" => {
                draw_rrect(cr, cx - 6.0, cy - 4.5, 12.0, 9.0, 1.8); cr.set_line_width(1.3); let _ = cr.stroke();
                cr.new_sub_path(); cr.arc(cx + 2.8, cy - 1.8, 1.2, 0.0, 2.0 * PI); let _ = cr.fill();
            }
            "music" => {
                cr.new_sub_path(); cr.arc(cx - 2.5, cy + 3.0, 2.0, 0.0, 2.0 * PI); cr.new_sub_path(); cr.arc(cx + 3.0, cy + 1.8, 2.0, 0.0, 2.0 * PI); let _ = cr.fill();
                cr.rectangle(cx - 1.2, cy - 4.5, 1.5, 7.5); cr.rectangle(cx + 4.3, cy - 5.5, 1.5, 7.3); let _ = cr.fill();
            }
            "videos" => {
                cr.new_sub_path(); cr.move_to(cx - 3.2, cy - 4.5); cr.line_to(cx + 4.8, cy); cr.line_to(cx - 3.2, cy + 4.5); cr.close_path(); let _ = cr.fill();
            }
            "documents" | "projects" => {
                cr.rectangle(cx - 5.0, cy - 3.2, 10.0, 1.5); cr.rectangle(cx - 5.0, cy + 0.2, 7.0, 1.5); let _ = cr.fill();
            }
            _ => {}
        }
    }
}

pub fn draw_win11_folder(cr: &Context, x: f64, y: f64, w: f64, h: f64, color_idx: usize) {
    draw_win11_folder_named(cr, x, y, w, h, color_idx, "");
}

pub fn draw_win11_file(cr: &Context, x: f64, y: f64, w: f64, h: f64, ext: &str, acc: (f64, f64, f64)) {
    let (fold, r) = ((w * 0.30).max(5.0), 4.0);
    if w >= 22.0 {
        draw_rrect(cr, x + 1.0, y + 2.0, w, h, r);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.22); let _ = cr.fill();
    }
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

    if w >= 22.0 {
        cr.set_source_rgba(0.62, 0.68, 0.78, 0.55);
        cr.rectangle(x + 5.0, y + fold + 3.0, w - 11.0, 1.5);
        cr.rectangle(x + 5.0, y + fold + 7.0, w - 14.0, 1.5);
        let _ = cr.fill();
    }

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
        cr.move_to(x + (w - ew) * 0.5, by + 9.0); let _ = cr.show_text(&short_ext);
    }
}

pub fn draw_win11_cmd_icon(cr: &Context, idx: usize, x: f64, y: f64, fg: (f64, f64, f64), acc: (f64, f64, f64)) {
    cr.set_line_width(1.5);
    match idx {
        0 => {
            cr.new_sub_path(); cr.arc(x + 7.5, y + 7.5, 6.8, 0.0, 2.0 * PI);
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98); let _ = cr.fill();
            cr.set_source_rgba(0.08, 0.10, 0.14, 0.98);
            draw_rrect(cr, x + 6.8, y + 3.8, 1.6, 7.4, 0.8); draw_rrect(cr, x + 3.8, y + 6.8, 7.4, 1.6, 0.8); let _ = cr.fill();
        }
        1 => {
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92);
            cr.new_sub_path(); cr.arc(x + 4.5, y + 11.0, 2.2, 0.0, 2.0 * PI);
            cr.new_sub_path(); cr.arc(x + 10.5, y + 11.0, 2.2, 0.0, 2.0 * PI); let _ = cr.stroke();
            cr.new_sub_path(); cr.move_to(x + 6.0, y + 9.2); cr.line_to(x + 11.0, y + 2.5);
            cr.move_to(x + 9.0, y + 9.2); cr.line_to(x + 4.0, y + 2.5); let _ = cr.stroke();
        }
        2 => { cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); draw_rrect(cr, x + 2.5, y + 2.0, 7.5, 9.0, 2.0); let _ = cr.stroke(); draw_rrect(cr, x + 5.5, y + 4.5, 7.5, 9.0, 2.0); let _ = cr.stroke(); }
        3 => { cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); draw_rrect(cr, x + 3.0, y + 3.0, 9.0, 10.5, 2.0); let _ = cr.stroke(); draw_rrect(cr, x + 5.5, y + 1.5, 4.0, 2.5, 1.0); let _ = cr.fill(); }
        4 => { cr.set_source_rgba(acc.0, acc.1, acc.2, 0.95); draw_rrect(cr, x + 1.5, y + 3.5, 12.0, 8.0, 2.5); let _ = cr.stroke(); cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.rectangle(x + 9.0, y + 2.0, 1.5, 11.0); let _ = cr.fill(); }
        5 => { cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); cr.rectangle(x + 2.5, y + 3.5, 10.0, 1.5); cr.rectangle(x + 5.5, y + 1.8, 4.0, 1.5); let _ = cr.fill(); draw_rrect(cr, x + 3.5, y + 5.5, 8.0, 8.0, 2.0); let _ = cr.stroke(); }
        6 => { cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); draw_rrect(cr, x + 1.5, y + 2.5, 12.0, 10.0, 2.5); let _ = cr.stroke(); cr.new_sub_path(); cr.move_to(x + 4.0, y + 5.5); cr.line_to(x + 6.5, y + 7.5); cr.line_to(x + 4.0, y + 9.5); let _ = cr.stroke(); }
        7 => { cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); draw_rrect(cr, x + 2.2, y + 2.8, 4.5, 4.5, 1.2); draw_rrect(cr, x + 8.3, y + 2.8, 4.5, 4.5, 1.2); draw_rrect(cr, x + 2.2, y + 8.5, 4.5, 4.5, 1.2); draw_rrect(cr, x + 8.3, y + 8.5, 4.5, 4.5, 1.2); let _ = cr.fill(); }
        8 => { cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); draw_rrect(cr, x + 1.5, y + 2.5, 12.0, 10.0, 2.5); let _ = cr.stroke(); cr.set_source_rgba(acc.0, acc.1, acc.2, 0.95); draw_rrect(cr, x + 9.0, y + 3.2, 3.8, 8.6, 1.2); let _ = cr.fill(); }
        _ => { let (cx, cy) = (x + 7.5, y + 7.5); cr.set_source_rgba(fg.0, fg.1, fg.2, 0.94); cr.new_sub_path(); cr.arc(cx, cy, 4.4, 0.0, 2.0 * PI); let _ = cr.stroke(); cr.new_sub_path(); cr.arc(cx, cy, 1.7, 0.0, 2.0 * PI); let _ = cr.fill(); }
    }
}

pub fn draw_win11_place_icon(cr: &Context, label: &str, is_drive: bool, is_usb: bool, is_mounted: bool, x: f64, y: f64, acc: (f64, f64, f64)) {
    if is_drive {
        if is_usb {
            draw_rrect(cr, x + 4.5, y + 0.5, 7.0, 4.5, 1.2);
            cr.set_source_rgba(0.84, 0.88, 0.94, 0.98); let _ = cr.fill();
            draw_rrect(cr, x + 2.5, y + 4.5, 11.0, 10.5, 3.0);
            cr.set_source_rgba(0.20, 0.60, 0.98, 0.98); let _ = cr.fill();
        } else {
            draw_rrect(cr, x + 0.5, y + 3.5, 15.0, 9.0, 3.0);
            cr.set_source_rgba(0.72, 0.78, 0.86, 0.98); let _ = cr.fill();
            cr.new_sub_path();
            if is_mounted { cr.set_source_rgba(0.22, 0.90, 0.52, 0.99); } else { cr.set_source_rgba(0.98, 0.66, 0.20, 0.99); }
            cr.arc(x + 12.6, y + 8.0, 1.7, 0.0, 2.0 * PI); let _ = cr.fill();
        }
        return;
    }
    match label {
        "Home" => {
            cr.new_sub_path(); cr.set_source_rgba(0.20, 0.62, 1.0, 0.99);
            cr.move_to(x + 8.0, y + 0.5); cr.line_to(x + 0.5, y + 7.8); cr.line_to(x + 15.5, y + 7.8); cr.close_path(); let _ = cr.fill();
            draw_rrect(cr, x + 3.0, y + 7.2, 10.0, 7.8, 2.0); cr.set_source_rgba(0.94, 0.97, 1.0, 0.98); let _ = cr.fill();
            draw_rrect(cr, x + 6.5, y + 10.2, 3.0, 4.8, 1.0); cr.set_source_rgba(0.20, 0.56, 0.96, 0.98); let _ = cr.fill();
        }
        "Desktop" => {
            draw_rrect(cr, x + 0.8, y + 1.2, 14.4, 10.2, 2.8); cr.set_source_rgba(0.20, 0.62, 0.98, 0.99); let _ = cr.fill();
            draw_rrect(cr, x + 4.5, y + 12.4, 7.0, 2.2, 1.0); cr.set_source_rgba(0.78, 0.84, 0.92, 0.96); let _ = cr.fill();
        }
        "Downloads" => {
            draw_rrect(cr, x + 6.2, y + 0.8, 3.6, 8.0, 1.5); cr.set_source_rgba(0.20, 0.68, 1.0, 0.99); let _ = cr.fill();
            cr.new_sub_path(); cr.move_to(x + 2.8, y + 7.2); cr.line_to(x + 8.0, y + 12.6); cr.line_to(x + 13.2, y + 7.2); cr.close_path(); let _ = cr.fill();
            draw_rrect(cr, x + 2.0, y + 13.2, 12.0, 2.0, 1.0); cr.set_source_rgba(0.55, 0.82, 1.0, 0.95); let _ = cr.fill();
        }
        "Documents" => draw_win11_file(cr, x + 1.8, y + 0.5, 12.4, 14.8, "", acc),
        "Pictures" => {
            draw_rrect(cr, x + 0.8, y + 1.2, 14.4, 13.0, 3.0); cr.set_source_rgba(0.16, 0.68, 0.94, 0.99); let _ = cr.fill();
            cr.new_sub_path(); cr.arc(x + 11.2, y + 4.8, 1.8, 0.0, 2.0 * PI); cr.set_source_rgba(1.0, 0.90, 0.38, 0.99); let _ = cr.fill();
            cr.new_sub_path(); cr.move_to(x + 1.5, y + 13.5); cr.line_to(x + 6.5, y + 8.0); cr.line_to(x + 11.5, y + 13.5); cr.close_path();
            cr.set_source_rgba(0.10, 0.44, 0.72, 0.95); let _ = cr.fill();
        }
        "Music" => {
            cr.set_source_rgba(0.98, 0.34, 0.58, 0.99);
            cr.new_sub_path(); cr.arc(x + 4.5, y + 12.2, 2.6, 0.0, 2.0 * PI); cr.new_sub_path(); cr.arc(x + 11.5, y + 10.6, 2.6, 0.0, 2.0 * PI); let _ = cr.fill();
            draw_rrect(cr, x + 5.8, y + 2.2, 2.0, 10.0, 1.0); draw_rrect(cr, x + 12.8, y + 0.8, 2.0, 9.8, 1.0); let _ = cr.fill();
        }
        "Videos" => {
            draw_rrect(cr, x + 0.8, y + 1.5, 14.4, 12.5, 3.0); cr.set_source_rgba(0.58, 0.36, 0.98, 0.99); let _ = cr.fill();
            cr.new_sub_path(); cr.set_source_rgba(1.0, 1.0, 1.0, 0.98);
            cr.move_to(x + 6.2, y + 4.6); cr.line_to(x + 11.4, y + 7.8); cr.line_to(x + 6.2, y + 11.0); cr.close_path(); let _ = cr.fill();
        }
        "Recycle Bin" => {
            cr.set_source_rgba(0.80, 0.86, 0.94, 0.96);
            draw_rrect(cr, x + 2.2, y + 2.5, 11.6, 2.2, 1.0); let _ = cr.fill();
            draw_rrect(cr, x + 3.4, y + 5.2, 9.2, 9.2, 2.2); cr.set_source_rgba(0.68, 0.76, 0.88, 0.88); let _ = cr.fill();
        }
        _ => draw_win11_folder(cr, x + 0.8, y + 1.8, 14.4, 12.4, 0),
    }
}
