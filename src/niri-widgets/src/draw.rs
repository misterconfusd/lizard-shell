use crate::{particles::ParticleField, telemetry::AUDIO_RUNNING};
use gtk4::cairo::{Context, FontSlant, FontWeight};
use std::{f64::consts::PI, sync::atomic::Ordering};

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

pub const PAD: f64 = 90.0;

fn wobbly_path(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let rad = r.min(w * 0.45).min(h * 0.45);
    cr.new_sub_path();
    cr.arc(x + w - rad, y + rad, rad, -PI / 2.0, 0.0);
    cr.arc(x + w - rad, y + h - rad, rad, 0.0, PI / 2.0);
    cr.arc(x + rad, y + h - rad, rad, PI / 2.0, PI);
    cr.arc(x + rad, y + rad, rad, PI, 1.5 * PI);
    cr.close_path();
}

fn draw_card(cr: &Context, x: f64, y: f64, w: f64, h: f64, bg: (f64, f64, f64), acc: (f64, f64, f64), st: WidgetStyle) {
    wobbly_path(cr, x, y, w, h, st.radius);
    cr.set_source_rgba(bg.0, bg.1, bg.2, st.opacity);
    let _ = cr.fill_preserve();
    if st.border_w > 0.05 && st.border_a > 0.01 {
        cr.set_source_rgba(acc.0, acc.1, acc.2, st.border_a);
        cr.set_line_width(st.border_w);
        let _ = cr.stroke();
    } else { cr.new_path(); }
}

fn draw_spaced_text(cr: &Context, text: &str, mut x: f64, y: f64, extra_sp: f64) {
    if extra_sp.abs() < 0.1 { cr.move_to(x, y); let _ = cr.show_text(text); return; }
    for ch in text.chars() {
        let s = ch.to_string();
        cr.move_to(x, y); let _ = cr.show_text(&s);
        let adv = cr.text_extents(&s).map(|e| e.x_advance()).unwrap_or(14.0);
        x += adv + extra_sp;
    }
}

