use cairo::{Context, LinearGradient};
use std::{collections::HashMap, env, f64::consts::PI, fs};

#[derive(Clone)]
pub struct UiThemeConfig {
    pub opacity: f64,
    pub bg_preset: usize,
    pub folder_colors: HashMap<String, usize>,
}

pub const BG_PRESET_NAMES: [&str; 5] = [
    "Matugen Auto",
    "Win11 Mica Dark",
    "Midnight Slate",
    "Obsidian Black",
    "Warm Espresso",
];

pub const FOLDER_PALETTES: [(&str, (f64, f64, f64), (f64, f64, f64)); 6] = [
    ("Win11 Gold",    (0.82, 0.60, 0.12), (0.99, 0.80, 0.26)),
    ("Ocean Blue",    (0.15, 0.44, 0.84), (0.32, 0.66, 0.99)),
    ("Emerald Green", (0.11, 0.58, 0.38), (0.24, 0.82, 0.56)),
    ("Coral Red",     (0.76, 0.20, 0.24), (0.96, 0.38, 0.42)),
    ("Royal Purple",  (0.46, 0.26, 0.78), (0.66, 0.46, 0.96)),
    ("Rose Pink",     (0.78, 0.28, 0.58), (0.96, 0.48, 0.76)),
];

impl UiThemeConfig {
    pub fn load() -> Self {
        let mut cfg = Self {
            opacity: 0.94,
            bg_preset: 1,
            folder_colors: HashMap::new(),
        };
        let home = env::var("HOME").unwrap_or_default();
        let path = format!("{}/.config/lizard-files.conf", home);
        if let Ok(txt) = fs::read_to_string(&path) {
            for line in txt.lines() {
                if let Some(v) = line.strip_prefix("opacity=") {
                    if let Ok(o) = v.trim().parse::<f64>() {
                        cfg.opacity = o.clamp(0.45, 1.0);
                    }
                } else if let Some(v) = line.strip_prefix("bg_preset=") {
                    if let Ok(p) = v.trim().parse::<usize>() {
                        cfg.bg_preset = p % BG_PRESET_NAMES.len();
                    }
                } else if let Some(v) = line.strip_prefix("folder=") {
                    if let Some((fpath, cidx)) = v.rsplit_once('|') {
                        if let Ok(ci) = cidx.trim().parse::<usize>() {
                            cfg.folder_colors.insert(fpath.to_string(), ci % FOLDER_PALETTES.len());
                        }
                    }
                }
            }
        }
        cfg
    }

    pub fn save(&self) {
        let home = env::var("HOME").unwrap_or_default();
        let path = format!("{}/.config/lizard-files.conf", home);
        let mut out = format!("opacity={:.2}\nbg_preset={}\n", self.opacity, self.bg_preset);
        for (k, v) in &self.folder_colors {
            out.push_str(&format!("folder={}|{}\n", k, v));
        }
        let _ = fs::write(path, out);
    }

    pub fn colors(&self) -> ((f64, f64, f64), (f64, f64, f64), (f64, f64, f64)) {
        let (m_bg, m_fg, m_acc) = read_matugen();
        let bg = match self.bg_preset {
            0 => m_bg,
            1 => (0.125, 0.125, 0.133),
            2 => (0.085, 0.105, 0.155),
            3 => (0.055, 0.058, 0.068),
            _ => (0.145, 0.120, 0.115),
        };
        (bg, m_fg, m_acc)
    }
}

