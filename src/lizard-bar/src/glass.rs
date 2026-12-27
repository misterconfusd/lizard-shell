use std::{cell::RefCell, fs, path::Path, time::SystemTime};

struct BarWallCache {
    path: String,
    mtime: Option<SystemTime>,
    sw: i32,
    sh: i32,
    rgb: Vec<u8>,
}

thread_local! {
    static BAR_WALL_CACHE: RefCell<Option<BarWallCache>> = const { RefCell::new(None) };
}

pub fn bar_detect_wallpaper() -> Option<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    if let Ok(p) = fs::read_to_string(format!("{}/.cache/lizard-current-wall", home)) {
        let t = p.trim().to_string();
        if !t.is_empty() && Path::new(&t).exists() { return Some(t); }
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
    String::new()
}

pub fn bar_get_wallpaper(sw: i32, sh: i32) -> Option<Vec<u8>> {
    let path = bar_detect_wallpaper()?;
    let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
    BAR_WALL_CACHE.with(|cell| {
        if let Some(ref wc) = *cell.borrow() {
            if wc.path == path && wc.mtime == mtime && wc.sw == sw && wc.sh == sh {
                return Some(wc.rgb.clone());
            }
        }
        let src = gtk4::gdk_pixbuf::Pixbuf::from_file(&path).ok()?;
        let iw = src.width() as f64;
        let ih = src.height() as f64;
        let tw = sw.max(1) as f64;
        let th = sh.max(1) as f64;
        let scale = (tw / iw).max(th / ih);
        let nw = (iw * scale).round() as i32;
        let nh = (ih * scale).round() as i32;
        let scaled = src.scale_simple(nw.max(1), nh.max(1), gtk4::gdk_pixbuf::InterpType::Bilinear)?;
        let ox = ((nw - sw) / 2).max(0);
        let oy = ((nh - sh) / 2).max(0);
        let cropped = scaled.new_subpixbuf(ox, oy, sw.min(nw), sh.min(nh));
        let s_bytes = unsafe { cropped.pixels() };
        let s_stride = cropped.rowstride() as usize;
        let s_ch = cropped.n_channels() as usize;
        let bw = sw.max(1) as usize;
        let bh = sh.max(1) as usize;
        let mut out = vec![0u8; bw * bh * 3];
        for y in 0..bh {
            for x in 0..bw {
                let idx = y * s_stride + x * s_ch;
                let o = (y * bw + x) * 3;
                if idx + 2 < s_bytes.len() {
                    out[o] = s_bytes[idx];
                    out[o + 1] = s_bytes[idx + 1];
                    out[o + 2] = s_bytes[idx + 2];
                }
            }
        }
        *cell.borrow_mut() = Some(BarWallCache { path, mtime, sw, sh, rgb: out.clone() });
        Some(out)
    })
}

fn bar_rounded_sdf(px: f64, py: f64, w: f64, h: f64, r: f64) -> (f64, f64, f64) {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let hx = (cx - r).max(0.0);
    let hy = (cy - r).max(0.0);
    let dx = px - cx;
    let dy = py - cy;
    let qx = dx.abs() - hx;
    let qy = dy.abs() - hy;
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    let outside = (ox * ox + oy * oy).sqrt();
    let inside = qx.max(qy).min(0.0);
    let dist = outside + inside - r;
    let nx = if outside > 1e-4 { (ox / outside) * dx.signum() } else if qx > qy { dx.signum() } else { 0.0 };
    let ny = if outside > 1e-4 { (oy / outside) * dy.signum() } else if qy >= qx { dy.signum() } else { 0.0 };
    (dist, nx, ny)
}

