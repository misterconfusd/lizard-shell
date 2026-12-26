use crate::theme::{get_kv, load_style, set_kv};
use gtk4::{gdk_pixbuf::Pixbuf, glib, prelude::*, Application, Box as GtkBox, CssProvider, DrawingArea, Label, Orientation, Overlay, Window};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{cell::{Cell, RefCell}, fs, path::Path, rc::Rc, time::{Duration, SystemTime}};

struct BlurredWall {
    path: String,
    mtime: Option<SystemTime>,
    sw: i32,
    sh: i32,
    rgb: Vec<u8>,
}

thread_local! {
    static WALL_CACHE: RefCell<Option<BlurredWall>> = const { RefCell::new(None) };
}

fn detect_wallpaper_path() -> Option<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    if let Ok(p) = fs::read_to_string(format!("{}/.cache/lizard-current-wall", home)) {
        let t = p.trim().to_string();
        if !t.is_empty() && Path::new(&t).exists() { return Some(t); }
    }
    if let Ok(entries) = fs::read_dir("/proc") {
        for ent in entries.flatten() {
            if let Ok(raw) = fs::read(ent.path().join("cmdline")) {
                let parts: Vec<String> = raw.split(|&b| b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).into_owned()).collect();
                if parts.iter().any(|a| a.contains("swaybg") || a.contains("swww")) {
                    for a in &parts {
                        let low = a.to_lowercase();
                        if (low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".jpeg") || low.ends_with(".webp")) && Path::new(a).exists() {
                            return Some(a.clone());
                        }
                    }
                }
            }
        }
    }
    None
}

fn build_blurred_wallpaper(sw: i32, sh: i32) -> Option<Vec<u8>> {
    let path = detect_wallpaper_path()?;
    let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
    WALL_CACHE.with(|cell| {
        if let Some(ref wc) = *cell.borrow() {
            if wc.path == path && wc.mtime == mtime && wc.sw == sw && wc.sh == sh {
                return Some(wc.rgb.clone());
            }
        }
        let src = Pixbuf::from_file(&path).ok()?;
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

        // Fast 2-pass separable box blur on downscaled 1/2 buffer for silky frosted glass without lag
        let bw = sw.max(1) as usize;
        let bh = sh.max(1) as usize;
        let small = cropped.scale_simple(bw as i32, bh as i32, gtk4::gdk_pixbuf::InterpType::Bilinear)?;
        let s_bytes = unsafe { small.pixels() };
        let s_stride = small.rowstride() as usize;
        let s_ch = small.n_channels() as usize;

        let mut tmp = vec![0u8; bw * bh * 3];
        let mut out = vec![0u8; bw * bh * 3];
        let rad = 0isize;

        // Horizontal blur pass
        for y in 0..bh {
            for x in 0..bw {
                let (mut r, mut g, mut b, mut cnt) = (0u32, 0u32, 0u32, 0u32);
                for dx in -rad..=rad {
                    let sx = (x as isize + dx).clamp(0, bw as isize - 1) as usize;
                    let idx = y * s_stride + sx * s_ch;
                    r += s_bytes[idx] as u32;
                    g += s_bytes[idx + 1] as u32;
                    b += s_bytes[idx + 2] as u32;
                    cnt += 1;
                }
                let o = (y * bw + x) * 3;
                tmp[o] = (r / cnt) as u8;
                tmp[o + 1] = (g / cnt) as u8;
                tmp[o + 2] = (b / cnt) as u8;
            }
        }
        // Vertical blur pass
        for y in 0..bh {
            for x in 0..bw {
                let (mut r, mut g, mut b, mut cnt) = (0u32, 0u32, 0u32, 0u32);
                for dy in -rad..=rad {
                    let sy = (y as isize + dy).clamp(0, bh as isize - 1) as usize;
                    let idx = (sy * bw + x) * 3;
                    r += tmp[idx] as u32;
                    g += tmp[idx + 1] as u32;
                    b += tmp[idx + 2] as u32;
                    cnt += 1;
                }
                let o = (y * bw + x) * 3;
                out[o] = (r / cnt) as u8;
                out[o + 1] = (g / cnt) as u8;
                out[o + 2] = (b / cnt) as u8;
            }
        }

        *cell.borrow_mut() = Some(BlurredWall { path, mtime, sw, sh, rgb: out.clone() });
        Some(out)
    })
}

