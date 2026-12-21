use cairo::{Context, Format, ImageSurface, Operator};
use gdk_pixbuf::Pixbuf;
use gtk4::gdk::{Display, Key, ModifierType, RGBA};
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, ColorDialog,
    CssProvider, DrawingArea, Entry, EventControllerKey, GestureClick, GestureDrag, Orientation,
    Scale, ToggleButton,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::RefCell,
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Pen,
    Highlighter,
    Arrow,
    Rect,
    Ellipse,
    Blur,
    Text,
}

#[derive(Clone)]
struct Action {
    tool: Tool,
    color: (f64, f64, f64),
    size: f64,
    points: Vec<(f64, f64)>,
    text: String,
}

#[derive(Clone)]
struct PixelBuf {
    width: i32,
    height: i32,
    stride: usize,
    data: Vec<u8>,
}

fn read_matugen_colors() -> (String, String, String, String, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let p = format!("{}/.config/lizard-shell/colors.css", home);
    let (mut pri, mut bg, mut surf, mut txt, mut brd) = (
        "#cba6f7".to_string(),
        "#1e1e2e".to_string(),
        "#313244".to_string(),
        "#cdd6f4".to_string(),
        "#585b70".to_string(),
    );
    if let Ok(content) = fs::read_to_string(p) {
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 && parts[0] == "@define-color" {
                let val = parts[2].trim_end_matches(';').to_string();
                match parts[1] {
                    "mauve" | "blue" => pri = val,
                    "base" => bg = val,
                    "surface" => surf = val,
                    "text" => txt = val,
                    "border" => brd = val,
                    _ => {}
                }
            }
        }
    }
    (pri, bg, surf, txt, brd)
}

fn hex_to_rgb(hex: &str) -> (f64, f64, f64) {
    let h = hex.trim().trim_start_matches('#');
    if h.len() >= 6 {
        let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(203) as f64 / 255.0;
        let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(166) as f64 / 255.0;
        let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(247) as f64 / 255.0;
        (r, g, b)
    } else {
        (0.8, 0.65, 0.97)
    }
}

fn draw_rounded_rect(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + r, y + r, r, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
    cr.close_path();
}