pub fn render_bar_liquid_glass(
    wall: Option<&[u8]>, sw: i32, sh: i32, bar_x: i32, bar_y: i32, w: i32, h: i32, rad: f64,
) -> Option<gtk4::cairo::ImageSurface> {
    let mut surf = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, w, h).ok()?;
    let stride = surf.stride() as usize;
    let wf = w as f64;
    let hf = h as f64;
    let r = rad.min(wf * 0.5).min(hf * 0.5).max(2.0);
    let bezel = 20.0_f64.min(hf * 0.50);
    let bw = sw.max(1) as usize;
    let bh = sh.max(1) as usize;

    let sample = |sx: f64, sy: f64| -> (f64, f64, f64) {
        let Some(buf) = wall else { return (18.0, 21.0, 30.0); };
        let fx = sx.clamp(0.0, (bw as f64) - 1.001);
        let fy = sy.clamp(0.0, (bh as f64) - 1.001);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(bw - 1);
        let y1 = (y0 + 1).min(bh - 1);
        let tx = fx - (x0 as f64);
        let ty = fy - (y0 as f64);
        let w00 = (1.0 - tx) * (1.0 - ty);
        let w10 = tx * (1.0 - ty);
        let w01 = (1.0 - tx) * ty;
        let w11 = tx * ty;
        let i00 = (y0 * bw + x0) * 3;
        let i10 = (y0 * bw + x1) * 3;
        let i01 = (y1 * bw + x0) * 3;
        let i11 = (y1 * bw + x1) * 3;
        if i11 + 2 < buf.len() {
            let r = buf[i00] as f64 * w00 + buf[i10] as f64 * w10 + buf[i01] as f64 * w01 + buf[i11] as f64 * w11;
            let gr = buf[i00 + 1] as f64 * w00 + buf[i10 + 1] as f64 * w10 + buf[i01 + 1] as f64 * w01 + buf[i11 + 1] as f64 * w11;
            let b = buf[i00 + 2] as f64 * w00 + buf[i10 + 2] as f64 * w10 + buf[i01 + 2] as f64 * w01 + buf[i11 + 2] as f64 * w11;
            (r, gr, b)
        } else {
            (18.0, 21.0, 30.0)
        }
    };

    if let Ok(mut data) = surf.data() {
        for y in 0..h {
            let py = y as f64 + 0.5;
            let row_off = (y as usize) * stride;
            let ny_norm = (py - hf * 0.5) / (hf * 0.5).max(1.0);
            for x in 0..w {
                let px = x as f64 + 0.5;
                let (dist, nx, ny) = bar_rounded_sdf(px, py, wf, hf, r);
                let off = row_off + (x as usize) * 4;
                if dist > 0.75 {
                    data[off] = 0; data[off + 1] = 0; data[off + 2] = 0; data[off + 3] = 0;
                    continue;
                }
                let aa = (0.75 - dist).clamp(0.0, 1.0);
                let depth = (-dist).max(0.0);

                let nx_norm = (px - wf * 0.5) / (wf * 0.5).max(1.0);
                let r2 = (nx_norm * nx_norm * 0.15 + ny_norm * ny_norm).min(1.2);
                let dome_warp = 0.06 + 0.08 * r2;
                let dome_x = (px - wf * 0.5) * (dome_warp * 0.25);
                let dome_y = (py - hf * 0.5) * dome_warp;
                let edge_t = ((bezel - depth) / bezel).clamp(0.0, 1.0);
                let smooth_edge = edge_t * edge_t * (3.0 - 2.0 * edge_t);
                let lens = smooth_edge * 11.0;
                let disp = (smooth_edge * smooth_edge) * 1.8;

                let base_sx = bar_x as f64 + px - dome_x - nx * lens;
                let base_sy = bar_y as f64 + py - dome_y - ny * lens;

                let (rr, _, _) = sample(base_sx - nx * disp, base_sy - ny * disp);
                let (_, gg, _) = sample(base_sx, base_sy);
                let (_, _, bb) = sample(base_sx + nx * disp, base_sy + ny * disp);

                let px_luma = (0.28 * rr + 0.44 * gg + 0.28 * bb) / 255.0;
                let smoke = if px_luma > 0.32 {
                    (0.74 - (px_luma - 0.32) * 0.54).clamp(0.42, 0.74)
                } else {
                    0.80
                };
                let rim_t = ((1.8 - depth) / 1.8).clamp(0.0, 1.0);
                let light_dir = (-nx * 0.72 - ny * 0.72).max(0.0);
                let caustic_dir = (nx * 0.6 + ny * 0.8).max(0.0);
                let rim_boost = rim_t * (125.0 * light_dir + 65.0 * caustic_dir + 28.0);

                let fr = (rr * smoke + 6.0 + rim_boost * 1.05).clamp(0.0, 255.0);
                let fg = (gg * smoke + 8.0 + rim_boost * 0.98).clamp(0.0, 255.0);
                let fb = (bb * smoke + 14.0 + rim_boost * 1.08).clamp(0.0, 255.0);

                let alpha = (aa * 228.0).round() as u8;
                let af = (alpha as f64) / 255.0;
                data[off] = (fb * af).round() as u8;
                data[off + 1] = (fg * af).round() as u8;
                data[off + 2] = (fr * af).round() as u8;
                data[off + 3] = alpha;
            }
        }
    }
    Some(surf)
}


