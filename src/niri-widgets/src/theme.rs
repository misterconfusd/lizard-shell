use std::{env, fs, path::Path};

#[derive(Clone, Copy)]
pub struct WidgetStyle {
    pub scale: f64,
    pub opacity: f64,
    pub radius: f64,
    pub border_w: f64,
    pub border_a: f64,
}

#[derive(Clone)]
pub struct ClockCfg {
    pub extra_flags: u32,
    pub day_font: String,
    pub body_font: String,
    pub bold: bool,
    pub spacing: f64,
    pub show_card: bool,
    pub show_day: bool,
    pub show_bar: bool,
    pub show_date: bool,
    pub show_time: bool,
    pub show_wx: bool,
    pub show_tag: bool,
}

#[derive(Clone)]
pub struct MatugenPalette {
    pub bg_hex: String,
    pub fg_hex: String,
    pub acc_hex: String,
    pub sec_hex: String,
    pub bg_rgb: (f64, f64, f64),
    pub fg_rgb: (f64, f64, f64),
    pub acc_rgb: (f64, f64, f64),
    pub sec_rgb: (f64, f64, f64),
}

pub fn cfg_path() -> String {
    format!("{}/.config/niri/widgets.conf", env::var("HOME").unwrap_or_default())
}

pub fn get_kv(key: &str, def: &str) -> String {
    fs::read_to_string(cfg_path()).unwrap_or_default().lines()
        .find_map(|l| l.split_once('=').filter(|(a, _)| a.trim() == key).map(|(_, b)| b.trim().to_string()))
        .unwrap_or_else(|| def.to_string())
}

pub fn set_kv(key: &str, val: &str) {
    let p = cfg_path();
    if let Some(parent) = Path::new(&p).parent() { let _ = fs::create_dir_all(parent); }
    let mut lines: Vec<String> = fs::read_to_string(&p).unwrap_or_default().lines()
        .filter(|l| !l.trim_start().starts_with(&format!("{}=", key)))
        .map(|s| s.to_string()).collect();
    lines.push(format!("{}={}", key, val));
    let _ = fs::write(&p, lines.join("\n") + "\n");
}

pub fn hex_to_rgb(hex: &str) -> (f64, f64, f64) {
    let h = hex.trim().trim_start_matches('#');
    if h.len() >= 6 {
        let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(30) as f64 / 255.0;
        let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(30) as f64 / 255.0;
        let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(46) as f64 / 255.0;
        return (r, g, b);
    }
    (0.118, 0.118, 0.180)
}

pub fn read_matugen() -> MatugenPalette {
    let home = env::var("HOME").unwrap_or_default();
    let mut bg = "#1e1e2e".to_string();
    let mut fg = "#cdd6f4".to_string();
    let mut acc = "#cba6f7".to_string();
    let mut sec = "#89b4fa".to_string();

    for path in [format!("{}/.config/gtk-4.0/colors.css", home), format!("{}/.config/gtk-3.0/colors.css", home)] {
        if let Ok(raw) = fs::read_to_string(path) {
            for line in raw.lines() {
                let t = line.trim().trim_end_matches(';');
                if let Some(rest) = t.strip_prefix("@define-color ") {
                    let mut parts = rest.split_whitespace();
                    if let (Some(name), Some(val)) = (parts.next(), parts.next()) {
                        if val.starts_with('#') {
                            match name {
                                "surface_container" | "surface" | "window_bg_color" => bg = val.to_string(),
                                "on_surface" | "window_fg_color" => fg = val.to_string(),
                                "primary" | "accent_bg_color" => acc = val.to_string(),
                                "secondary" | "tertiary" => sec = val.to_string(),
                                _ => {}
                            }
                        }
                    }
                }
            }
            break;
        }
    }
    MatugenPalette {
        bg_rgb: hex_to_rgb(&bg),
        fg_rgb: hex_to_rgb(&fg),
        acc_rgb: hex_to_rgb(&acc),
        sec_rgb: hex_to_rgb(&sec),
        bg_hex: bg,
        fg_hex: fg,
        acc_hex: acc,
        sec_hex: sec,
    }
}

pub fn load_style(prefix: &str) -> WidgetStyle {
    let g_op: f64 = get_kv("opacity", "0.86").parse().unwrap_or(0.86);
    let g_rad: f64 = get_kv("radius", "18").parse().unwrap_or(18.0);
    let g_bw: f64 = get_kv("border_w", "1.1").parse().unwrap_or(1.1);
    let g_ba: f64 = get_kv("border_a", "0.30").parse().unwrap_or(0.30);
    WidgetStyle {
        scale: get_kv(&format!("{}_scale", prefix), "1.0").parse().unwrap_or(1.0),
        opacity: get_kv(&format!("{}_op", prefix), &g_op.to_string()).parse().unwrap_or(g_op),
        radius: get_kv(&format!("{}_rad", prefix), &g_rad.to_string()).parse().unwrap_or(g_rad),
        border_w: get_kv(&format!("{}_bw", prefix), &g_bw.to_string()).parse().unwrap_or(g_bw),
        border_a: get_kv(&format!("{}_ba", prefix), &g_ba.to_string()).parse().unwrap_or(g_ba),
    }
}

pub fn load_clock_cfg() -> ClockCfg {
    let mut ef = 0u32;
    if get_kv("media_show_title", "1") == "0" { ef |= 1; }
    if get_kv("media_show_bars", "1") == "0" { ef |= 2; }
    if get_kv("cal_show_events", "1") == "0" { ef |= 4; }
    ClockCfg {
        extra_flags: ef,
        day_font: get_kv("clock_day_font", "Anurati"),
        body_font: get_kv("clock_body_font", "JetBrainsMono Nerd Font"),
        bold: get_kv("clock_weight", "bold") != "normal",
        spacing: get_kv("clock_spacing", "4.0").parse().unwrap_or(4.0f64).clamp(0.0, 16.0),
        show_card: get_kv("clock_card", "0") == "1",
        show_day: get_kv("clock_show_day", "1") != "0",
        show_bar: get_kv("clock_show_bar", "1") != "0",
        show_date: get_kv("clock_show_date", "1") != "0",
        show_time: get_kv("clock_show_time", "1") != "0",
        show_wx: get_kv("clock_show_wx", "1") != "0",
        show_tag: get_kv("clock_show_tag", "1") != "0",
    }
}