fn draw_action(cr: &Context, pix: &PixelBuf, act: &Action) {
    if act.points.is_empty() {
        return;
    }
    let (r, g, b) = act.color;
    let (x0, y0) = act.points[0];
    let (x1, y1) = *act.points.last().unwrap();

    cr.save().ok();
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);

    match act.tool {
        Tool::Pen => {
            cr.set_source_rgb(r, g, b);
            cr.set_line_width(act.size);
            cr.move_to(x0, y0);
            for &(px, py) in act.points.iter().skip(1) {
                cr.line_to(px, py);
            }
            if act.points.len() == 1 {
                cr.line_to(x0 + 0.1, y0 + 0.1);
            }
            let _ = cr.stroke();
        }
        Tool::Highlighter => {
            cr.set_operator(Operator::Over);
            cr.set_source_rgba(r, g, b, 0.34);
            cr.set_line_width(act.size * 3.6);
            cr.move_to(x0, y0);
            for &(px, py) in act.points.iter().skip(1) {
                cr.line_to(px, py);
            }
            let _ = cr.stroke();
        }
        Tool::Arrow => {
            let dx = x1 - x0;
            let dy = y1 - y0;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 2.0 {
                cr.restore().ok();
                return;
            }
            let angle = dy.atan2(dx);
            let head_len = (act.size * 4.2 + 12.0).min(dist * 0.65);
            let spread = 0.40_f64;
            let notch_depth = head_len * 0.76;

            let shaft_end_x = x1 - notch_depth * angle.cos();
            let shaft_end_y = y1 - notch_depth * angle.sin();

            cr.set_source_rgba(0.0, 0.0, 0.0, 0.28);
            cr.set_line_width(act.size + 1.5);
            cr.move_to(x0 + 1.5, y0 + 2.0);
            cr.line_to(shaft_end_x + 1.5, shaft_end_y + 2.0);
            let _ = cr.stroke();

            cr.set_source_rgb(r, g, b);
            cr.set_line_width(act.size);
            cr.move_to(x0, y0);
            cr.line_to(shaft_end_x, shaft_end_y);
            let _ = cr.stroke();

            let left_x = x1 - head_len * (angle - spread).cos();
            let left_y = y1 - head_len * (angle - spread).sin();
            let right_x = x1 - head_len * (angle + spread).cos();
            let right_y = y1 - head_len * (angle + spread).sin();

            cr.set_source_rgba(0.0, 0.0, 0.0, 0.28);
            cr.move_to(x1 + 1.5, y1 + 2.0);
            cr.line_to(left_x + 1.5, left_y + 2.0);
            cr.line_to(shaft_end_x + 1.5, shaft_end_y + 2.0);
            cr.line_to(right_x + 1.5, right_y + 2.0);
            cr.close_path();
            let _ = cr.fill();

            cr.set_source_rgb(r, g, b);
            cr.move_to(x1, y1);
            cr.line_to(left_x, left_y);
            cr.line_to(shaft_end_x, shaft_end_y);
            cr.line_to(right_x, right_y);
            cr.close_path();
            let _ = cr.fill();
        }
        Tool::Rect => {
            let rx = x0.min(x1);
            let ry = y0.min(y1);
            let rw = (x1 - x0).abs();
            let rh = (y1 - y0).abs();
            let rad = (act.size * 1.8).min(12.0);

            cr.set_source_rgba(0.0, 0.0, 0.0, 0.25);
            cr.set_line_width(act.size + 1.0);
            draw_rounded_rect(cr, rx + 1.5, ry + 2.0, rw, rh, rad);
            let _ = cr.stroke();

            cr.set_source_rgb(r, g, b);
            cr.set_line_width(act.size);
            draw_rounded_rect(cr, rx, ry, rw, rh, rad);
            let _ = cr.stroke();
        }
        Tool::Ellipse => {
            let cx = (x0 + x1) / 2.0;
            let cy = (y0 + y1) / 2.0;
            let rx = ((x1 - x0).abs() / 2.0).max(1.0);
            let ry = ((y1 - y0).abs() / 2.0).max(1.0);

            cr.save().ok();
            cr.translate(cx + 1.5, cy + 2.0);
            cr.scale(rx, ry);
            cr.arc(0.0, 0.0, 1.0, 0.0, std::f64::consts::TAU);
            cr.restore().ok();
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.25);
            cr.set_line_width(act.size + 1.0);
            let _ = cr.stroke();

            cr.save().ok();
            cr.translate(cx, cy);
            cr.scale(rx, ry);
            cr.arc(0.0, 0.0, 1.0, 0.0, std::f64::consts::TAU);
            cr.restore().ok();
            cr.set_source_rgb(r, g, b);
            cr.set_line_width(act.size);
            let _ = cr.stroke();
        }
        Tool::Blur => {
            let rx = x0.min(x1).max(0.0) as i32;
            let ry = y0.min(y1).max(0.0) as i32;
            let rw = ((x1 - x0).abs() as i32).min(pix.width - rx);
            let rh = ((y1 - y0).abs() as i32).min(pix.height - ry);
            if rw > 2 && rh > 2 {
                let block = (act.size as i32 * 3).max(12);
                let mut by = ry;
                while by < ry + rh {
                    let mut bx = rx;
                    while bx < rx + rw {
                        let bw = block.min(rx + rw - bx);
                        let bh = block.min(ry + rh - by);
                        let (mut sr, mut sg, mut sb, mut count) = (0u64, 0u64, 0u64, 0u64);
                        let step = (block / 4).max(1);
                        let mut sy = by;
                        while sy < by + bh {
                            let mut sx = bx;
                            while sx < bx + bw {
                                let off = (sy as usize) * pix.stride + (sx as usize) * 4;
                                if off + 2 < pix.data.len() {
                                    sb += pix.data[off] as u64;
                                    sg += pix.data[off + 1] as u64;
                                    sr += pix.data[off + 2] as u64;
                                    count += 1;
                                }
                                sx += step;
                            }
                            sy += step;
                        }
                        if count > 0 {
                            cr.set_source_rgb(
                                (sr / count) as f64 / 255.0,
                                (sg / count) as f64 / 255.0,
                                (sb / count) as f64 / 255.0,
                            );
                            cr.rectangle(bx as f64, by as f64, bw as f64, bh as f64);
                            let _ = cr.fill();
                        }
                        bx += block;
                    }
                    by += block;
                }
            }
        }
        Tool::Text => {
            if !act.text.is_empty() {
                cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
                let fsize = (act.size * 4.5).max(18.0);
                cr.set_font_size(fsize);
                if let Ok(ext) = cr.text_extents(&act.text) {
                    let pad_x = 10.0;
                    let pad_y = 6.0;
                    cr.set_source_rgba(0.08, 0.08, 0.12, 0.78);
draw_rounded_rect(
cr,
x0 - pad_x,
y0 - ext.height() - pad_y,
ext.width() + pad_x * 2.0,
ext.height() + pad_y * 2.0,
8.0,
);
let _ = cr.fill();
}
cr.set_source_rgb(r, g, b);
cr.move_to(x0, y0);
let _ = cr.show_text(&act.text);
}
}
}
cr.restore().ok();
}

fn render_full(
    base_surf: &ImageSurface,
    pix: &PixelBuf,
    actions: &[Action],
    active: Option<&Action>,
) -> Option<ImageSurface> {
    let w = base_surf.width();
    let h = base_surf.height();
    let out = ImageSurface::create(Format::ARgb32, w, h).ok()?;
    let cr = Context::new(&out).ok()?;
    let _ = cr.set_source_surface(base_surf, 0.0, 0.0);
    let _ = cr.paint();
    for a in actions {
        draw_action(&cr, pix, a);
    }
    if let Some(cur) = active {
        draw_action(&cr, pix, cur);
    }
    Some(out)
}