pub fn render_one(
    idx: usize, cr: &Context, st: WidgetStyle, clk: &ClockCfg, wobbling: bool,
    bg_rgb: (f64, f64, f64), acc_rgb: (f64, f64, f64),
    time_data: &(String, String, String, i32, String, i32, i32), clock_tag: &str,
    wx: &str, media_info: &(String, String), bands: &[f64; 32],
    stats: (f64, f64, f64, Option<f64>), net_data: &(String, String),
    frame: u64, greeting: &str, pf: &ParticleField, events_txt: &str, trash_count: usize,
) {
    let dims = [(420.0, 155.0), (310.0, 140.0), (260.0, 98.0), (225.0, 76.0), (270.0, 210.0), (310.0, 84.0), (120.0, 120.0), (130.0, 120.0)];
    let (w, h) = dims[idx];
    let (x, y) = (PAD, PAD);
    let wob_x = if wobbling { pf.lag_x * 0.24 } else { 0.0 };
    let wob_y = if wobbling { pf.lag_y * 0.24 } else { 0.0 };

    let cx = x + w * 0.5; let cy = y + h * 0.5;
    cr.translate(cx, cy);
    if wob_x.abs() > 0.05 || wob_y.abs() > 0.05 {
        let ang = (-wob_x * 0.010).clamp(-0.065, 0.065);
        let sx = 1.0 + (wob_x.abs() * 0.0032).clamp(0.0, 0.022);
        let sy = 1.0 - (wob_x.abs() * 0.0022).clamp(0.0, 0.016);
        cr.rotate(ang); cr.scale(sx, sy);
    }
    if (st.scale - 1.0).abs() > 0.005 { cr.scale(st.scale, st.scale); }
    cr.translate(-cx, -cy);
    let (ix, iy) = (wob_x * 0.65, wob_y * 0.65);

    match idx {
        0 => {
            if clk.show_card { draw_card(cr, x, y, w, h, bg_rgb, acc_rgb, st); }
            cr.translate(ix, iy);
            let (day_s, date_s, tm_s, _, _, _, _) = time_data;
            let fw = if clk.bold { FontWeight::Bold } else { FontWeight::Normal };
            let mut cur_y = if clk.show_day { y + 40.0 } else { y + 22.0 };
            if clk.show_day {
                cr.set_source_rgba(0.95, 0.96, 0.99, 0.97);
                cr.select_font_face(&clk.day_font, FontSlant::Normal, fw); cr.set_font_size(36.0);
                draw_spaced_text(cr, day_s, x + 14.0, cur_y, clk.spacing); cur_y += 12.0;
            }
            if clk.show_bar {
                wobbly_path(cr, x + 14.0, cur_y, 140.0, 3.0, 1.5);
                cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.90); let _ = cr.fill(); cur_y += 20.0;
            }
            cr.select_font_face(&clk.body_font, FontSlant::Normal, fw);
            if clk.show_date { cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.96); cr.set_font_size(12.5); cr.move_to(x + 14.0, cur_y); let _ = cr.show_text(date_s); cur_y += 28.0; }
            if clk.show_time { cr.set_source_rgba(0.95, 0.96, 0.99, 0.96); cr.set_font_size(23.0); cr.move_to(x + 14.0, cur_y); let _ = cr.show_text(tm_s); cur_y += 22.0; }
            if clk.show_wx { cr.set_source_rgba(0.78, 0.81, 0.91, 0.92); cr.set_font_size(11.0); cr.move_to(x + 14.0, cur_y); let _ = cr.show_text(wx); cur_y += 18.0; }
            if clk.show_tag && !clock_tag.trim().is_empty() { cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.85); cr.set_font_size(9.5); cr.move_to(x + 14.0, cur_y); let _ = cr.show_text(clock_tag); }
        }
        1 => {
            draw_card(cr, x, y, w, h, bg_rgb, acc_rgb, st); cr.translate(ix, iy);
            cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Bold);
            cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95); cr.set_font_size(10.0);
            cr.move_to(x + 16.0, y + 20.0);
            let _ = cr.show_text(if AUDIO_RUNNING.load(Ordering::Relaxed) { "NOW PLAYING  •  LIVE" } else { "NOW PLAYING  •  IDLE" });
            if (clk.extra_flags & 1) == 0 { let title: String = media_info.0.chars().take(27).collect();
            cr.set_source_rgba(0.94, 0.95, 0.99, 0.96); cr.set_font_size(11.0);
            cr.move_to(x + 16.0, y + 38.0); let _ = cr.show_text(&title); }
            if (clk.extra_flags & 2) == 0 { let bw = (278.0 - 2.5 * 31.0) / 32.0;
            for (i, &v) in bands.iter().enumerate() {
                let bh = (v * 68.0).max(4.0);
                cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.35 + 0.65 * v);
                cr.rectangle(x + 16.0 + i as f64 * (bw + 2.5), y + 126.0 - bh, bw, bh); let _ = cr.fill(); }
            }
        }
        2 => {
            draw_card(cr, x, y, w, h, bg_rgb, acc_rgb, st); cr.translate(ix, iy);
            let (cpu, ram, dsk, bat) = stats;
            let mut items = vec![("CPU", cpu), ("RAM", ram), ("DSK", dsk)];
            if let Some(bp) = bat { items.push(("BAT", bp)); }
            let step = 244.0 / items.len() as f64;
            for (i, (name, val)) in items.iter().enumerate() {
                let cx = x + 8.0 + step * (i as f64 + 0.5); let cy = y + 42.0; let r = 20.0;
                cr.set_line_width(4.2);
                cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.18); cr.new_sub_path(); cr.arc(cx, cy, r, 0.0, 2.0 * PI); let _ = cr.stroke();
                cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.94); cr.new_sub_path(); cr.arc(cx, cy, r, -PI / 2.0, -PI / 2.0 + 2.0 * PI * val.clamp(0.0, 1.0)); let _ = cr.stroke();
                cr.set_source_rgba(0.92, 0.94, 0.99, 0.96); cr.set_font_size(10.0);
                cr.move_to(cx - 12.0, cy + 3.5); let _ = cr.show_text(&format!("{:.0}%", val * 100.0));
                cr.set_font_size(9.0); cr.move_to(cx - 10.0, y + 84.0); let _ = cr.show_text(name);
            }
        }
        3 => {
            draw_card(cr, x, y, w, h, bg_rgb, acc_rgb, st); cr.translate(ix, iy);
            cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95); cr.set_font_size(10.0);
            cr.move_to(x + 16.0, y + 21.0); let _ = cr.show_text("NETWORK & UPTIME");
            cr.set_source_rgba(0.94, 0.95, 0.99, 0.96); cr.set_font_size(11.0);
            cr.move_to(x + 16.0, y + 42.0); let _ = cr.show_text(&net_data.0);
            cr.set_source_rgba(0.75, 0.78, 0.88, 0.90); cr.set_font_size(10.0);
            cr.move_to(x + 16.0, y + 61.0); let _ = cr.show_text(&net_data.1);
        }
        4 => {
            draw_card(cr, x, y, w, h, bg_rgb, acc_rgb, st); cr.translate(ix, iy);
            let (_, _, _, today, mo_hdr, start_col, days_mo) = time_data;
            cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95); cr.set_font_size(10.5);
            cr.move_to(x + 16.0, y + 21.0); let _ = cr.show_text(mo_hdr);
            for (ci, d) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
                cr.set_source_rgba(0.70, 0.73, 0.85, 0.85); cr.set_font_size(9.5);
                cr.move_to(x + 22.0 + ci as f64 * 34.0, y + 40.0); let _ = cr.show_text(d);
            }
            for day in 1..=*days_mo {
                let slot = *start_col + day - 1;
                let cx = x + 18.0 + (slot % 7) as f64 * 34.0;
                let cy = y + 56.0 + (slot / 7) as f64 * 18.0;
                let has_ev = events_txt.lines().any(|l| l.starts_with(&format!("{:02}|", day)));
                if day == *today {
                    wobbly_path(cr, cx - 3.0, cy - 11.0, 22.0, 15.0, 5.0);
                    cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95); let _ = cr.fill();
                    cr.set_source_rgba(bg_rgb.0, bg_rgb.1, bg_rgb.2, 1.0);
                } else { cr.set_source_rgba(0.92, 0.94, 0.98, 0.92); }
                cr.set_font_size(9.8);
                cr.move_to(cx + if day < 10 { 4.0 } else { 1.0 }, cy); let _ = cr.show_text(&day.to_string());
                if has_ev { cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95); cr.new_sub_path(); cr.arc(cx + 8.0, cy + 4.0, 2.0, 0.0, 2.0 * PI); let _ = cr.fill(); }
            }
            if (clk.extra_flags & 4) == 0 { let next_ev = events_txt.lines().find(|l| !l.trim().is_empty()).unwrap_or("Add DD|Event in Desktop & Widgets");
            cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.90); cr.set_font_size(9.2);
            cr.move_to(x + 16.0, y + 195.0);
            let short_ev: String = next_ev.chars().take(32).collect(); let _ = cr.show_text(&format!("★ {}", short_ev)); }
        }
        5 => {
            draw_card(cr, x, y, w, h, bg_rgb, acc_rgb, st); cr.translate(ix, iy);
            pf.draw(cr, x, y, acc_rgb, frame);
            cr.set_source_rgba(0.96, 0.97, 1.0, 0.98);
            cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Bold);
            cr.set_font_size(14.5); cr.move_to(x + 18.0, y + 40.0); let _ = cr.show_text(greeting);
            cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.92);
            cr.set_font_size(9.2); cr.move_to(x + 18.0, y + 63.0); let _ = cr.show_text(clock_tag);
        }
        6 => {
            draw_card(cr, x, y, w, h, bg_rgb, acc_rgb, st); cr.translate(ix, iy);
            let (cx, cy, r) = (x + 60.0, y + 60.0, 42.0);
            cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.25); cr.set_line_width(1.5);
            cr.new_sub_path(); cr.arc(cx, cy, r, 0.0, 2.0 * PI); let _ = cr.stroke();
            cr.set_source_rgba(0.92, 0.94, 0.98, 0.90); cr.set_font_size(9.5);
            cr.move_to(cx - 4.0, cy - 28.0); let _ = cr.show_text("N"); cr.move_to(cx - 4.0, cy + 35.0); let _ = cr.show_text("S");
            cr.move_to(cx + 28.0, cy + 3.0); let _ = cr.show_text("E"); cr.move_to(cx - 35.0, cy + 3.0); let _ = cr.show_text("W");
            let ang = (frame as f64 * 0.025).sin() * 0.35 - PI / 2.0;
            cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95); cr.set_line_width(2.5);
            cr.move_to(cx, cy); cr.line_to(cx + ang.cos() * 24.0, cy + ang.sin() * 24.0); let _ = cr.stroke();
        }
        _ => {
            draw_card(cr, x, y, w, h, bg_rgb, acc_rgb, st); cr.translate(ix, iy);
            cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95); cr.set_font_size(10.0);
            cr.move_to(x + 16.0, y + 24.0); let _ = cr.show_text("TRASH BIN");
            cr.set_source_rgba(0.95, 0.96, 0.99, 0.96); cr.set_font_size(20.0);
            cr.move_to(x + 16.0, y + 60.0); let _ = cr.show_text(&format!("{} items", trash_count));
            cr.set_source_rgba(0.75, 0.78, 0.88, 0.88); cr.set_font_size(9.0);
            cr.move_to(x + 16.0, y + 86.0); let _ = cr.show_text("Click: Open");
        }
    }
}

pub fn render_menu(cr: &Context, open: bool, mx: f64, my: f64, hover_idx: isize, items: &[String], bg_rgb: (f64, f64, f64), acc_rgb: (f64, f64, f64)) {
    if !open || items.is_empty() { return; }
    let mw = 235.0; let row_h = 26.0; let mh = 14.0 + items.len() as f64 * row_h;
    let st = WidgetStyle { scale: 1.0, opacity: 0.97, radius: 16.0, border_w: 1.1, border_a: 0.35 };
    draw_card(cr, mx, my, mw, mh, bg_rgb, acc_rgb, st);
    cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Normal); cr.set_font_size(10.5);
    for (i, label) in items.iter().enumerate() {
        let ry = my + 7.0 + i as f64 * row_h;
        if i as isize == hover_idx { wobbly_path(cr, mx + 6.0, ry, mw - 12.0, row_h - 2.0, 8.0); cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.24); let _ = cr.fill(); }
        cr.set_source_rgba(0.94, 0.95, 0.99, 0.96); cr.move_to(mx + 14.0, ry + 16.5); let _ = cr.show_text(label);
    }
}