fn rounded_sdf(px: f64, py: f64, w: f64, h: f64, r: f64) -> (f64, f64, f64) {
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

fn render_liquid_glass_surface(blur_rgb: Option<&[u8]>, sw: i32, sh: i32, card_x: i32, card_y: i32, w: i32, h: i32, rad: f64) -> Option<(gtk4::cairo::ImageSurface, bool)> {
    let mut surf = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, w, h).ok()?;
    let stride = surf.stride() as usize;
    let wf = w as f64;
    let hf = h as f64;
    let r = rad.min(wf * 0.5).min(hf * 0.5).max(2.0);
    let bezel = 28.0_f64.min(wf * 0.34).min(hf * 0.34);
    let bw = sw.max(1) as usize;
    let bh = sh.max(1) as usize;

    let sample_blur = |sx: f64, sy: f64| -> (f64, f64, f64) {
        let Some(buf) = blur_rgb else { return (18.0, 21.0, 30.0); };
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

    let mut luma_sum = 0.0_f64;
    let mut luma_cnt = 0.0_f64;
    for sy in (0..h).step_by(6) {
        for sx in (0..w).step_by(6) {
            let (r, g, b) = sample_blur((card_x + sx) as f64, (card_y + sy) as f64);
            luma_sum += (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
            luma_cnt += 1.0;
        }
    }
    let avg_luma = if luma_cnt > 0.0 { luma_sum / luma_cnt } else { 0.2 };
    let is_bright = avg_luma > 0.36;

    if let Ok(mut data) = surf.data() {
        for y in 0..h {
            let py = y as f64 + 0.5;
            let row_off = (y as usize) * stride;
            let ny_norm = (py - hf * 0.5) / (hf * 0.5).max(1.0);
            for x in 0..w {
                let px = x as f64 + 0.5;
                let (dist, nx, ny) = rounded_sdf(px, py, wf, hf, r);
                let off = row_off + (x as usize) * 4;
                if dist > 0.75 {
                    data[off] = 0; data[off + 1] = 0; data[off + 2] = 0; data[off + 3] = 0;
                    continue;
                }
                let aa = (0.75 - dist).clamp(0.0, 1.0);
                let depth = (-dist).max(0.0);

                // 1. Full-surface spherical convex dome refraction + smooth 28px curved bezel bend
                let nx_norm = (px - wf * 0.5) / (wf * 0.5).max(1.0);
                let r2 = (nx_norm * nx_norm + ny_norm * ny_norm).min(1.6);
                // Convex lens barrel curve across the entire widget body (stronger curvature away from center)
                let dome_warp = 0.06 + 0.08 * r2;
                let dome_x = (px - wf * 0.5) * dome_warp;
                let dome_y = (py - hf * 0.5) * dome_warp;
                let edge_t = ((bezel - depth) / bezel).clamp(0.0, 1.0);
                let smooth_edge = edge_t * edge_t * (3.0 - 2.0 * edge_t);
                let lens = smooth_edge * 11.0;
                let disp = (smooth_edge * smooth_edge) * 1.8;

                let base_sx = card_x as f64 + px - dome_x - nx * lens;
                let base_sy = card_y as f64 + py - dome_y - ny * lens;

                let (rr, _, _) = sample_blur(base_sx - nx * disp, base_sy - ny * disp);
                let (_, gg, _) = sample_blur(base_sx, base_sy);
                let (_, _, bb) = sample_blur(base_sx + nx * disp, base_sy + ny * disp);

                // 2. Balanced dark smoked-glass contrast so inner text is 100% sharp without text-shadow
                let px_luma = (0.28 * rr + 0.44 * gg + 0.28 * bb) / 255.0;
                let smoke = if px_luma > 0.28 {
                    (0.74 - (px_luma - 0.32) * 0.54).clamp(0.42, 0.74)
                } else {
                    0.80
                };
                let rim_t = ((1.8 - depth) / 1.8).clamp(0.0, 1.0);
                let light_dir = (-nx * 0.72 - ny * 0.72).max(0.0);
                let caustic_dir = (nx * 0.6 + ny * 0.8).max(0.0);
                let rim_boost = rim_t * (125.0 * light_dir + 65.0 * caustic_dir + 28.0);

                let fr = (rr * smoke + 5.0 + rim_boost * 1.05).clamp(0.0, 255.0);
                let fg = (gg * smoke + 7.0 + rim_boost * 0.98).clamp(0.0, 255.0);
                let fb = (bb * smoke + 12.0 + rim_boost * 1.08).clamp(0.0, 255.0);

                let alpha = (aa * 228.0).round() as u8;
                let af = (alpha as f64) / 255.0;
                data[off] = (fb * af).round() as u8;
                data[off + 1] = (fg * af).round() as u8;
                data[off + 2] = (fr * af).round() as u8;
                data[off + 3] = alpha;
            }
        }
    }
    Some((surf, is_bright))
}

pub fn make_widget_win(
    app: &Application, key: &str, title: &str, ix: i32, iy: i32, w_est: i32, h_est: i32,
    sw: i32, sh: i32, interactive: bool,
) -> (Window, GtkBox, Rc<dyn Fn()>) {
    let win = Window::builder().application(app).decorated(false).resizable(false).build();
    let cls = format!("nw-w-{}", key);
    win.add_css_class("nw-win");
win.add_css_class(&cls);
win.init_layer_shell();
win.set_layer(Layer::Bottom);
win.set_namespace("lizard-widgets");
win.set_keyboard_mode(if interactive { KeyboardMode::OnDemand } else { KeyboardMode::None });
    win.set_can_focus(interactive);
win.set_anchor(Edge::Left, true);
win.set_anchor(Edge::Top, true);
win.set_margin(Edge::Left, ix);
win.set_margin(Edge::Top, iy);
let prov = CssProvider::new();
if let Some(d) = gtk4::gdk::Display::default() {
gtk4::style_context_add_provider_for_display(&d, &prov, gtk4::STYLE_PROVIDER_PRIORITY_USER);
}
let apply_css = {
let (pr, cl, k) = (prov.clone(), cls.clone(), key.to_string());
move |nx: f64| {
let st = load_style(&k);
let sx = st.scale * (1.0 + nx.abs() * 0.003);
let sy = st.scale * (1.0 - nx.abs() * 0.002);
pr.load_from_data(&format!(
"window.{cl} .nw-card {{ background: transparent; background-color: transparent; background-image: none; border: none; box-shadow: none; padding: 12px 14px; transform: rotate({rot:.2}deg) scale({sx:.3}, {sy:.3}); }}
window.{cl} .nw-inner {{ transform: translate({tx:.2}px, {ty:.2}px) rotate({irot:.2}deg); }}",
cl = cl, rot = nx * 0.55, sx = sx, sy = sy, tx = -nx * 0.75, ty = nx.abs() * 0.25, irot = -nx * 0.22
));
}
};
apply_css(0.0);
let pos = Rc::new(RefCell::new((ix, iy)));
let start = Rc::new(RefCell::new((ix, iy)));
let last_d = Rc::new(Cell::new((0.0f64, 0.0f64)));
let wob_x = Rc::new(Cell::new(0.0f64));
let wob_vx = Rc::new(Cell::new(0.0f64));
let cached_surf: Rc<RefCell<Option<(i32, i32, i32, i32, gtk4::cairo::ImageSurface)>>> = Rc::new(RefCell::new(None));
let overlay = Overlay::new();
let glass_bg = DrawingArea::new();
glass_bg.set_hexpand(true);
glass_bg.set_vexpand(true);
glass_bg.set_can_target(false);
let is_mond = key == "mond";
{
    let (pos_c, k_c, cache_c) = (pos.clone(), key.to_string(), cached_surf.clone());
    glass_bg.set_draw_func(move |_area, cr, full_w, full_h| {
        let pad = 26.0_f64;
        let w = full_w - 52;
        let h = full_h - 52;
        if is_mond || w < 8 || h < 8 { return; }
        let wf = w as f64;
        let hf = h as f64;
        let st = load_style(&k_c);
        let rad = st.radius.min(wf * 0.5).min(hf * 0.5).max(2.0);
        let (wx, wy) = *pos_c.borrow();
        let cx = wx + 26;
        let cy = wy + 26;

        cr.set_antialias(gtk4::cairo::Antialias::Best);

        let draw_rrect = |cr: &gtk4::cairo::Context, x: f64, y: f64, rw: f64, rh: f64, r: f64| {
            let rr = r.min(rw * 0.5).min(rh * 0.5).max(0.0);
            let pi = std::f64::consts::PI;
            cr.new_sub_path();
            cr.arc(x + rw - rr, y + rr, rr, -0.5 * pi, 0.0);
            cr.arc(x + rw - rr, y + rh - rr, rr, 0.0, 0.5 * pi);
            cr.arc(x + rr, y + rh - rr, rr, 0.5 * pi, pi);
            cr.arc(x + rr, y + rr, rr, pi, 1.5 * pi);
            cr.close_path();
        };

        // 1. Smooth 12-ring diffused 3D elevation shadow (floats widgets cleanly above the monitor)
        for step in 0..12 {
            let t = (step as f64) / 11.0;
            let spread = 18.0 * (1.0 - t);
            let dy = 11.0 * (1.0 - t * 0.65);
            let alpha = 0.032 * (0.35 + 0.65 * t);
            cr.save().ok();
            draw_rrect(cr, pad - spread * 0.5, pad + dy - spread * 0.35, wf + spread, hf + spread * 0.85, rad + spread * 0.45);
            cr.set_source_rgba(0.0, 0.0, 0.0, alpha);
            let _ = cr.fill();
            cr.restore().ok();
        }

        // 3. Sub-pixel anti-aliased vector clip for the refracted glass body
        cr.save().ok();
        draw_rrect(cr, pad, pad, wf, hf, rad);
        cr.clip();

        let need_rebuild = match *cache_c.borrow() {
            Some((ox, oy, ow, oh, _)) => ox != cx || oy != cy || ow != w || oh != h,
            None => true,
        };
        if need_rebuild {
            let blur = build_blurred_wallpaper(sw, sh);
            if let Some((s, bright)) = render_liquid_glass_surface(blur.as_deref(), sw, sh, cx, cy, w, h, rad) {
                let _ = bright;
                *cache_c.borrow_mut() = Some((cx, cy, w, h, s));
            }
        }
        if let Some((_, _, _, _, ref s)) = *cache_c.borrow() {
            let _ = cr.set_source_surface(s, pad, pad);
            let _ = cr.paint();
        }

        cr.restore().ok();

        // 4. LuuTinh iOS Liquid Glass directional-lit specular border
        cr.save().ok();
        draw_rrect(cr, pad + 0.5, pad + 0.5, wf - 1.0, hf - 1.0, (rad - 0.5).max(1.0));
        let rim = gtk4::cairo::LinearGradient::new(pad, pad, pad + wf, pad + hf);
        rim.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.88);
        rim.add_color_stop_rgba(0.24, 1.0, 1.0, 1.0, 0.36);
        rim.add_color_stop_rgba(0.52, 1.0, 1.0, 1.0, 0.04);
        rim.add_color_stop_rgba(0.78, 0.85, 0.94, 1.0, 0.14);
        rim.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.42);
        let _ = cr.set_source(&rim);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
        cr.restore().ok();
    });
}
let card = GtkBox::new(Orientation::Vertical, 6);
card.set_margin_top(26);
card.set_margin_bottom(26);
card.set_margin_start(26);
card.set_margin_end(26);
card.add_css_class("nw-card");
let hdr_opt = if !title.is_empty() {
let hdr = Label::new(Some(title));
hdr.add_css_class("nw-hdr"); hdr.set_xalign(0.0);
card.append(&hdr);
Some(hdr)
} else { None };
let inner = GtkBox::new(Orientation::Vertical, 6);
inner.add_css_class("nw-inner");
card.append(&inner);
overlay.set_child(Some(&card));
overlay.add_overlay(&glass_bg);
glass_bg.insert_before(&overlay, Some(&card));
win.set_child(Some(&overlay));
card.set_size_request(w_est, -1);
inner.set_hexpand(true);
    inner.set_vexpand(true);
    inner.set_valign(gtk4::Align::Center);
let apply_align = {
let (inn, ho, k) = (inner.clone(), hdr_opt.clone(), key.to_string());
move || {
let g_al = get_kv("align", "center");
let per = get_kv(&format!("{}_align", k), "");
let val = if per.is_empty() { g_al } else { per };
let (al, xa) = match val.as_str() {
"center" => (gtk4::Align::Center, 0.5f32),
"right"  => (gtk4::Align::End, 1.0f32),
_        => (gtk4::Align::Start, 0.0f32),
};
inn.set_halign(gtk4::Align::Fill);
if let Some(ref h) = ho {
h.set_hexpand(true);
h.set_halign(gtk4::Align::Fill);
h.set_xalign(xa);
}
let mut ch = inn.first_child();
while let Some(w) = ch {
if !w.hexpands() { w.set_halign(al); }
if let Some(lbl) = w.downcast_ref::<Label>() {
lbl.set_halign(gtk4::Align::Fill);
lbl.set_xalign(xa);
}
if let Some(bx) = w.downcast_ref::<Label>() {
bx.set_halign(al);
}
ch = w.next_sibling();
}
}
};
apply_align();
    let refresh_fn: Rc<dyn Fn()> = {
        let (w_c, p_c, ac, aa, gb, cc) = (win.clone(), pos.clone(), apply_css.clone(), apply_align, glass_bg.clone(), cached_surf.clone());
        Rc::new(move || {
            let cur = (w_c.margin(Edge::Left), w_c.margin(Edge::Top));
            *p_c.borrow_mut() = cur;
            *cc.borrow_mut() = None;
            ac(0.0);
            aa();
            gb.queue_draw();
        })
    };
{
let (wx, wvx, ac) = (wob_x.clone(), wob_vx.clone(), apply_css);
glib::timeout_add_local(Duration::from_millis(33), move || {
let x = wx.get(); let v = wvx.get();
let wob_on = get_kv("wobble", "1") != "0";
let mul: f64 = get_kv("wobble_strength", "1.0").parse().unwrap_or(1.0);
if wob_on && mul > 0.05 && (x.abs() > 0.05 || v.abs() > 0.05) {
let nv = (v - 0.26 * x) * 0.68;
let nx = (x + nv).clamp(-6.0, 6.0);
wx.set(nx); wvx.set(nv);
ac(nx * mul);
} else if x != 0.0 || v != 0.0 {
wx.set(0.0); wvx.set(0.0);
ac(0.0);
}
glib::ControlFlow::Continue
});
}
let drag = gtk4::GestureDrag::new(); drag.set_button(1);
{ let (w, p, s, ld) = (win.clone(), pos.clone(), start.clone(), last_d.clone()); drag.connect_drag_begin(move |_, _, _| { let cur_pos = (w.margin(Edge::Left), w.margin(Edge::Top)); *p.borrow_mut() = cur_pos; *s.borrow_mut() = cur_pos; ld.set((0.0, 0.0)); }); }
{
let (w, p, s, ld, wx, wvx, gb) = (win.clone(), pos.clone(), start.clone(), last_d.clone(), wob_x.clone(), wob_vx.clone(), glass_bg.clone());
drag.connect_drag_update(move |_, dx, dy| {
if dx.hypot(dy) < 6.0 { return; }
let (lx, _) = ld.get(); let vx = dx - lx; ld.set((dx, dy));
wx.set((wx.get() + vx * 0.14).clamp(-5.0, 5.0));
wvx.set((wvx.get() + vx * 0.10).clamp(-4.0, 4.0));
let (sx, sy) = *s.borrow();
let nx = (sx + dx.round() as i32).clamp(0, (sw - w_est).max(0));
let ny = (sy + dy.round() as i32).clamp(0, (sh - h_est).max(0));
*p.borrow_mut() = (nx, ny);
w.set_margin(Edge::Left, nx); w.set_margin(Edge::Top, ny);
gb.queue_draw();
});
}
{
let (w, p, k, gb) = (win.clone(), pos.clone(), key.to_string(), glass_bg);
drag.connect_drag_end(move |_, dx, dy| {
    if dx.hypot(dy) < 6.0 {
        return;
    }
    let (mut x, mut y) = *p.borrow();
    let cols = 32.0_f64;
    let rows = 24.0_f64;
    let cw = (sw.max(1) as f64) / cols;
    let ch = (sh.max(1) as f64) / rows;
    let card_x = x + 26;
    let card_y = y + 26;
    let col = ((card_x as f64) / cw).round() as i32;
    let row = ((card_y as f64) / ch).round() as i32;
    let max_col = (((sw - w_est - 12).max(0) as f64) / cw).floor() as i32;
    let max_row = (((sh - h_est - 58).max(0) as f64) / ch).floor() as i32;
    let clamped_col = col.clamp(0, max_col.max(0));
    let clamped_row = row.clamp(0, max_row.max(0));

    if get_kv("snap", "1") != "0" {
        let snapped_x = ((clamped_col as f64) * cw).round() as i32;
        let snapped_y = ((clamped_row as f64) * ch).round() as i32;
        x = (snapped_x - 26).max(0);
        y = (snapped_y - 26).max(0);
    }
    *p.borrow_mut() = (x, y);
    w.set_margin(Edge::Left, x); w.set_margin(Edge::Top, y);
    set_kv(&format!("{}_grid", k), &format!("{},{}", clamped_col, clamped_row));
    set_kv(&format!("{}_pos", k), &format!("{},{}", x, y));
    gb.queue_draw();
});
}
win.add_controller(drag);
(win, inner, refresh_fn)
}
