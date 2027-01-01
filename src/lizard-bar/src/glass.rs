use std::{cell::RefCell, fs, path::Path, time::SystemTime};

struct TinyBlurCache {
    key: String,
    w: i32,
    h: i32,
    rgba: Vec<u8>, // BGRA premultiplied tiny blurred wallpaper (~60 KB total!)
}

thread_local! {
    static BLUR_CACHE: RefCell<Option<TinyBlurCache>> = const { RefCell::new(None) };
}

pub fn bar_detect_wallpaper() -> Option<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    for p in [
        format!("{}/.cache/lizard-current-wall", home),
        format!("{}/.config/lizard-desktop/wallpaper.png", home),
    ] {
        if let Ok(t) = fs::read_to_string(&p) {
            let trimmed = t.trim();
            if !trimmed.is_empty() && Path::new(trimmed).exists() {
                return Some(trimmed.to_string());
            }
        } else if Path::new(&p).exists() && p.ends_with(".png") {
            return Some(p);
        }
    }
    if let Ok(entries) = fs::read_dir("/proc") {
        for ent in entries.flatten() {
            if let Ok(raw) = fs::read(ent.path().join("cmdline")) {
                let parts: Vec<String> = raw
                    .split(|&b| b == 0)
                    .filter(|s| !s.is_empty())
                    .map(|s| String::from_utf8_lossy(s).into_owned())
                    .collect();
                if parts.iter().any(|a| a.contains("swaybg") || a.contains("swww")) {
                    for a in &parts {
                        let low = a.to_lowercase();
                        if (low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".jpeg") || low.ends_with(".webp"))
                            && Path::new(a).exists()
                        {
                            return Some(a.clone());
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn bar_wall_stamp() -> String {
    if let Some(p) = bar_detect_wallpaper() {
        let mt = fs::metadata(&p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        return format!("{}:{}", p, mt);
    }
    String::from("fallback-slate")
}

pub fn bar_get_wallpaper(_sw: i32, _sh: i32) -> Option<Vec<u8>> {
    None
}

fn get_tiny_blurred_wall() -> Option<(i32, i32, Vec<u8>)> {
    let path = bar_detect_wallpaper()?;
    let stamp = bar_wall_stamp();
    BLUR_CACHE.with(|cell| {
        if let Some(ref c) = *cell.borrow() {
            if c.key == stamp {
                return Some((c.w, c.h, c.rgba.clone()));
            }
        }
        let pb = gtk4::gdk_pixbuf::Pixbuf::from_file(&path).ok()?;
        // Downscale to tiny 160x90 buffer (~57 KB RAM!) for ultra-fast smooth Gaussian-like blur
        let (tw, th) = (160i32, 90i32);
        let small = pb.scale_simple(tw, th, gtk4::gdk_pixbuf::InterpType::Bilinear)?;
        let n_ch = small.n_channels() as usize;
        let stride = small.rowstride() as usize;
        let pixels = unsafe { small.pixels() };

        let mut buf = vec![0f32; (tw * th * 3) as usize];
        for y in 0..th as usize {
            for x in 0..tw as usize {
                let off = y * stride + x * n_ch;
                let idx = (y * tw as usize + x) * 3;
                buf[idx] = pixels[off] as f32;
                buf[idx + 1] = pixels[off + 1] as f32;
                buf[idx + 2] = pixels[off + 2] as f32;
            }
        }

        // 3-pass separable box blur (radius 6 on 160x90 == ~72px silky Gaussian blur at 1080p!)
        let mut tmp = vec![0f32; buf.len()];
        let r = 4_i32;
        for _ in 0..3 {
            for y in 0..th {
                for x in 0..tw {
                    let (mut sr, mut sg, mut sb, mut cnt) = (0f32, 0f32, 0f32, 0f32);
                    for dx in -r..=r {
                        let nx = (x + dx).clamp(0, tw - 1) as usize;
                        let i = (y as usize * tw as usize + nx) * 3;
                        sr += buf[i]; sg += buf[i + 1]; sb += buf[i + 2]; cnt += 1.0;
                    }
                    let o = (y as usize * tw as usize + x as usize) * 3;
                    tmp[o] = sr / cnt; tmp[o + 1] = sg / cnt; tmp[o + 2] = sb / cnt;
                }
            }
            for y in 0..th {
                for x in 0..tw {
                    let (mut sr, mut sg, mut sb, mut cnt) = (0f32, 0f32, 0f32, 0f32);
                    for dy in -r..=r {
                        let ny = (y + dy).clamp(0, th - 1) as usize;
                        let i = (ny * tw as usize + x as usize) * 3;
                        sr += tmp[i]; sg += tmp[i + 1]; sb += tmp[i + 2]; cnt += 1.0;
                    }
                    let o = (y as usize * tw as usize + x as usize) * 3;
                    buf[o] = sr / cnt; buf[o + 1] = sg / cnt; buf[o + 2] = sb / cnt;
                }
            }
        }

        let mut bgra = vec![0u8; (tw * th * 4) as usize];
        for i in 0..(tw * th) as usize {
            bgra[i * 4] = buf[i * 3 + 2].clamp(0.0, 255.0) as u8;
            bgra[i * 4 + 1] = buf[i * 3 + 1].clamp(0.0, 255.0) as u8;
            bgra[i * 4 + 2] = buf[i * 3].clamp(0.0, 255.0) as u8;
            bgra[i * 4 + 3] = 255;
        }
        *cell.borrow_mut() = Some(TinyBlurCache { key: stamp, w: tw, h: th, rgba: bgra.clone() });
        Some((tw, th, bgra))
    })
}

pub fn render_frosted_surface(sw: i32, sh: i32, bx: i32, by: i32, w: i32, h: i32) -> Option<gtk4::cairo::ImageSurface> {
    if w < 4 || h < 4 { return None; }
    let surf = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, w, h).ok()?;
    let cr = gtk4::cairo::Context::new(&surf).ok()?;
    cr.set_antialias(gtk4::cairo::Antialias::Best);
    let (wf, hf) = (w as f64, h as f64);
    let pi = std::f64::consts::PI;
    let r = ((hf - 1.0) * 0.5).min((wf - 1.0) * 0.5);

    cr.new_sub_path();
    cr.arc(wf - 0.5 - r, 0.5 + r, r, -0.5 * pi, 0.0);
    cr.arc(wf - 0.5 - r, hf - 0.5 - r, r, 0.0, 0.5 * pi);
    cr.arc(0.5 + r, hf - 0.5 - r, r, 0.5 * pi, pi);
    cr.arc(0.5 + r, 0.5 + r, r, pi, 1.5 * pi);
    cr.close_path();

    // 1. Paint silky blurred wallpaper slice behind the bar (zero plastic sheen!)
    if let Some((tw, th, bgra)) = get_tiny_blurred_wall() {
        if let Ok(bsurf) = gtk4::cairo::ImageSurface::create_for_data(
            bgra,
            gtk4::cairo::Format::ARgb32,
            tw,
            th,
            tw * 4,
        ) {
            cr.save().ok();
            cr.clip_preserve();
            let sx = sw.max(1) as f64 / tw as f64;
            let sy = sh.max(1) as f64 / th as f64;
            cr.translate(-(bx as f64), -(by as f64));
            cr.scale(sx, sy);
            let _ = cr.set_source_surface(&bsurf, 0.0, 0.0);
            let _ = cr.paint();
            cr.restore().ok();
        }
    }

    // 2. Uniform matte frosted dark slate tint — clean borderless edge!
    cr.set_source_rgba(15.0 / 255.0, 23.0 / 255.0, 42.0 / 255.0, 0.76);
    let _ = cr.fill();

    drop(cr);
    Some(surf)
}

pub fn render_bar_liquid_glass(_w: Option<&[u8]>, sw: i32, sh: i32, bx: i32, by: i32, w: i32, h: i32, _r: f64) -> Option<gtk4::cairo::ImageSurface> {
    render_frosted_surface(sw, sh, bx, by, w, h)
}
pub fn cc_wall_stamp() -> String { bar_wall_stamp() }
pub fn cc_get_wallpaper(_sw: i32, _sh: i32) -> Option<Vec<u8>> { None }
pub fn render_cc_liquid_glass(_w: Option<&[u8]>, sw: i32, sh: i32, cx: i32, cy: i32, cw: i32, ch: i32, _r: f64) -> Option<gtk4::cairo::ImageSurface> {
    render_frosted_surface(sw, sh, cx, cy, cw, ch)
}
pub fn render_cc_droplet_glass(_w: Option<&[u8]>, sw: i32, sh: i32, cx: i32, cy: i32, cw: i32, ch: i32, _r: f64) -> Option<gtk4::cairo::ImageSurface> {
    render_frosted_surface(sw, sh, cx, cy, cw, ch)
}