pub fn render_pill_magnifying_glass(
    wall: Option<&[u8]>, sw: i32, sh: i32, pill_x: i32, pill_y: i32, w: i32, h: i32, rad: f64,
) -> Option<gtk4::cairo::ImageSurface> {
    if w < 6 || h < 6 { return None; }
    let mut surf = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, w, h).ok()?;
    let stride = surf.stride() as usize;
    let wf = w as f64;
    let hf = h as f64;
    let r = rad.min(wf * 0.5).min(hf * 0.5).max(2.0);
    let bezel = 12.0_f64.min(hf * 0.46);
    let bw = sw.max(1) as usize;
    let bh = sh.max(1) as usize;

    let sample = |sx: f64, sy: f64| -> (f64, f64, f64) {
        let Some(buf) = wall else { return (18.0, 21.0, 30.0); };
        let fx = sx.clamp(0.0, (bw as f64) - 1.001);
        let fy = sy.clamp(0.0, (bh as f64) - 1.001);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(bw - 1);
        let y1 = (y0 + 1).min(bh - 1);
        let tx = fx - (x0 as f64);
        let ty = fy - (y0 as f64);
        let w00 = (1.0 - tx) * (1.0 - ty);
        let w10 = tx * (1.0 - ty);
        let w01 = (1.0 - tx) * ty;
        let w11 = tx * ty;
        let i00 = (y0 * bw + x0) * 3;
        let i10 = (y0 * bw + x1) * 3;
        let i01 = (y1 * bw + x0) * 3;
        let i11 = (y1 * bw + x1) * 3;
        if i11 + 2 < buf.len() {
            let r = buf[i00] as f64 * w00 + buf[i10] as f64 * w10 + buf[i01] as f64 * w01 + buf[i11] as f64 * w11;
            let gr = buf[i00 + 1] as f64 * w00 + buf[i10 + 1] as f64 * w10 + buf[i01 + 1] as f64 * w01 + buf[i11 + 1] as f64 * w11;
            let b = buf[i00 + 2] as f64 * w00 + buf[i10 + 2] as f64 * w10 + buf[i01 + 2] as f64 * w01 + buf[i11 + 2] as f64 * w11;
            (r, gr, b)
        } else {
            (18.0, 21.0, 30.0)
        }
    };

    if let Ok(mut data) = surf.data() {
        for y in 0..h {
            let py = y as f64 + 0.5;
            let row_off = (y as usize) * stride;
            let ny_norm = (py - hf * 0.5) / (hf * 0.5).max(1.0);
            for x in 0..w {
                let px = x as f64 + 0.5;
                let (dist, nx, ny) = bar_rounded_sdf(px, py, wf, hf, r);
                let off = row_off + (x as usize) * 4;
                if dist > 0.75 {
                    data[off] = 0; data[off + 1] = 0; data[off + 2] = 0; data[off + 3] = 0;
                    continue;
                }
                let aa = (0.75 - dist).clamp(0.0, 1.0);
                let depth = (-dist).max(0.0);

                let nx_norm = (px - wf * 0.5) / (wf * 0.5).max(1.0);
                let r2 = (nx_norm * nx_norm * 0.25 + ny_norm * ny_norm).min(1.4);
                let mag = 0.14 + 0.12 * r2;
                let zoom_x = (px - wf * 0.5) * mag;
                let zoom_y = (py - hf * 0.5) * mag;

                let edge_t = ((bezel - depth) / bezel).clamp(0.0, 1.0);
                let smooth_edge = edge_t * edge_t * (3.0 - 2.0 * edge_t);
                let lens = smooth_edge * 14.0;
                let disp = (smooth_edge * smooth_edge) * 2.0;

                let base_sx = pill_x as f64 + px - zoom_x - nx * lens;
                let base_sy = pill_y as f64 + py - zoom_y - ny * lens;

                let (rr, _, _) = sample(base_sx - nx * disp, base_sy - ny * disp);
                let (_, gg, _) = sample(base_sx, base_sy);
                let (_, _, bb) = sample(base_sx + nx * disp, base_sy + ny * disp);

                let px_luma = (0.28 * rr + 0.44 * gg + 0.28 * bb) / 255.0;
                let smoke = if px_luma > 0.34 {
                    (0.76 - (px_luma - 0.34) * 0.50).clamp(0.46, 0.76)
                } else {
                    0.82
                };

                let rim_t = ((1.5 - depth) / 1.5).clamp(0.0, 1.0);
                let light_dir = (-nx * 0.72 - ny * 0.72).max(0.0);
                let caustic_dir = (nx * 0.60 + ny * 0.80).max(0.0);
                let rim_boost = rim_t * (92.0 * light_dir + 48.0 * caustic_dir + 18.0);

                let fr = (rr * smoke + 4.0 + rim_boost * 1.06).clamp(0.0, 255.0);
                let fg = (gg * smoke + 6.0 + rim_boost * 0.98).clamp(0.0, 255.0);
                let fb = (bb * smoke + 10.0 + rim_boost * 1.10).clamp(0.0, 255.0);

                let alpha = (aa * 228.0).round() as u8;
                let af = (alpha as f64) / 255.0;
                data[off] = (fb * af).round() as u8;
                data[off + 1] = (fg * af).round() as u8;
                data[off + 2] = (fr * af).round() as u8;
                data[off + 3] = alpha;
            }
        }
    }
    Some(surf)
}
use std::rc::Rc;
use std::{cell::RefCell, fs, path::Path, time::SystemTime};