fn encode_optimized_png(surf: &ImageSurface) -> Option<Vec<u8>> {
    let tmp = PathBuf::from("/tmp/lizard-shot-opt.png");
    {
        let mut file = fs::File::create(&tmp).ok()?;
        surf.write_to_png(&mut file).ok()?;
    }
    let _ = Command::new("oxipng")
        .args(["-o", "2", "--strip", "safe", "-q"])
        .arg(&tmp)
        .status();
    let bytes = fs::read(&tmp).ok();
    let _ = fs::remove_file(&tmp);
    bytes
}

fn copy_to_clipboard(surf: &ImageSurface) {
    if let Some(buf) = encode_optimized_png(surf) {
        if let Ok(mut child) = Command::new("wl-copy")
            .arg("--type")
            .arg("image/png")
            .stdin(Stdio::piped())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(&buf);
            }
            let _ = child.wait();
        }
    }
}

fn save_to_disk(surf: &ImageSurface) -> Option<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_default();
    let dir = PathBuf::from(format!("{}/Pictures/Screenshots", home));
    let _ = fs::create_dir_all(&dir);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("shot-{}.png", ts));
    let buf = encode_optimized_png(surf)?;
    fs::write(&path, buf).ok()?;
    Some(path)
}

fn capture_full_pixbuf() -> Option<Pixbuf> {
    let full_tmp = PathBuf::from("/tmp/lizard-shot-full.ppm");
    let _ = fs::remove_file(&full_tmp);
    let ok = Command::new("grim").args(["-t", "ppm"]).arg(&full_tmp).status().map(|s| s.success()).unwrap_or(false);
    if !ok || !full_tmp.exists() { return None; }
    let pb = Pixbuf::from_file(&full_tmp).ok();
    let _ = fs::remove_file(&full_tmp);
    pb
}

fn quick_save_pb(pb: &Pixbuf, copy_only: bool) {
    let dir = format!("{}/Pictures/Screenshots", std::env::var("HOME").unwrap_or_default());
    let _ = fs::create_dir_all(&dir);
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let path = format!("{}/Shot_{}.png", dir, ts);
    if pb.savev(&path, "png", &[]).is_ok() {
        if copy_only {
            if let Ok(bytes) = fs::read(&path) {
                if let Ok(mut ch) = Command::new("wl-copy").args(["--type", "image/png"]).stdin(Stdio::piped()).spawn() {
                    if let Some(mut stdin) = ch.stdin.take() { let _ = stdin.write_all(&bytes); }
                    let _ = ch.wait();
                }
            }
            let _ = fs::remove_file(&path);
            let _ = Command::new("notify-send").args(["Screenshot", "Fullscreen copied to clipboard"]).spawn();
        } else {
            let _ = Command::new("notify-send").args(["Screenshot", &format!("Saved to {}", path)]).spawn();
        }
    }
}

