use std::{collections::HashMap, env, fs, path::Path, process::{Command, Stdio}};

#[derive(Clone, Copy)]
struct Rgb(u8, u8, u8);

impl Rgb {
    fn from_hex(h: &str) -> Self {
        let s = h.trim().trim_start_matches('#');
        if s.len() >= 6 {
            let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(203);
            let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(166);
            let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(247);
            return Rgb(r, g, b);
        }
        Rgb(203, 166, 247)
    }
    fn hex(self) -> String { format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2) }
    fn hex_stripped(self) -> String { format!("{:02x}{:02x}{:02x}", self.0, self.1, self.2) }
}

fn rgb_to_hsl(c: Rgb) -> (f32, f32, f32) {
    let (r, g, b) = (c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    if (max - min).abs() < 1e-5 { return (0.0, 0.0, l); }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if (max - r).abs() < 1e-5 { (g - b) / d + if g < b { 6.0 } else { 0.0 } }
            else if (max - g).abs() < 1e-5 { (b - r) / d + 2.0 }
            else { (r - g) / d + 4.0 };
    ((h * 60.0).rem_euclid(360.0), s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> Rgb {
    let h = h.rem_euclid(360.0) / 360.0;
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    if s < 1e-5 {
        let v = (l * 255.0).round() as u8;
        return Rgb(v, v, v);
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let hue2rgb = |mut t: f32| -> f32 {
        if t < 0.0 { t += 1.0; }
        if t > 1.0 { t -= 1.0; }
        if t < 1.0 / 6.0 { return p + (q - p) * 6.0 * t; }
        if t < 0.5 { return q; }
        if t < 2.0 / 3.0 { return p + (q - p) * (2.0 / 3.0 - t) * 6.0; }
        p
    };
    Rgb((hue2rgb(h + 1.0 / 3.0) * 255.0).round() as u8,
        (hue2rgb(h) * 255.0).round() as u8,
        (hue2rgb(h - 1.0 / 3.0) * 255.0).round() as u8)
}

fn extract_seed_from_image(path: &str) -> Rgb {
    let Ok(img) = image::open(path) else { return Rgb(203, 166, 247); };
    let thumb = img.thumbnail(64, 64).to_rgb8();
    let mut buckets: HashMap<u32, (f32, f32, f32, f32)> = HashMap::new();
    for px in thumb.pixels() {
        let c = Rgb(px[0], px[1], px[2]);
        let (h, s, l) = rgb_to_hsl(c);
        if l < 0.08 || l > 0.94 { continue; }
        let bin = ((h / 15.0) as u32) * 4 + ((s * 3.99) as u32);
        let weight = 0.25 + s * 2.5 + (1.0 - (l - 0.52).abs() * 1.6).max(0.0);
        let e = buckets.entry(bin).or_insert((0.0, 0.0, 0.0, 0.0));
        e.0 += px[0] as f32 * weight;
        e.1 += px[1] as f32 * weight;
        e.2 += px[2] as f32 * weight;
        e.3 += weight;
    }
    if let Some((_, (r, g, b, w))) = buckets.into_iter().max_by(|a, b| a.1.3.partial_cmp(&b.1.3).unwrap_or(std::cmp::Ordering::Equal)) {
        if w > 0.0 { return Rgb((r / w).round() as u8, (g / w).round() as u8, (b / w).round() as u8); }
    }
    Rgb(203, 166, 247)
}


fn rel_lum(c: Rgb) -> f32 {
    let ch = |v: u8| -> f32 {
        let x = v as f32 / 255.0;
        if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * ch(c.0) + 0.7152 * ch(c.1) + 0.0722 * ch(c.2)
}

fn contrast_ratio(a: Rgb, b: Rgb) -> f32 {
    let (l1, l2) = (rel_lum(a), rel_lum(b));
    let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn ensure_contrast(fg_h: f32, fg_s: f32, mut fg_l: f32, bg: Rgb, min_ratio: f32, lighter: bool) -> Rgb {
    for _ in 0..24 {
        let cand = hsl_to_rgb(fg_h, fg_s, fg_l);
        if contrast_ratio(cand, bg) >= min_ratio { return cand; }
        fg_l = if lighter { (fg_l + 0.03).min(0.98) } else { (fg_l - 0.03).max(0.03) };
    }
    hsl_to_rgb(fg_h, fg_s, fg_l)
}

fn build_palette(seed: Rgb, dark: bool, scheme: &str) -> HashMap<String, Rgb> {
    let (h, raw_s, _) = rgb_to_hsl(seed);
    let (sat_mult, sec_shift, ter_shift, bg_sat) = match scheme {
        "scheme-vibrant" => (1.18, 28.0, 65.0, 0.22),
        "scheme-expressive" => (1.10, 120.0, 210.0, 0.20),
        "scheme-monochrome" => (0.04, 0.0, 0.0, 0.02),
        "scheme-neutral" => (0.28, 12.0, 30.0, 0.06),
        "scheme-fidelity" | "scheme-content" => (1.0, 18.0, 48.0, 0.16),
        _ => (0.92, 22.0, 58.0, 0.16),
    };
    let s = (raw_s.max(0.32) * sat_mult).clamp(0.02, 0.92);
    let mut m = HashMap::new();
    let mut add = |k: &str, c: Rgb| { m.insert(k.to_string(), c); };

    if dark {
        add("primary", hsl_to_rgb(h, s, 0.78));
        add("on_primary", hsl_to_rgb(h, (s * 0.9).min(0.85), 0.16));
        add("primary_container", hsl_to_rgb(h, (s * 0.72).min(0.75), 0.28));
        add("on_primary_container", hsl_to_rgb(h, s, 0.92));
        add("secondary", hsl_to_rgb(h + sec_shift, s * 0.72, 0.76));
        add("on_secondary", hsl_to_rgb(h + sec_shift, s * 0.70, 0.18));
        add("secondary_container", hsl_to_rgb(h + sec_shift, s * 0.55, 0.26));
        add("on_secondary_container", hsl_to_rgb(h + sec_shift, s * 0.75, 0.90));
        add("secondary_fixed_dim", hsl_to_rgb(h + sec_shift, s * 0.70, 0.74));
        add("tertiary", hsl_to_rgb(h + ter_shift, s * 0.78, 0.76));
        add("on_tertiary", hsl_to_rgb(h + ter_shift, s * 0.75, 0.18));
        add("tertiary_container", hsl_to_rgb(h + ter_shift, s * 0.58, 0.26));
        add("on_tertiary_container", hsl_to_rgb(h + ter_shift, s * 0.75, 0.90));
        add("tertiary_fixed_dim", hsl_to_rgb(h + ter_shift, s * 0.72, 0.74));
        let matte_s: f32 = (bg_sat * 0.30_f32).min(0.08_f32);
        let bg_c = hsl_to_rgb(h, matte_s, 0.025);
        let surf_c = hsl_to_rgb(h, matte_s, 0.055);
        let surf_hi_c = hsl_to_rgb(h, matte_s * 1.1, 0.115);
        let pri_c = ensure_contrast(h, s, 0.74, surf_hi_c, 5.2, true);
        let on_pri_c = ensure_contrast(h, (s * 0.85).min(0.8), 0.12, pri_c, 6.0, false);
        let on_surf_c = ensure_contrast(h, 0.10, 0.93, surf_hi_c, 10.5, true);
        let on_sub_c = ensure_contrast(h, 0.10, 0.74, surf_hi_c, 5.5, true);
        add("primary", pri_c);
        add("on_primary", on_pri_c);
        add("background", bg_c);
        add("on_background", on_surf_c);
        add("surface", surf_c);
        add("surface_container_lowest", Rgb(3, 3, 4));
        add("surface_container_low", hsl_to_rgb(h, matte_s, 0.045));
        add("surface_container", hsl_to_rgb(h, matte_s * 1.05, 0.082));
        add("surface_container_high", surf_hi_c);
        add("surface_container_highest", hsl_to_rgb(h, matte_s * 1.15, 0.155));
        add("surface_variant", hsl_to_rgb(h, matte_s * 1.15, 0.165));
        add("on_surface", on_surf_c);
        add("on_surface_variant", on_sub_c);
        add("outline", ensure_contrast(h, 0.12, 0.52, surf_c, 3.2, true));
        add("outline_variant", hsl_to_rgb(h, 0.14, 0.24));
    } else {
        add("primary", hsl_to_rgb(h, s, 0.42));
        add("on_primary", Rgb(255, 255, 255));
        add("primary_container", hsl_to_rgb(h, s * 0.85, 0.88));
        add("on_primary_container", hsl_to_rgb(h, s, 0.14));
        add("secondary", hsl_to_rgb(h + sec_shift, s * 0.65, 0.44));
        add("on_secondary", Rgb(255, 255, 255));
        add("secondary_container", hsl_to_rgb(h + sec_shift, s * 0.65, 0.88));
        add("on_secondary_container", hsl_to_rgb(h + sec_shift, s * 0.7, 0.15));
        add("secondary_fixed_dim", hsl_to_rgb(h + sec_shift, s * 0.65, 0.72));
        add("tertiary", hsl_to_rgb(h + ter_shift, s * 0.70, 0.42));
        add("on_tertiary", Rgb(255, 255, 255));
        add("tertiary_container", hsl_to_rgb(h + ter_shift, s * 0.70, 0.88));
        add("on_tertiary_container", hsl_to_rgb(h + ter_shift, s * 0.75, 0.15));
        add("tertiary_fixed_dim", hsl_to_rgb(h + ter_shift, s * 0.70, 0.72));
        add("background", hsl_to_rgb(h, bg_sat * 0.5, 0.96));
        add("on_background", hsl_to_rgb(h, 0.15, 0.12));
        add("surface", hsl_to_rgb(h, bg_sat * 0.5, 0.96));
        add("surface_container_lowest", Rgb(255, 255, 255));
        add("surface_container_low", hsl_to_rgb(h, bg_sat * 0.55, 0.94));
        add("surface_container", hsl_to_rgb(h, bg_sat * 0.6, 0.91));
        add("surface_container_high", hsl_to_rgb(h, bg_sat * 0.65, 0.88));
        add("surface_container_highest", hsl_to_rgb(h, bg_sat * 0.7, 0.85));
        add("surface_variant", hsl_to_rgb(h, bg_sat * 0.75, 0.86));
        add("on_surface", hsl_to_rgb(h, 0.16, 0.12));
        add("on_surface_variant", hsl_to_rgb(h, 0.14, 0.32));
        add("outline", hsl_to_rgb(h, 0.16, 0.48));
        add("outline_variant", hsl_to_rgb(h, 0.18, 0.76));
    }
    add("error", Rgb(243, 139, 168));
    add("on_error", Rgb(30, 30, 46));
    add("error_container", Rgb(92, 34, 52));
    add("on_error_container", Rgb(255, 218, 226));
    add("scrim", Rgb(0, 0, 0));
    add("shadow", Rgb(0, 0, 0));
    m
}

fn render_template(tmpl: &str, pal: &HashMap<String, Rgb>) -> String {
    let mut out = String::with_capacity(tmpl.len() + 128);
    let mut rest = tmpl;
    while let Some(start) = rest.find("{{colors.") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 9..];
        if let Some(end) = after.find("}}") {
            let expr = after[..end].trim();
            let parts: Vec<&str> = expr.split('.').collect();
            if parts.len() >= 3 {
                let role = parts[0];
                let fmt = parts[parts.len() - 1];
                let c = pal.get(role).copied().unwrap_or(Rgb(203, 166, 247));
                match fmt {
                    "hex" => out.push_str(&c.hex()),
                    "hex_stripped" => out.push_str(&c.hex_stripped()),
                    "red" => out.push_str(&c.0.to_string()),
                    "green" => out.push_str(&c.1.to_string()),
                    "blue" => out.push_str(&c.2.to_string()),
                    _ => out.push_str(&c.hex()),
                }
            }
            rest = &after[end + 2..];
        } else {
            out.push_str("{{colors.");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn expand_tilde(p: &str, home: &str) -> String {
    if let Some(sub) = p.strip_prefix("~/") { format!("{}/{}", home, sub) } else { p.to_string() }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut mode = "dark".to_string();
    let mut scheme = "scheme-tonal-spot".to_string();
    let mut positional: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-m" | "--mode" if i + 1 < args.len() => { mode = args[i + 1].clone(); i += 2; }
            "-t" | "--type" if i + 1 < args.len() => { scheme = args[i + 1].clone(); i += 2; }
            "--source-color-index" | "-c" | "--contrast" if i + 1 < args.len() => { i += 2; }
            a if a.starts_with('-') => { i += 1; }
            a => { positional.push(a.to_string()); i += 1; }
        }
    }

    let seed = if positional.first().map(|s| s.as_str()) == Some("color") && positional.get(1).map(|s| s.as_str()) == Some("hex") {
        positional.get(2).map(|h| Rgb::from_hex(h)).unwrap_or(Rgb(203, 166, 247))
    } else if positional.first().map(|s| s.as_str()) == Some("image") {
        positional.get(1).map(|p| extract_seed_from_image(p)).unwrap_or(Rgb(203, 166, 247))
    } else if let Some(p) = positional.first() {
        if p.starts_with('#') { Rgb::from_hex(p) } else { extract_seed_from_image(p) }
    } else {
        Rgb(203, 166, 247)
    };

    let home = env::var("HOME").unwrap_or_default();
    let cfg_path = format!("{}/.config/matugen/config.toml", home);
    let Ok(cfg_txt) = fs::read_to_string(&cfg_path) else { return; };

    let mut templates: Vec<(Option<String>, Option<String>, Option<String>)> = Vec::new();
    let mut cur: (Option<String>, Option<String>, Option<String>) = (None, None, None);
    let mut in_tmpl = false;

    for raw in cfg_txt.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        if line.starts_with('[') && line.ends_with(']') {
            if in_tmpl && (cur.0.is_some() || cur.1.is_some() || cur.2.is_some()) {
                templates.push(cur.clone());
            }
            in_tmpl = line.starts_with("[templates.");
            cur = (None, None, None);
            continue;
        }
        if in_tmpl {
            if let Some((k, v)) = line.split_once('=') {
                let key = k.trim();
                let val = v.trim().trim_matches('\'').trim_matches('"').to_string();
                match key {
                    "input_path" => cur.0 = Some(val),
                    "output_path" => cur.1 = Some(val),
                    "post_hook" => cur.2 = Some(val),
                    _ => {}
                }
            }
        }
    }
    if in_tmpl && (cur.0.is_some() || cur.1.is_some() || cur.2.is_some()) {
        templates.push(cur);
    }

    let pal = build_palette(seed, mode != "light", &scheme);
    let mut hooks: Vec<String> = Vec::new();

    for (inp_o, out_o, hook_o) in templates {
        if let (Some(inp_s), Some(out_s)) = (inp_o, out_o) {
            let inp = expand_tilde(&inp_s, &home);
            let out = expand_tilde(&out_s, &home);
            if let Ok(tmpl) = fs::read_to_string(&inp) {
                let rendered = render_template(&tmpl, &pal);
                if let Some(parent) = Path::new(&out).parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::write(&out, rendered);
            }
        }
        if let Some(hk) = hook_o {
            hooks.push(hk);
        }
    }

    // Sync both ~/.config/lizard-shell/colors.css and ~/.config/waybar/colors.css for all Lizard Rust apps
    let ls_tmpl = format!("{}/.config/matugen/templates/lizard-shell-colors.css", home);
    let wb_tmpl = format!("{}/.config/matugen/templates/waybar-colors.css", home);
    let rendered_shell_css = fs::read_to_string(&ls_tmpl)
        .or_else(|_| fs::read_to_string(&wb_tmpl))
        .map(|t| render_template(&t, &pal))
        .unwrap_or_else(|_| format!(
            "@define-color base {bg};\n@define-color bg {bg};\n@define-color surface {s};\n@define-color surface-hi {sh};\n@define-color surface-low {sl};\n@define-color surface-lowest {bg};\n@define-color border {brd};\n@define-color text {fg};\n@define-color subtext {sub};\n@define-color dim {sub};\n@define-color blue {pri};\n@define-color mauve {pri};\n@define-color primary-container {pc};\n@define-color green {ter};\n@define-color yellow {sec};\n@define-color pink {ter};\n@define-color teal {sec};\n@define-color red {err};\n@define-color crust {bg};\n",
            bg = pal["background"].hex(), s = pal["surface"].hex(), sh = pal["surface_container_high"].hex(),
            sl = pal["surface_container_low"].hex(), brd = pal["outline_variant"].hex(),
            fg = pal["on_surface"].hex(), sub = pal["on_surface_variant"].hex(),
            pri = pal["primary"].hex(), pc = pal["primary_container"].hex(),
            sec = pal["secondary"].hex(), ter = pal["tertiary"].hex(), err = pal["error"].hex()
        ));
    let _ = fs::create_dir_all(format!("{}/.config/lizard-shell", home));
    let _ = fs::create_dir_all(format!("{}/.config/waybar", home));
    let _ = fs::write(format!("{}/.config/lizard-shell/colors.css", home), &rendered_shell_css);
    let _ = fs::write(format!("{}/.config/waybar/colors.css", home), &rendered_shell_css);

    // Render GTK4 & GTK3 live CSS so all GTK apps adopt the active palette immediately
    let gtk_tmpl_p = format!("{}/.config/matugen/templates/gtk-dynamic.css", home);
    if let Ok(gt) = fs::read_to_string(&gtk_tmpl_p) {
        let g_css = render_template(&gt, &pal);
        for gdir in ["gtk-4.0", "gtk-3.0"] {
            let dp = format!("{}/.config/{}", home, gdir);
            let _ = fs::create_dir_all(&dp);
            let _ = fs::write(format!("{}/gtk.css", dp), &g_css);
        }
    }

    for hk in hooks {
        let _ = Command::new("bash").args(["-c", &hk]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    let kv_sh = format!("{}/.config/matugen/templates/recolor-kvantum.sh", home);
    if Path::new(&kv_sh).exists() {
        let _ = Command::new("bash").arg(&kv_sh).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    let _ = Command::new("niri").args(["msg", "action", "load-config-file"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}