struct CcWallCache {
    path: String,
    mtime: Option<SystemTime>,
    sw: i32,
    sh: i32,
    rgb: Rc<Vec<u8>>,
}

thread_local! {
    static CC_WALL_CACHE: RefCell<Option<CcWallCache>> = const { RefCell::new(None) };
}

pub fn cc_detect_wallpaper() -> Option<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    if let Ok(p) = fs::read_to_string(format!("{}/.cache/lizard-current-wall", home)) {
        let t = p.trim().to_string();
        if !t.is_empty() && Path::new(&t).exists() { return Some(t); }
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

pub fn cc_wall_stamp() -> String {
    if let Some(p) = cc_detect_wallpaper() {
        let mt = fs::metadata(&p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        return format!("{}:{}", p, mt);
    }
    String::new()
}

pub fn cc_get_wallpaper(sw: i32, sh: i32) -> Option<Rc<Vec<u8>>> {
    let path = cc_detect_wallpaper()?;
    let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
    CC_WALL_CACHE.with(|cell| {
        if let Some(ref wc) = *cell.borrow() {
            if wc.path == path && wc.mtime == mtime && wc.sw == sw && wc.sh == sh {
                return Some(wc.rgb.clone());
            }
        }
        let src = gtk4::gdk_pixbuf::Pixbuf::from_file(&path).ok()?;
        let iw = src.width() as f64;
        let ih = src.height() as f64;
        let tw = sw.max(1) as f64;
        let th = sh.max(1) as f64;
        let scale = (tw / iw).max(th / ih);
        let nw = (iw * scale).round() as i32;
        let nh = (ih * scale).round() as i32;
        let scaled = src.scale_simple(nw.max(1), nh.max(1), gtk4::gdk_pixbuf::InterpType::Bilinear)?;
        let ox = ((nw - sw) / 2).max(0);
        let oy = ((nh - sh) / 2).max(0);
        let cropped = scaled.new_subpixbuf(ox, oy, sw.min(nw), sh.min(nh));
        let s_bytes = unsafe { cropped.pixels() };
        let s_stride = cropped.rowstride() as usize;
        let s_ch = cropped.n_channels() as usize;
        let bw = sw.max(1) as usize;
        let bh = sh.max(1) as usize;
        let mut out = vec![0u8; bw * bh * 3];
        for y in 0..bh {
            for x in 0..bw {
                let idx = y * s_stride + x * s_ch;
                let o = (y * bw + x) * 3;
                if idx + 2 < s_bytes.len() {
                    out[o] = s_bytes[idx];
                    out[o + 1] = s_bytes[idx + 1];
                    out[o + 2] = s_bytes[idx + 2];
                }
            }
        }
        let arc_out = Rc::new(out);
        *cell.borrow_mut() = Some(CcWallCache { path, mtime, sw, sh, rgb: arc_out.clone() });
        Some(arc_out)
    })
}

fn cc_rounded_sdf(px: f64, py: f64, w: f64, h: f64, r: f64) -> (f64, f64, f64) {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let hx = (cx - r).max(0.0);
    let hy = (cy - r).max(0.0);
    let dx = px - cx;
    let dy = py - cy;
    let qx = dx.abs() - hx;
    let qy = dy.abs() - hy;
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    let outside = (ox * ox + oy * oy).sqrt();
    let inside = qx.max(qy).min(0.0);
    let dist = outside + inside - r;
    let nx = if outside > 1e-4 { (ox / outside) * dx.signum() } else if qx > qy { dx.signum() } else { 0.0 };
    let ny = if outside > 1e-4 { (oy / outside) * dy.signum() } else if qy >= qx { dy.signum() } else { 0.0 };
    (dist, nx, ny)
}

pub fn render_cc_liquid_glass(
    wall: Option<&[u8]>, sw: i32, sh: i32, card_x: i32, card_y: i32, w: i32, h: i32, rad: f64,
) -> Option<gtk4::cairo::ImageSurface> {
    if w < 8 || h < 8 { return None; }
    let mut surf = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, w, h).ok()?;
    let stride = surf.stride() as usize;
    let wf = w as f64;
    let hf = h as f64;
    let r = rad.min(wf * 0.5).min(hf * 0.5).max(4.0);
    let bezel = 38.0_f64.min(wf * 0.35).min(hf * 0.35);
    let bw = sw.max(1) as usize;
    let bh = sh.max(1) as usize;

    let sample = |sx: f64, sy: f64| -> (f64, f64, f64) {
        let Some(buf) = wall else { return (18.0, 21.0, 30.0); };
        let fx = sx.clamp(0.0, (bw as f64) - 1.001);
        let fy = sy.clamp(0.0, (bh as f64) - 1.001);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(bw - 1);
        let y1 = (y0 + 1).min(bh - 1);
        let tx = fx - (x0 as f64);
        let ty = fy - (y0 as f64);
        let w00 = (1.0 - tx) * (1.0 - ty);
        let w10 = tx * (1.0 - ty);
        let w01 = (1.0 - tx) * ty;
        let w11 = tx * ty;
        let i00 = (y0 * bw + x0) * 3;
        let i10 = (y0 * bw + x1) * 3;
        let i01 = (y1 * bw + x0) * 3;
        let i11 = (y1 * bw + x1) * 3;
        if i11 + 2 < buf.len() {
            let r = buf[i00] as f64 * w00 + buf[i10] as f64 * w10 + buf[i01] as f64 * w01 + buf[i11] as f64 * w11;
            let gr = buf[i00 + 1] as f64 * w00 + buf[i10 + 1] as f64 * w10 + buf[i01 + 1] as f64 * w01 + buf[i11 + 1] as f64 * w11;
            let b = buf[i00 + 2] as f64 * w00 + buf[i10 + 2] as f64 * w10 + buf[i01 + 2] as f64 * w01 + buf[i11 + 2] as f64 * w11;
            (r, gr, b)
        } else {
            (18.0, 21.0, 30.0)
        }
    };

    if let Ok(mut data) = surf.data() {
        for y in 0..h {
            let py = y as f64 + 0.5;
            let row_off = (y as usize) * stride;
            let ny_norm = (py - hf * 0.5) / (hf * 0.5).max(1.0);
            for x in 0..w {
                let px = x as f64 + 0.5;
                let (dist, nx, ny) = cc_rounded_sdf(px, py, wf, hf, r);
                let off = row_off + (x as usize) * 4;
                if dist > 0.75 {
                    data[off] = 0; data[off + 1] = 0; data[off + 2] = 0; data[off + 3] = 0;
                    continue;
                }
                let aa = (0.75 - dist).clamp(0.0, 1.0);
                let depth = (-dist).max(0.0);

                let nx_norm = (px - wf * 0.5) / (wf * 0.5).max(1.0);
                let r2 = (nx_norm * nx_norm + ny_norm * ny_norm).min(1.5);
                let dome_warp = 0.14 + 0.18 * r2;
                let dome_x = (px - wf * 0.5) * dome_warp;
                let dome_y = (py - hf * 0.5) * dome_warp;
                let edge_t = ((bezel - depth) / bezel).clamp(0.0, 1.0);
                let smooth_edge = edge_t * edge_t * (3.0 - 2.0 * edge_t);
                let lens = smooth_edge * 34.0;
                let disp = (smooth_edge * smooth_edge) * 4.4;

                let base_sx = card_x as f64 + px - dome_x - nx * lens;
                let base_sy = card_y as f64 + py - dome_y - ny * lens;

                let (rr, _, _) = sample(base_sx - nx * disp, base_sy - ny * disp);
                let (_, gg, _) = sample(base_sx, base_sy);
                let (_, _, bb) = sample(base_sx + nx * disp, base_sy + ny * disp);

                let px_luma = (0.28 * rr + 0.44 * gg + 0.28 * bb) / 255.0;
                let smoke = if px_luma > 0.32 {
                    (0.84 - (px_luma - 0.32) * 0.62).clamp(0.42, 0.84)
                } else {
                    0.90
                };
                let rim_t = ((1.8 - depth) / 1.8).clamp(0.0, 1.0);
                let light_dir = (-nx * 0.72 - ny * 0.72).max(0.0);
                let caustic_dir = (nx * 0.6 + ny * 0.8).max(0.0);
                let rim_boost = rim_t * (125.0 * light_dir + 65.0 * caustic_dir + 26.0);

                let fr = (rr * smoke + 2.0 + rim_boost * 1.05).clamp(0.0, 255.0);
                let fg = (gg * smoke + 3.0 + rim_boost * 0.98).clamp(0.0, 255.0);
                let fb = (bb * smoke + 6.0 + rim_boost * 1.08).clamp(0.0, 255.0);

                let alpha = (aa * 232.0).round() as u8;
                let af = (alpha as f64) / 255.0;
                data[off] = (fb * af).round() as u8;
                data[off + 1] = (fg * af).round() as u8;
                data[off + 2] = (fr * af).round() as u8;
                data[off + 3] = alpha;
            }
        }
    }
    Some(surf)
}


pub fn render_cc_droplet_glass(
    wall: Option<&[u8]>, sw: i32, sh: i32, dx: i32, dy: i32, w: i32, h: i32, rad: f64,
) -> Option<gtk4::cairo::ImageSurface> {
    if w < 8 || h < 8 { return None; }
    let mut surf = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, w, h).ok()?;
    let stride = surf.stride() as usize;
    let wf = w as f64;
    let hf = h as f64;
    let r = rad.min(wf * 0.5).min(hf * 0.5).max(4.0);
    let bezel = 14.0_f64.min(wf * 0.45).min(hf * 0.45);
    let bw = sw.max(1) as usize;
    let bh = sh.max(1) as usize;

    let sample = |sx: f64, sy: f64| -> (f64, f64, f64) {
        let Some(buf) = wall else { return (18.0, 21.0, 30.0); };
        let fx = sx.clamp(0.0, (bw as f64) - 1.001);
        let fy = sy.clamp(0.0, (bh as f64) - 1.001);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(bw - 1);
        let y1 = (y0 + 1).min(bh - 1);
        let tx = fx - (x0 as f64);
        let ty = fy - (y0 as f64);
        let w00 = (1.0 - tx) * (1.0 - ty);
        let w10 = tx * (1.0 - ty);
        let w01 = (1.0 - tx) * ty;
        let w11 = tx * ty;
        let i00 = (y0 * bw + x0) * 3;
        let i10 = (y0 * bw + x1) * 3;
        let i01 = (y1 * bw + x0) * 3;
        let i11 = (y1 * bw + x1) * 3;
        if i11 + 2 < buf.len() {
            let r = buf[i00] as f64 * w00 + buf[i10] as f64 * w10 + buf[i01] as f64 * w01 + buf[i11] as f64 * w11;
            let gr = buf[i00 + 1] as f64 * w00 + buf[i10 + 1] as f64 * w10 + buf[i01 + 1] as f64 * w01 + buf[i11 + 1] as f64 * w11;
            let b = buf[i00 + 2] as f64 * w00 + buf[i10 + 2] as f64 * w10 + buf[i01 + 2] as f64 * w01 + buf[i11 + 2] as f64 * w11;
            (r, gr, b)
        } else {
            (18.0, 21.0, 30.0)
        }
    };

    if let Ok(mut data) = surf.data() {
        for y in 0..h {
            let py = y as f64 + 0.5;
            let row_off = (y as usize) * stride;
            let ny_norm = (py - hf * 0.5) / (hf * 0.5).max(1.0);
            for x in 0..w {
                let px = x as f64 + 0.5;
                let (dist, nx, ny) = cc_rounded_sdf(px, py, wf, hf, r);
                let off = row_off + (x as usize) * 4;
                if dist > 0.75 {
                    data[off] = 0; data[off + 1] = 0; data[off + 2] = 0; data[off + 3] = 0;
                    continue;
                }
                let aa = (0.75 - dist).clamp(0.0, 1.0);
                let depth = (-dist).max(0.0);

                // Strong convex magnifying droplet zoom + curved meniscus edge refraction
                let nx_norm = (px - wf * 0.5) / (wf * 0.5).max(1.0);
                let r2 = (nx_norm * nx_norm + ny_norm * ny_norm).min(1.4);
                let mag = 0.48 + 0.28 * r2;
                let zoom_x = (px - wf * 0.5) * mag;
                let zoom_y = (py - hf * 0.5) * mag;

                let edge_t = ((bezel - depth) / bezel).clamp(0.0, 1.0);
                let smooth_edge = edge_t * edge_t * (3.0 - 2.0 * edge_t);
                let lens = smooth_edge * 36.0;
                let disp = (smooth_edge * smooth_edge) * 5.6;

                let base_sx = dx as f64 + 18.0 + px - zoom_x - nx * lens;
                let base_sy = dy as f64 + 12.0 + py - zoom_y - ny * lens;

                let (rr, _, _) = sample(base_sx - nx * disp, base_sy - ny * disp);
                let (_, gg, _) = sample(base_sx, base_sy);
                let (_, _, bb) = sample(base_sx + nx * disp, base_sy + ny * disp);

                let px_luma = (0.28 * rr + 0.44 * gg + 0.28 * bb) / 255.0;
                let _smoke = if px_luma > 0.34 {
                    (0.82 - (px_luma - 0.34) * 0.54).clamp(0.46, 0.82)
                } else {
                    0.88
                };

                // Soft optical specular meniscus catchlight (fades naturally, never a hard wire border)
                let rim_t = ((2.2 - depth) / 2.2).clamp(0.0, 1.0);
                let light_dir = (-nx * 0.72 - ny * 0.72).max(0.0);
                let caustic_dir = (nx * 0.6 + ny * 0.8).max(0.0);
                let rim_boost = rim_t * rim_t * (135.0 * light_dir + 68.0 * caustic_dir);

                let fr = (rr * 0.68 + 6.0 + rim_boost * 1.05).clamp(0.0, 255.0);
                let fg = (gg * 0.68 + 9.0 + rim_boost * 0.98).clamp(0.0, 255.0);
                let fb = (bb * 0.68 + 16.0 + rim_boost * 1.10).clamp(0.0, 255.0);

                let alpha = (aa * 234.0).round() as u8;
                let af = (alpha as f64) / 255.0;
                data[off] = (fb * af).round() as u8;
                data[off + 1] = (fg * af).round() as u8;
                data[off + 2] = (fr * af).round() as u8;
                data[off + 3] = alpha;
            }
        }
    }
    Some(surf)
}