pub fn read_matugen() -> ((f64, f64, f64), (f64, f64, f64), (f64, f64, f64)) {
    let home = env::var("HOME").unwrap_or_default();
    let p = format!("{}/.config/matugen/colors.json", home);
    let mut bg = (0.125, 0.125, 0.133);
    let mut fg = (0.95, 0.96, 0.98);
    let mut acc = (0.38, 0.72, 0.98);

    let parse_hex = |hex: &str| -> Option<(f64, f64, f64)> {
        let h = hex.trim_start_matches('#');
        if h.len() < 6 { return None; }
        let r = u8::from_str_radix(&h[0..2], 16).ok()? as f64 / 255.0;
        let g = u8::from_str_radix(&h[2..4], 16).ok()? as f64 / 255.0;
        let b = u8::from_str_radix(&h[4..6], 16).ok()? as f64 / 255.0;
        Some((r, g, b))
    };

    if let Ok(txt) = fs::read_to_string(&p) {
        let extract = |key: &str| -> Option<(f64, f64, f64)> {
            let needle = format!("\"{}\"", key);
            let idx = txt.find(&needle)?;
            let rest = &txt[idx + needle.len()..];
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
    let r = 8.0;
    let skirt = 5.0;
    cr.new_sub_path();
    cr.move_to(x - skirt, y + h);
    cr.arc_negative(x - skirt, y + h - skirt, skirt, 0.5 * PI, 0.0);
    cr.line_to(x, y + r);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.line_to(x + w - r, y);
    cr.arc(x + w - r, y + r, r, -0.5 * PI, 0.0);
    cr.line_to(x + w, y + h - skirt);
    cr.arc_negative(x + w + skirt, y + h - skirt, skirt, PI, 0.5 * PI);
    cr.close_path();
}

pub fn stroke_tab_rim(cr: &Context, x: f64, y: f64, w: f64, h: f64) {
    let r = 8.0;
    let skirt = 5.0;
    cr.new_sub_path();
    cr.move_to(x - skirt, y + h);
    cr.arc_negative(x - skirt, y + h - skirt, skirt, 0.5 * PI, 0.0);
    cr.line_to(x, y + r);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.line_to(x + w - r, y);
    cr.arc(x + w - r, y + r, r, -0.5 * PI, 0.0);
    cr.line_to(x + w, y + h - skirt);
    cr.arc_negative(x + w + skirt, y + h - skirt, skirt, PI, 0.5 * PI);
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

pub fn draw_win11_folder(cr: &Context, x: f64, y: f64, w: f64, h: f64, color_idx: usize) {
    let (_, back_c, front_c) = FOLDER_PALETTES[color_idx % FOLDER_PALETTES.len()];
    let tab_w = w * 0.44;
    let tab_h = h * 0.22;

    draw_rrect(cr, x, y, tab_w, tab_h + 4.0, (w * 0.08).max(2.0));
    cr.set_source_rgba(back_c.0, back_c.1, back_c.2, 0.98);
    let _ = cr.fill();

    draw_rrect(cr, x, y + tab_h * 0.50, w, h - tab_h * 0.50, (w * 0.11).max(3.0));
    cr.set_source_rgba(back_c.0, back_c.1, back_c.2, 0.98);
    let _ = cr.fill();

    if w >= 24.0 {
        draw_rrect(cr, x + w * 0.09, y + tab_h * 0.82, w * 0.82, h * 0.32, 2.0);
        cr.set_source_rgba(0.97, 0.98, 1.0, 0.92);
        let _ = cr.fill();
    }

    let fy = y + tab_h * 1.12;
    let fh = (h - tab_h * 1.12).max(6.0);
    draw_rrect(cr, x, fy, w, fh, (w * 0.11).max(3.0));
    let grad = LinearGradient::new(x, fy, x + w * 0.35, fy + fh);
    grad.add_color_stop_rgba(0.0, (front_c.0 + 0.11).min(1.0), (front_c.1 + 0.11).min(1.0), (front_c.2 + 0.11).min(1.0), 0.99);
    grad.add_color_stop_rgba(0.55, front_c.0, front_c.1, front_c.2, 0.99);
    grad.add_color_stop_rgba(1.0, front_c.0 * 0.84, front_c.1 * 0.84, front_c.2 * 0.84, 0.99);
    let _ = cr.set_source(&grad);
    let _ = cr.fill();

    cr.new_sub_path();
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.48);
    cr.set_line_width(1.0);
    cr.move_to(x + 2.5, fy + 0.8);
    cr.line_to(x + w - 2.5, fy + 0.8);
    let _ = cr.stroke();
}

pub fn draw_win11_file(cr: &Context, x: f64, y: f64, w: f64, h: f64, ext: &str, acc: (f64, f64, f64)) {
    let fold = (w * 0.28).max(4.5);
    let r = 3.0;

    cr.new_sub_path();
    cr.move_to(x + r, y);
    cr.line_to(x + w - fold, y);
    cr.line_to(x + w, y + fold);
    cr.line_to(x + w, y + h - r);
    cr.arc(x + w - r, y + h - r, r, 0.0, 0.5 * PI);
    cr.line_to(x + r, y + h);
    cr.arc(x + r, y + h - r, r, 0.5 * PI, PI);
    cr.line_to(x, y + r);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();

    let grad = LinearGradient::new(x, y, x, y + h);
    grad.add_color_stop_rgba(0.0, 0.98, 0.99, 1.0, 0.98);
    grad.add_color_stop_rgba(1.0, 0.88, 0.91, 0.96, 0.98);
    let _ = cr.set_source(&grad);
    let _ = cr.fill();

    cr.new_sub_path();
    cr.move_to(x + w - fold, y);
    cr.line_to(x + w - fold, y + fold);
    cr.line_to(x + w, y + fold);
    cr.close_path();
    cr.set_source_rgba(0.70, 0.76, 0.86, 0.96);
    let _ = cr.fill();

    if w >= 22.0 {
        cr.set_source_rgba(0.56, 0.64, 0.76, 0.55);
        cr.rectangle(x + 5.0, y + fold + 4.0, w - 12.0, 1.5);
        cr.rectangle(x + 5.0, y + fold + 8.0, w - 10.0, 1.5);
        let _ = cr.fill();
    }

    if w >= 24.0 && !ext.is_empty() {
        let badge_c = match ext {
            "RS" | "C" | "CPP" | "PY" | "SH" | "JS" | "TS" => (0.16, 0.52, 0.94),
            "PNG" | "JPG" | "JPEG" | "WEBP" | "SVG" => (0.14, 0.68, 0.48),
            "ZIP" | "TAR" | "GZ" | "XZ" | "7Z" => (0.86, 0.48, 0.14),
            "PDF" | "MD" | "TXT" => (0.84, 0.24, 0.30),
            _ => acc,
        };
        let bh = 11.5;
        let by = y + h - bh - 3.5;
        draw_rrect(cr, x + 3.0, by, w - 6.0, bh, 2.5);
        cr.set_source_rgba(badge_c.0, badge_c.1, badge_c.2, 0.98);
        let _ = cr.fill();

        let short_ext: String = ext.chars().take(4).collect::<String>();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.98);
        cr.set_font_size(7.6);
        let ew = cr.text_extents(&short_ext).map(|e| e.x_advance()).unwrap_or(14.0);
        cr.move_to(x + (w - ew) * 0.5, by + 8.8);
        let _ = cr.show_text(&short_ext);
    }
}

pub fn draw_win11_cmd_icon(cr: &Context, idx: usize, x: f64, y: f64, fg: (f64, f64, f64), acc: (f64, f64, f64)) {
    cr.set_line_width(1.4);
    match idx {
        0 => {
            cr.new_sub_path();
            cr.arc(x + 7.5, y + 7.5, 6.5, 0.0, 2.0 * PI);
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.96);
            let _ = cr.fill();
            cr.set_source_rgba(0.08, 0.10, 0.14, 0.98);
            cr.rectangle(x + 6.8, y + 4.0, 1.5, 7.0);
            cr.rectangle(x + 4.0, y + 6.8, 7.0, 1.5);
            let _ = cr.fill();
        }
        1 => {
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90);
            cr.new_sub_path();
cr.arc(x + 4.5, y + 11.0, 2.2, 0.0, 2.0 * PI);
cr.new_sub_path();
cr.arc(x + 10.5, y + 11.0, 2.2, 0.0, 2.0 * PI);
let _ = cr.stroke();
cr.new_sub_path();
cr.move_to(x + 6.0, y + 9.2); cr.line_to(x + 11.0, y + 2.5);
cr.move_to(x + 9.0, y + 9.2); cr.line_to(x + 4.0, y + 2.5);
let _ = cr.stroke();
}
2 => {
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90);
draw_rrect(cr, x + 2.5, y + 2.0, 7.5, 9.0, 1.5);
let _ = cr.stroke();
draw_rrect(cr, x + 5.5, y + 4.5, 7.5, 9.0, 1.5);
let _ = cr.stroke();
}
3 => {
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90);
draw_rrect(cr, x + 3.0, y + 3.0, 9.0, 10.5, 1.5);
let _ = cr.stroke();
draw_rrect(cr, x + 5.5, y + 1.5, 4.0, 2.5, 1.0);
let _ = cr.fill();
}
4 => {
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.92);
draw_rrect(cr, x + 1.5, y + 3.5, 12.0, 8.0, 2.0);
let _ = cr.stroke();
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.95);
cr.rectangle(x + 9.0, y + 2.0, 1.4, 11.0);
let _ = cr.fill();
}
5 => {
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90);
cr.rectangle(x + 2.5, y + 3.5, 10.0, 1.4);
cr.rectangle(x + 5.5, y + 1.8, 4.0, 1.5);
let _ = cr.fill();
draw_rrect(cr, x + 3.5, y + 5.5, 8.0, 8.0, 1.5);
let _ = cr.stroke();
}
6 => {
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90);
draw_rrect(cr, x + 1.5, y + 2.5, 12.0, 10.0, 2.0);
let _ = cr.stroke();
cr.new_sub_path();
cr.move_to(x + 4.0, y + 5.5); cr.line_to(x + 6.5, y + 7.5); cr.line_to(x + 4.0, y + 9.5);
cr.move_to(x + 7.5, y + 9.5); cr.line_to(x + 10.5, y + 9.5);
let _ = cr.stroke();
}
7 => {
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90);
cr.rectangle(x + 2.5, y + 3.0, 4.2, 4.2);
cr.rectangle(x + 8.3, y + 3.0, 4.2, 4.2);
cr.rectangle(x + 2.5, y + 8.5, 4.2, 4.2);
cr.rectangle(x + 8.3, y + 8.5, 4.2, 4.2);
let _ = cr.fill();
}
8 => {
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.90);
draw_rrect(cr, x + 1.5, y + 2.5, 12.0, 10.0, 2.0);
let _ = cr.stroke();
cr.set_source_rgba(acc.0, acc.1, acc.2, 0.92);
cr.rectangle(x + 9.0, y + 3.0, 4.0, 9.0);
let _ = cr.fill();
}
_ => {
let cx = x + 7.5;
let cy = y + 7.5;
cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92);
cr.new_sub_path();
cr.arc(cx, cy, 4.2, 0.0, 2.0 * PI);
let _ = cr.stroke();
cr.new_sub_path();
cr.arc(cx, cy, 1.6, 0.0, 2.0 * PI);
let _ = cr.fill();
for k in 0..8 {
let ang = (k as f64) * PI * 0.25;
cr.new_sub_path();
cr.move_to(cx + ang.cos() * 4.5, cy + ang.sin() * 4.5);
cr.line_to(cx + ang.cos() * 6.3, cy + ang.sin() * 6.3);
let _ = cr.stroke();
}
}
}
}
pub fn draw_win11_place_icon(cr: &Context, label: &str, is_drive: bool, is_usb: bool, is_mounted: bool, x: f64, y: f64, acc: (f64, f64, f64)) {
if is_drive {
if is_usb {
draw_rrect(cr, x + 4.5, y + 1.0, 7.0, 4.0, 1.0);
cr.set_source_rgba(0.80, 0.85, 0.92, 0.96);
let _ = cr.fill();
draw_rrect(cr, x + 3.0, y + 4.5, 10.0, 10.0, 2.2);
let grad = LinearGradient::new(x + 3.0, y + 4.5, x + 13.0, y + 14.5);
grad.add_color_stop_rgba(0.0, 0.28, 0.68, 0.98, 0.98);
grad.add_color_stop_rgba(1.0, 0.14, 0.44, 0.84, 0.98);
let _ = cr.set_source(&grad);
let _ = cr.fill();
} else {
draw_rrect(cr, x + 1.0, y + 3.8, 14.0, 8.2, 2.2);
let grad = LinearGradient::new(x + 1.0, y + 3.8, x + 1.0, y + 12.0);
grad.add_color_stop_rgba(0.0, 0.76, 0.82, 0.90, 0.98);
grad.add_color_stop_rgba(1.0, 0.54, 0.60, 0.70, 0.98);
let _ = cr.set_source(&grad);
let _ = cr.fill();
cr.set_source_rgba(0.18, 0.22, 0.28, 0.95);
cr.rectangle(x + 2.5, y + 8.8, 6.5, 1.5);
let _ = cr.fill();
cr.new_sub_path();
if is_mounted {
cr.set_source_rgba(0.24, 0.88, 0.52, 0.98);
} else {
cr.set_source_rgba(0.96, 0.66, 0.22, 0.98);
}
cr.arc(x + 12.2, y + 7.9, 1.5, 0.0, 2.0 * PI);
let _ = cr.fill();
}
return;
}
match label {
"Home" => {
cr.new_sub_path();
cr.set_source_rgba(0.22, 0.62, 0.98, 0.98);
cr.move_to(x + 8.0, y + 1.0);
cr.line_to(x + 0.8, y + 7.8);
cr.line_to(x + 2.8, y + 9.4);
cr.line_to(x + 8.0, y + 4.4);
cr.line_to(x + 13.2, y + 9.4);
cr.line_to(x + 15.2, y + 7.8);
cr.close_path();
let _ = cr.fill();
cr.set_source_rgba(0.90, 0.95, 1.0, 0.96);
cr.move_to(x + 3.5, y + 8.5);
cr.line_to(x + 8.0, y + 4.4);
cr.line_to(x + 12.5, y + 8.5);
cr.line_to(x + 12.5, y + 14.5);
cr.line_to(x + 3.5, y + 14.5);
cr.close_path();
let _ = cr.fill();
cr.set_source_rgba(0.18, 0.54, 0.92, 0.98);
draw_rrect(cr, x + 6.5, y + 9.5, 3.0, 5.0, 1.0);
let _ = cr.fill();
}
"Desktop" => {
draw_rrect(cr, x + 1.0, y + 1.5, 14.0, 10.0, 2.0);
let grad = LinearGradient::new(x + 1.0, y + 1.5, x + 15.0, y + 11.5);
grad.add_color_stop_rgba(0.0, 0.32, 0.72, 1.0, 0.98);
grad.add_color_stop_rgba(1.0, 0.14, 0.48, 0.88, 0.98);
let _ = cr.set_source(&grad);
let _ = cr.fill();
cr.set_source_rgba(0.76, 0.82, 0.90, 0.95);
cr.rectangle(x + 6.5, y + 11.5, 3.0, 2.0);
cr.rectangle(x + 4.5, y + 13.2, 7.0, 1.6);
let _ = cr.fill();
}
"Downloads" => {
cr.new_sub_path();
cr.set_source_rgba(0.22, 0.66, 0.98, 0.98);
cr.rectangle(x + 6.4, y + 1.0, 3.2, 7.5);
let _ = cr.fill();
cr.move_to(x + 3.2, y + 7.2);
cr.line_to(x + 8.0, y + 12.2);
cr.line_to(x + 12.8, y + 7.2);
cr.close_path();
let _ = cr.fill();
draw_rrect(cr, x + 1.8, y + 13.0, 12.4, 2.2, 1.0);
cr.set_source_rgba(0.68, 0.78, 0.90, 0.95);
let _ = cr.fill();
}
"Documents" => {
draw_win11_file(cr, x + 2.0, y + 0.5, 12.0, 14.5, "", acc);
}
"Pictures" => {
draw_rrect(cr, x + 1.0, y + 1.5, 14.0, 12.5, 2.2);
cr.set_source_rgba(0.18, 0.68, 0.92, 0.98);
let _ = cr.fill();
cr.new_sub_path();
cr.arc(x + 11.2, y + 4.8, 1.6, 0.0, 2.0 * PI);
cr.set_source_rgba(1.0, 0.90, 0.42, 0.98);
let _ = cr.fill();
cr.new_sub_path();
cr.set_source_rgba(0.95, 0.98, 1.0, 0.96);
cr.move_to(x + 2.0, y + 12.5);
cr.line_to(x + 6.2, y + 6.8);
cr.line_to(x + 9.5, y + 10.5);
cr.line_to(x + 11.5, y + 8.2);
cr.line_to(x + 14.0, y + 12.5);
cr.close_path();
let _ = cr.fill();
}
"Music" => {
cr.set_source_rgba(0.96, 0.36, 0.58, 0.98);
cr.new_sub_path();
cr.arc(x + 4.5, y + 12.2, 2.4, 0.0, 2.0 * PI);
cr.new_sub_path();
cr.arc(x + 11.5, y + 10.6, 2.4, 0.0, 2.0 * PI);
let _ = cr.fill();
cr.rectangle(x + 5.9, y + 2.5, 1.8, 9.7);
cr.rectangle(x + 12.9, y + 1.0, 1.8, 9.6);
let _ = cr.fill();
cr.new_sub_path();
cr.move_to(x + 5.9, y + 2.5);
cr.line_to(x + 14.7, y + 1.0);
cr.line_to(x + 14.7, y + 3.6);
cr.line_to(x + 5.9, y + 5.1);
cr.close_path();
let _ = cr.fill();
}
"Videos" => {
draw_rrect(cr, x + 1.0, y + 1.8, 14.0, 12.0, 2.2);
cr.set_source_rgba(0.58, 0.38, 0.96, 0.98);
let _ = cr.fill();
cr.new_sub_path();
cr.set_source_rgba(1.0, 1.0, 1.0, 0.96);
cr.move_to(x + 6.4, y + 4.8);
cr.line_to(x + 11.2, y + 7.8);
cr.line_to(x + 6.4, y + 10.8);
cr.close_path();
let _ = cr.fill();
}
_ => {
cr.set_source_rgba(0.76, 0.82, 0.90, 0.95);
draw_rrect(cr, x + 2.5, y + 2.8, 11.0, 2.0, 0.8);
draw_rrect(cr, x + 5.6, y + 1.2, 4.8, 1.8, 0.8);
let _ = cr.fill();
cr.new_sub_path();
cr.move_to(x + 3.5, y + 5.2);
cr.line_to(x + 12.5, y + 5.2);
cr.line_to(x + 11.4, y + 14.2);
cr.line_to(x + 4.6, y + 14.2);
cr.close_path();
cr.set_source_rgba(0.68, 0.76, 0.86, 0.85);
let _ = cr.fill();
}
}
}