fn show_frozen_selector(app: &Application, pb: Pixbuf) {
    let (img_w, img_h) = (pb.width(), pb.height());
    let Some(surf) = ImageSurface::create(Format::ARgb32, img_w, img_h).ok() else { return; };
    if let Ok(cr) = Context::new(&surf) { gtk4::prelude::GdkCairoContextExt::set_source_pixbuf(&cr, &pb, 0.0, 0.0); let _ = cr.paint(); }

    let win = gtk4::Window::builder().application(app).decorated(false).build();
    win.init_layer_shell(); win.set_layer(Layer::Overlay); win.set_namespace("lizard-shot-select");
    win.set_keyboard_mode(KeyboardMode::OnDemand); win.set_exclusive_zone(-1);
    for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] { win.set_anchor(edge, true); }
    win.set_cursor_from_name(Some("crosshair"));

    let (pri, bg, _surf_col, txt, brd) = read_matugen_colors();
    let (pr, pg, pb_c) = hex_to_rgb(&pri);
    let prov = CssProvider::new();
    prov.load_from_data(&format!(
        ".ns-hud {{ background: alpha({bg}, 0.88); border: 1.5px solid alpha({pri}, 0.45); border-radius: 9999px; padding: 5px 10px; box-shadow: 0 6px 24px rgba(0,0,0,0.45); }}
         button.ns-hud-btn {{ min-width: 0; min-height: 28px; background: alpha({pri}, 0.14); background-image: none; color: {txt}; border: 1px solid alpha({brd}, 0.5); border-radius: 9999px; padding: 0 12px; font-weight: 700; font-size: 8.8pt; box-shadow: none; }}
         button.ns-hud-btn:hover {{ background: {pri}; color: {bg}; border-color: {pri}; }}
         .ns-hud-hint {{ color: alpha({txt}, 0.72); font-size: 8.4pt; font-weight: 600; padding: 0 6px; }}",
        bg = bg, pri = pri, txt = txt, brd = brd
    ));
    if let Some(d) = Display::default() { gtk4::style_context_add_provider_for_display(&d, &prov, gtk4::STYLE_PROVIDER_PRIORITY_USER); }

    let ov = gtk4::Overlay::new();
    let area = DrawingArea::new(); area.set_hexpand(true); area.set_vexpand(true);
    let drag_pts: Rc<RefCell<Option<((f64, f64), (f64, f64))>>> = Rc::new(RefCell::new(None));
    {
        let (dp, sf) = (drag_pts.clone(), surf);
        area.set_draw_func(move |_, cr, w, h| {
            let (wf, hf) = (w as f64, h as f64);
            let (sx, sy) = (wf / img_w.max(1) as f64, hf / img_h.max(1) as f64);
            cr.save().ok(); cr.scale(sx, sy); let _ = cr.set_source_surface(&sf, 0.0, 0.0); let _ = cr.paint(); cr.restore().ok();
            cr.set_source_rgba(0.02, 0.02, 0.05, 0.48);
            if let Some(((x0, y0), (x1, y1))) = *dp.borrow() {
                let (rx, ry) = (x0.min(x1).clamp(0.0, wf), y0.min(y1).clamp(0.0, hf));
                let (rw, rh) = ((x1 - x0).abs().min(wf - rx), (y1 - y0).abs().min(hf - ry));
                if rw > 2.0 && rh > 2.0 {
                    cr.rectangle(0.0, 0.0, wf, ry); cr.rectangle(0.0, ry + rh, wf, hf - (ry + rh));
                    cr.rectangle(0.0, ry, rx, rh); cr.rectangle(rx + rw, ry, wf - (rx + rw), rh); let _ = cr.fill();
                    cr.set_source_rgba(pr, pg, pb_c, 0.22); cr.set_line_width(1.0);
                    for g in [1.0 / 3.0, 2.0 / 3.0] {
                        cr.move_to(rx + rw * g, ry); cr.line_to(rx + rw * g, ry + rh);
                        cr.move_to(rx, ry + rh * g); cr.line_to(rx + rw, ry + rh * g);
                    }
                    let _ = cr.stroke();
                    cr.set_source_rgb(pr, pg, pb_c); cr.set_line_width(2.0); cr.rectangle(rx, ry, rw, rh); let _ = cr.stroke();
                    for (cx, cy) in [(rx, ry), (rx + rw, ry), (rx, ry + rh), (rx + rw, ry + rh)] {
                        cr.new_sub_path(); cr.arc(cx, cy, 4.2, 0.0, std::f64::consts::TAU); let _ = cr.fill();
                    }
                    let badge = format!("{} × {}", (rw / sx).round() as i32, (rh / sy).round() as i32);
                    cr.set_font_size(11.5);
                    if let Ok(ext) = cr.text_extents(&badge) {
                        let by = if ry > 30.0 { ry - 26.0 } else { ry + 8.0 };
                        cr.set_source_rgba(0.06, 0.06, 0.10, 0.92); draw_rounded_rect(cr, rx, by, ext.width() + 16.0, 22.0, 11.0); let _ = cr.fill();
                        cr.set_source_rgb(pr, pg, pb_c); cr.move_to(rx + 8.0, by + 15.0); let _ = cr.show_text(&badge);
                    }
                    return;
                }
            }
            cr.rectangle(0.0, 0.0, wf, hf); let _ = cr.fill();
        });
    }
    ov.set_child(Some(&area));

    let hud = GtkBox::new(Orientation::Horizontal, 6);
    hud.add_css_class("ns-hud"); hud.set_halign(Align::Center); hud.set_valign(Align::Start); hud.set_margin_top(16);
    let hint = gtk4::Label::new(Some("Drag Region  •")); hint.add_css_class("ns-hud-hint");
    let b_full = Button::with_label("⛶ Edit Fullscreen"); b_full.add_css_class("ns-hud-btn");
    let b_cp = Button::with_label("📋 Copy Full"); b_cp.add_css_class("ns-hud-btn");
    let b_sv = Button::with_label("💾 Save Full"); b_sv.add_css_class("ns-hud-btn");
    let b_esc = Button::with_label("✕ Esc"); b_esc.add_css_class("ns-hud-btn");
    hud.append(&hint); hud.append(&b_full); hud.append(&b_cp); hud.append(&b_sv); hud.append(&b_esc);
    ov.add_overlay(&hud);

    { let (w, a, p) = (win.clone(), app.clone(), pb.clone()); b_full.connect_clicked(move |_| { w.close(); open_editor(&a, p.clone()); }); }
    { let (w, p) = (win.clone(), pb.clone()); b_cp.connect_clicked(move |_| { w.close(); quick_save_pb(&p, true); }); }
    { let (w, p) = (win.clone(), pb.clone()); b_sv.connect_clicked(move |_| { w.close(); quick_save_pb(&p, false); }); }
    { let w = win.clone(); b_esc.connect_clicked(move |_| w.close()); }

    let drag = GestureDrag::new();
    { let (dp, a) = (drag_pts.clone(), area.clone()); drag.connect_drag_begin(move |_, x, y| { *dp.borrow_mut() = Some(((x, y), (x, y))); a.queue_draw(); }); }
    { let (dp, a) = (drag_pts, area.clone()); drag.connect_drag_update(move |g, dx, dy| { if let Some((x0, y0)) = g.start_point() { *dp.borrow_mut() = Some(((x0, y0), (x0 + dx, y0 + dy))); a.queue_draw(); } }); }
    {
        let (a, w_c, app_c, pb_c) = (area.clone(), win.clone(), app.clone(), pb.clone());
        drag.connect_drag_end(move |g, dx, dy| {
            let mut crop: Option<Pixbuf> = None;
            if let Some((x0, y0)) = g.start_point() {
                let (sx, sy) = (img_w as f64 / a.width().max(1) as f64, img_h as f64 / a.height().max(1) as f64);
                let (rx, ry) = ((x0.min(x0 + dx) * sx).round() as i32, (y0.min(y0 + dy) * sy).round() as i32);
                let (rw, rh) = ((dx.abs() * sx).round() as i32, (dy.abs() * sy).round() as i32);
                if rw > 4 && rh > 4 {
                    let (x, y) = (rx.clamp(0, img_w.saturating_sub(1)), ry.clamp(0, img_h.saturating_sub(1)));
                    let (w, h) = (rw.min(img_w - x), rh.min(img_h - y));
                    if w > 1 && h > 1 { crop = Some(pb_c.new_subpixbuf(x, y, w, h)); }
                }
            }
            w_c.close();
            if let Some(sub) = crop { open_editor(&app_c, sub); }
        });
    }
    area.add_controller(drag);

    let kc = EventControllerKey::new();
    let (w_k, app_k, pb_k) = (win.clone(), app.clone(), pb);
    kc.connect_key_pressed(move |_, k, _, _| {
        if k == Key::Escape { w_k.close(); glib::Propagation::Stop }
        else if k == Key::Return || k == Key::f || k == Key::F { let full = pb_k.clone(); w_k.close(); open_editor(&app_k, full); glib::Propagation::Stop }
        else { glib::Propagation::Proceed }
    });
    win.add_controller(kc);
    win.set_child(Some(&ov));
    win.present();
}

