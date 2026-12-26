use std::{env, fs, path::Path};

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct WidgetStyle { pub scale: f64, pub opacity: f64, pub radius: f64, pub border_w: f64, pub border_a: f64 }

#[derive(Clone)]
#[allow(dead_code)]
pub struct MatugenPalette {
    pub bg_hex: String, pub surf_hex: String, pub brd_hex: String, pub fg_hex: String, pub acc_hex: String, pub sec_hex: String,
    pub bg_rgb: (f64, f64, f64), pub surf_rgb: (f64, f64, f64), pub brd_rgb: (f64, f64, f64), pub fg_rgb: (f64, f64, f64), pub acc_rgb: (f64, f64, f64), pub sec_rgb: (f64, f64, f64),
}

pub fn cfg_path() -> String { format!("{}/.config/niri/widgets.conf", env::var("HOME").unwrap_or_default()) }
pub fn get_kv(k: &str, def: &str) -> String {
    fs::read_to_string(cfg_path()).unwrap_or_default().lines()
        .find_map(|l| l.split_once('=').filter(|(a, _)| a.trim() == k).map(|(_, b)| b.trim().to_string()))
        .unwrap_or_else(|| def.to_string())
}
pub fn set_kv(k: &str, v: &str) {
    let p = cfg_path();
    if let Some(d) = Path::new(&p).parent() { let _ = fs::create_dir_all(d); }
    let mut lines: Vec<String> = fs::read_to_string(&p).unwrap_or_default().lines()
        .filter(|l| !l.trim_start().starts_with(&format!("{}=", k))).map(|s| s.to_string()).collect();
    lines.push(format!("{}={}", k, v));
    let _ = fs::write(&p, lines.join("\n") + "\n");
}
pub fn hex_to_rgb(h: &str) -> (f64, f64, f64) {
    let s = h.trim().trim_start_matches('#');
    if s.len() >= 6 {
        let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(30) as f64 / 255.0;
        let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(30) as f64 / 255.0;
        let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(46) as f64 / 255.0;
        return (r, g, b);
    }
    (0.118, 0.118, 0.180)
}
pub fn read_matugen() -> MatugenPalette {
    let home = env::var("HOME").unwrap_or_default();
    let (mut bg, mut surf, mut brd, mut fg, mut acc, mut sec) = (String::from("#1e1e2e"), String::from("#313244"), String::from("#45475a"), String::from("#cdd6f4"), String::from("#cba6f7"), String::from("#89b4fa"));
    for p in [format!("{}/.config/lizard-shell/colors.css", home), format!("{}/.config/gtk-4.0/gtk.css", home)] {
        if let Ok(raw) = fs::read_to_string(p) {
            for l in raw.lines() {
                if let Some(r) = l.trim().trim_end_matches(';').strip_prefix("@define-color ") {
                    let mut it = r.split_whitespace();
                    if let (Some(n), Some(v)) = (it.next(), it.next()) {
                        if v.starts_with('#') {
                            match n {
                                "base" | "bg" | "window_bg_color" => bg = v.into(),
                                "surface" | "surface-hi" => surf = v.into(),
                                "text" | "on_surface" | "window_fg_color" => fg = v.into(),
                                "border" => brd = v.into(),
                                "mauve" | "primary" | "accent_bg_color" => acc = v.into(),
                                "subtext" | "teal" | "secondary" | "tertiary" => sec = v.into(),
                                _ => {}
                            }
                        }
                    }
                }
            }
            break;
        }
    }
    MatugenPalette { bg_rgb: hex_to_rgb(&bg), surf_rgb: hex_to_rgb(&surf), brd_rgb: hex_to_rgb(&brd), fg_rgb: hex_to_rgb(&fg), acc_rgb: hex_to_rgb(&acc), sec_rgb: hex_to_rgb(&sec), bg_hex: bg, surf_hex: surf, brd_hex: brd, fg_hex: fg, acc_hex: acc, sec_hex: sec }
}
pub fn load_style(pfx: &str) -> WidgetStyle {
    let mut op: f64 = get_kv("opacity", "0.90").parse().unwrap_or(0.90);
    if let Ok(raw) = fs::read_to_string(format!("{}/.config/lizard-shell/opacity.conf", env::var("HOME").unwrap_or_default())) {
        for l in raw.lines() {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == "lizard-widgets" {
                    if let Ok(n) = v.trim().parse::<i32>() { op = (n.clamp(15, 100) as f64) / 100.0; }
                }
            }
        }
    }
    let rad: f64 = get_kv("radius", "18").parse().unwrap_or(18.0);
    let bw: f64 = if pfx == "mond" { 0.0 } else { get_kv("border_w", "2.0").parse().unwrap_or(1.5) };
    let ba: f64 = if pfx == "mond" { 0.0 } else { get_kv("border_a", "1.0").parse().unwrap_or(0.35) };
    WidgetStyle {
        scale: get_kv(&format!("{}_scale", pfx), "1.0").parse().unwrap_or(1.0),
        opacity: get_kv(&format!("{}_op", pfx), &op.to_string()).parse().unwrap_or(op),
        radius: get_kv(&format!("{}_rad", pfx), &rad.to_string()).parse().unwrap_or(rad),
        border_w: get_kv(&format!("{}_bw", pfx), &bw.to_string()).parse().unwrap_or(bw),
        border_a: get_kv(&format!("{}_ba", pfx), &ba.to_string()).parse().unwrap_or(ba),
    }
}

pub fn get_align_x(k: &str) -> f64 {
    let g = get_kv("align", "left");
    let p = get_kv(&format!("{}_align", k), "");
    let v = if p.is_empty() { g } else { p };
    match v.as_str() { "center" => 0.5, "right" => 1.0, _ => 0.0 }
}