fn pixbuf_to_surface(pb: &Pixbuf) -> Option<(ImageSurface, PixelBuf)> {
    let w = pb.width();
    let h = pb.height();
    let mut surf = ImageSurface::create(Format::ARgb32, w, h).ok()?;
    {
        let cr = Context::new(&surf).ok()?;
        gtk4::prelude::GdkCairoContextExt::set_source_pixbuf(&cr, pb, 0.0, 0.0);
        let _ = cr.paint();
    }
    surf.flush();
    let stride = surf.stride() as usize;
    let data = surf.data().ok()?.to_vec();
    Some((surf, PixelBuf { width: w, height: h, stride, data }))
}

fn open_editor(app: &Application, cropped_pb: Pixbuf) {
    let Some((base_surf, pix_buf)) = pixbuf_to_surface(&cropped_pb) else { return; };
    {
        let (pri, bg, surf_col, txt, brd) = read_matugen_colors();
        let (pr, pg, pb) = hex_to_rgb(&pri);
        let pri_lum = 0.299 * pr + 0.587 * pg + 0.114 * pb;
        let on_pri = if pri_lum > 0.52 { "#11111b" } else { "#ffffff" };
        let css = format!(
            "window.ns-win {{ background-color: {bg}; color: {txt}; }}
             .ns-bar {{ background-color: alpha({surf_col}, 0.92); color: {txt}; border: 1.5px solid alpha({pri}, 0.42); border-radius: 9999px; padding: 6px 14px; box-shadow: 0 6px 24px rgba(0,0,0,0.40); }}
             .ns-tool, .ns-btn {{ background-image: none; min-height: 30px; min-width: 0; border-radius: 9999px; padding: 0 12px; margin: 0; font-weight: 600; font-size: 9pt; box-shadow: none; outline: none; }}
             .ns-tool label, .ns-btn label {{ padding: 0; margin: 0; }}
             .ns-tool {{ background-color: transparent; color: {txt}; border: 1px solid transparent; }}
             .ns-tool:hover {{ background-color: alpha({txt}, 0.10); }}
             .ns-tool:checked {{ background-color: {pri}; color: {on_pri}; font-weight: bold; }}
             .ns-btn {{ background-color: alpha({txt}, 0.10); color: {txt}; border: none; }}
             .ns-btn:hover {{ background-color: alpha({txt}, 0.18); }}
             .ns-btn.primary {{ background-color: {pri}; color: {on_pri}; font-weight: bold; }}
             button.ns-swatch {{ background-image: none; min-width: 24px; min-height: 24px; border-radius: 9999px; border: 2px solid {brd}; padding: 0; margin: 0 2px; box-shadow: none; }}
             colordialogbutton, colordialogbutton > button, colordialogbutton colorswatch, colordialogbutton colorswatch > overlay {{ min-width: 24px; min-height: 24px; border-radius: 9999px; padding: 0; margin: 0 2px; border: none; }}
             .ns-entry {{ background-color: {bg}; color: {txt}; border: 2px solid {pri}; border-radius: 10px; padding: 5px 12px; }}"
        );
        let prov = CssProvider::new();
        prov.load_from_data(&css);
        if let Some(d) = Display::default() {
            gtk4::style_context_add_provider_for_display(&d, &prov, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }

        let img_w = base_surf.width() as f64;
        let img_h = base_surf.height() as f64;
        let win_w = (img_w as i32 + 48).clamp(860, 1840);
        let win_h = (img_h as i32 + 110).clamp(480, 1000);

        let win = ApplicationWindow::builder()
            .application(app)
            .title("Niri Shot")
            .default_width(win_w)
            .default_height(win_h)
            .build();
        win.add_css_class("ns-win");

        let root = GtkBox::new(Orientation::Vertical, 10);
        root.set_margin_top(12);
        root.set_margin_bottom(12);
        root.set_margin_start(14);
        root.set_margin_end(14);

        let toolbar = GtkBox::new(Orientation::Horizontal, 6);
        toolbar.add_css_class("ns-bar");
        toolbar.set_halign(Align::Center);

        let cur_tool = Rc::new(RefCell::new(Tool::Arrow));
        let cur_color = Rc::new(RefCell::new(hex_to_rgb("#f38ba8")));
        let cur_size = Rc::new(RefCell::new(4.0_f64));
        let actions: Rc<RefCell<Vec<Action>>> = Rc::new(RefCell::new(Vec::new()));
        let redo_stack: Rc<RefCell<Vec<Action>>> = Rc::new(RefCell::new(Vec::new()));
        let active_act: Rc<RefCell<Option<Action>>> = Rc::new(RefCell::new(None));
        let text_pos: Rc<RefCell<Option<(f64, f64)>>> = Rc::new(RefCell::new(None));

        let tools = [
            ("Pen", Tool::Pen),
            ("Highlight", Tool::Highlighter),
            ("Arrow", Tool::Arrow),
            ("Box", Tool::Rect),
            ("Circle", Tool::Ellipse),
            ("Blur", Tool::Blur),
            ("Text", Tool::Text),
        ];

        let mut group_anchor: Option<ToggleButton> = None;
        for (label, t) in tools {
            let tb = ToggleButton::with_label(label);
            tb.add_css_class("ns-tool");
            if let Some(ref anchor) = group_anchor {
                tb.set_group(Some(anchor));
            } else {
                group_anchor = Some(tb.clone());
            }
            if t == Tool::Arrow {
                tb.set_active(true);
            }
            let ct = cur_tool.clone();
            tb.connect_toggled(move |b| {
                if b.is_active() {
                    *ct.borrow_mut() = t;
                }
            });
            toolbar.append(&tb);
        }

        let cb = Button::with_label("+");
        cb.add_css_class("ns-swatch"); cb.add_css_class("sw-custom");
        cb.set_valign(Align::Center); cb.set_halign(Align::Center); cb.set_size_request(24, 24);
        cb.set_tooltip_text(Some("Custom Color"));
        let p_cb = CssProvider::new();
        p_cb.load_from_data("button.ns-swatch.sw-custom { background-image: none; background-color: #f38ba8; color: #11111b; font-weight: 900; font-size: 10pt; }");
        if let Some(d) = Display::default() { gtk4::style_context_add_provider_for_display(&d, &p_cb, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION); }

        for hex in ["#f38ba8", "#fab387", "#a6e3a1", "#89b4fa", &pri] {
            let sw = Button::new();
            let cls = format!("sw-{}", hex.trim_start_matches('#'));
            sw.add_css_class("ns-swatch"); sw.set_valign(Align::Center); sw.set_halign(Align::Center); sw.set_size_request(24, 24);
            sw.add_css_class(&cls);
            let p_sw = CssProvider::new();
            p_sw.load_from_data(&format!("button.ns-swatch.{} {{ background-image: none; background-color: {}; }}", cls, hex));
            if let Some(d) = Display::default() { gtk4::style_context_add_provider_for_display(&d, &p_sw, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION); }
            let (cc, pc, hx) = (cur_color.clone(), p_cb.clone(), hex.to_string());
            let rgb = hex_to_rgb(hex);
            sw.connect_clicked(move |_| {
                *cc.borrow_mut() = rgb;
                pc.load_from_data(&format!("button.ns-swatch.sw-custom {{ background-image: none; background-color: {}; color: #11111b; font-weight: 900; font-size: 10pt; }}", hx));
            });
            toolbar.append(&sw);
        }
        {
            let (cc, pc, w_ref) = (cur_color.clone(), p_cb, win.clone());
            cb.connect_clicked(move |_| {
                let cd = ColorDialog::new();
                let (c2, p2) = (cc.clone(), pc.clone());
                cd.choose_rgba(Some(&w_ref), None, gtk4::gio::Cancellable::NONE, move |res| {
                    if let Ok(c) = res {
                        *c2.borrow_mut() = (c.red() as f64, c.green() as f64, c.blue() as f64);
                        let hx = format!("#{:02x}{:02x}{:02x}", (c.red() * 255.0) as u8, (c.green() * 255.0) as u8, (c.blue() * 255.0) as u8);
                        p2.load_from_data(&format!("button.ns-swatch.sw-custom {{ background-image: none; background-color: {}; color: #11111b; font-weight: 900; font-size: 10pt; }}", hx));
                    }
                });
            });
        }
        toolbar.append(&cb);

        let size_scale = Scale::with_range(Orientation::Horizontal, 2.0, 14.0, 1.0);
        size_scale.set_value(4.0);
        size_scale.set_size_request(74, -1);
        let cs = cur_size.clone();
        size_scale.connect_value_changed(move |s| {
            *cs.borrow_mut() = s.value();
        });
        toolbar.append(&size_scale);

        let canvas = DrawingArea::new();
        canvas.set_hexpand(true);
        canvas.set_vexpand(true);

        let undo_btn = Button::with_label("Undo");
        undo_btn.add_css_class("ns-btn");
        {
            let (acts, redos, cv) = (actions.clone(), redo_stack.clone(), canvas.clone());
            undo_btn.connect_clicked(move |_| {
                if let Some(last) = acts.borrow_mut().pop() {
                    redos.borrow_mut().push(last);
                    cv.queue_draw();
                }
            });
        }

        let copy_btn = Button::with_label("Copy");
        copy_btn.add_css_class("ns-btn");
        copy_btn.add_css_class("primary");
        {
            let (bs, px, acts, w_c) = (base_surf.clone(), pix_buf.clone(), actions.clone(), win.clone());
            copy_btn.connect_clicked(move |_| {
                if let Some(rendered) = render_full(&bs, &px, &acts.borrow(), None) {
copy_to_clipboard(&rendered);
}
w_c.close();
});
}
let save_btn = Button::with_label("Save");
save_btn.add_css_class("ns-btn");
{
let (bs, px, acts, w_c) = (base_surf.clone(), pix_buf.clone(), actions.clone(), win.clone());
save_btn.connect_clicked(move |_| {
if let Some(rendered) = render_full(&bs, &px, &acts.borrow(), None) {
let _ = save_to_disk(&rendered);
copy_to_clipboard(&rendered);
}
w_c.close();
});
}
toolbar.append(&undo_btn);
toolbar.append(&copy_btn);
toolbar.append(&save_btn);
root.append(&toolbar);
let text_bar = GtkBox::new(Orientation::Horizontal, 8);
text_bar.set_halign(Align::Center);
text_bar.set_visible(false);
let text_entry = Entry::new();
text_entry.add_css_class("ns-entry");
text_entry.set_placeholder_text(Some("Type annotation and press Enter..."));
text_entry.set_width_chars(30);
text_bar.append(&text_entry);
root.append(&text_bar);
{
let (te, tb, tp, acts, redos, cc, cs, cv) = (
text_entry.clone(),
text_bar.clone(),
text_pos.clone(),
actions.clone(),
redo_stack.clone(),
cur_color.clone(),
cur_size.clone(),
canvas.clone(),
);
te.connect_activate(move |e| {
let txt_val = e.text().to_string();
if let Some(pt) = *tp.borrow() {
if !txt_val.trim().is_empty() {
acts.borrow_mut().push(Action {
tool: Tool::Text,
color: *cc.borrow(),
size: *cs.borrow(),
points: vec![pt],
text: txt_val,
});
redos.borrow_mut().clear();
cv.queue_draw();
}
}
e.set_text("");
tb.set_visible(false);
});
}
let to_img_coords = move |cw: f64, ch: f64, wx: f64, wy: f64| -> (f64, f64) {
let scale = (cw / img_w).min(ch / img_h).min(1.0);
let ox = (cw - img_w * scale) / 2.0;
let oy = (ch - img_h * scale) / 2.0;
(((wx - ox) / scale).clamp(0.0, img_w), ((wy - oy) / scale).clamp(0.0, img_h))
};
{
let (bs, px, acts, act_cur) = (base_surf.clone(), pix_buf.clone(), actions.clone(), active_act.clone());
canvas.set_draw_func(move |_, cr, cw, ch| {
let cw = cw as f64;
let ch = ch as f64;
let scale = (cw / img_w).min(ch / img_h).min(1.0);
let ox = (cw - img_w * scale) / 2.0;
let oy = (ch - img_h * scale) / 2.0;
if let Some(rendered) = render_full(&bs, &px, &acts.borrow(), act_cur.borrow().as_ref()) {
cr.save().ok();
cr.translate(ox, oy);
cr.scale(scale, scale);
let _ = cr.set_source_surface(&rendered, 0.0, 0.0);
let _ = cr.paint();
cr.restore().ok();
}
});
}
let click = GestureClick::new();
{
let (ct, tp, tb, te, cv) = (
cur_tool.clone(),
text_pos.clone(),
text_bar.clone(),
text_entry.clone(),
canvas.clone(),
);
click.connect_pressed(move |_, _, x, y| {
if *ct.borrow() == Tool::Text {
let pt = to_img_coords(cv.width() as f64, cv.height() as f64, x, y);
*tp.borrow_mut() = Some(pt);
tb.set_visible(true);
te.grab_focus();
}
});
}
canvas.add_controller(click);
let drag = GestureDrag::new();
let drag_origin = Rc::new(RefCell::new((0.0, 0.0)));
{
let (ct, cc, cs, act_cur, orig, cv) = (
cur_tool.clone(),
cur_color.clone(),
cur_size.clone(),
active_act.clone(),
drag_origin.clone(),
canvas.clone(),
);
drag.connect_drag_begin(move |_, x, y| {
let tool = *ct.borrow();
if tool == Tool::Text {
return;
}
*orig.borrow_mut() = (x, y);
let pt = to_img_coords(cv.width() as f64, cv.height() as f64, x, y);
*act_cur.borrow_mut() = Some(Action {
tool,
color: *cc.borrow(),
size: *cs.borrow(),
points: vec![pt],
text: String::new(),
});
cv.queue_draw();
});
}
{
let (act_cur, orig, cv) = (active_act.clone(), drag_origin.clone(), canvas.clone());
drag.connect_drag_update(move |_, dx, dy| {
let (ox, oy) = *orig.borrow();
let pt = to_img_coords(cv.width() as f64, cv.height() as f64, ox + dx, oy + dy);
if let Some(ref mut a) = *act_cur.borrow_mut() {
if a.tool == Tool::Pen || a.tool == Tool::Highlighter {
a.points.push(pt);
} else if a.points.len() == 1 {
a.points.push(pt);
} else {
a.points[1] = pt;
}
cv.queue_draw();
}
});
}
{
let (act_cur, acts, redos, cv) = (
active_act.clone(),
actions.clone(),
redo_stack.clone(),
canvas.clone(),
);
drag.connect_drag_end(move |_, _, _| {
if let Some(done) = act_cur.borrow_mut().take() {
acts.borrow_mut().push(done);
redos.borrow_mut().clear();
cv.queue_draw();
}
});
}
canvas.add_controller(drag);
let kc = EventControllerKey::new();
{
let (acts, redos, bs, px, cv, w_c) = (
actions.clone(),
redo_stack.clone(),
base_surf.clone(),
pix_buf.clone(),
canvas.clone(),
win.clone(),
);
kc.connect_key_pressed(move |_, k, _, mods| {
let ctrl = mods.contains(ModifierType::CONTROL_MASK);
if k == Key::Escape {
w_c.close();
return glib::Propagation::Stop;
}
if ctrl && (k == Key::z || k == Key::Z) {
if let Some(last) = acts.borrow_mut().pop() {
redos.borrow_mut().push(last);
cv.queue_draw();
}
return glib::Propagation::Stop;
}
if ctrl && (k == Key::y || k == Key::Y) {
if let Some(next) = redos.borrow_mut().pop() {
acts.borrow_mut().push(next);
cv.queue_draw();
}
return glib::Propagation::Stop;
}
if ctrl && (k == Key::c || k == Key::C) {
if let Some(rendered) = render_full(&bs, &px, &acts.borrow(), None) {
copy_to_clipboard(&rendered);
}
w_c.close();
return glib::Propagation::Stop;
}
if ctrl && (k == Key::s || k == Key::S) {
if let Some(rendered) = render_full(&bs, &px, &acts.borrow(), None) {
let _ = save_to_disk(&rendered);
copy_to_clipboard(&rendered);
}
w_c.close();
return glib::Propagation::Stop;
}
glib::Propagation::Proceed
});
}
win.add_controller(kc);
root.append(&canvas);
win.set_child(Some(&root));
win.present();
    }
}

fn main() {
    let arg = std::env::args().nth(1);
    let initial_pb = if let Some(p) = arg {
        Pixbuf::from_file(&p).ok()
    } else {
        capture_full_pixbuf()
    };
    let Some(pb) = initial_pb else { return; };
    let is_file_arg = std::env::args().nth(1).is_some();

    let app = Application::builder()
        .application_id("org.niri.shot")
        .flags(ApplicationFlags::NON_UNIQUE)
        .build();

    let pb_cell = Rc::new(RefCell::new(Some(pb)));
    app.connect_activate(move |app| {
        if let Some(p) = pb_cell.borrow_mut().take() {
            if is_file_arg {
                open_editor(app, p);
            } else {
                show_frozen_selector(app, p);
            }
        }
    });
    app.run_with_args::<String>(&[]);
}
