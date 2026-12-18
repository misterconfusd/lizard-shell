use crate::telemetry::AUDIO_RUNNING;
use gtk4::cairo::Context;
use std::{f64::consts::PI, sync::atomic::Ordering};

fn round_rect(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

fn draw_card(cr: &Context, x: f64, y: f64, w: f64, h: f64, bg: (f64, f64, f64), acc: (f64, f64, f64), op: f64, rad: f64, bw: f64, ba: f64) {
    round_rect(cr, x, y, w, h, rad);
    cr.set_source_rgba(bg.0, bg.1, bg.2, op); let _ = cr.fill_preserve();
    if bw > 0.05 && ba > 0.01 {
        cr.set_source_rgba(acc.0, acc.1, acc.2, ba);
        cr.set_line_width(bw);
        let _ = cr.stroke();
    } else {
        cr.new_path();
    }
}

pub fn render_all(
    cr: &Context, vis: [bool; 8], pos: [(i32, i32); 8],
    bg_rgb: (f64, f64, f64), acc_rgb: (f64, f64, f64), op: f64, style: (f64, f64, f64),
    time_data: &(String, String, String, i32, String, i32, i32),
    wx: &str, media_info: &(String, String), bands: &[f64; 32],
    stats: (f64, f64, f64, Option<f64>), net_data: &(String, String),
    frame: u64, anim_mode: u8, greeting: &str, events_txt: &str, trash_count: usize,
) {
    // 0. MOND CENTERPIECE
    if vis[0] {
        let (x, y) = (pos[0].0 as f64, pos[0].1 as f64);
        let (day_s, date_s, tm_s, _, _, _, _) = time_data;
        cr.set_source_rgba(0.95, 0.96, 0.99, 0.97);
        cr.select_font_face("Anurati", gtk4::cairo::FontSlant::Normal, gtk4::cairo::FontWeight::Bold);
        cr.set_font_size(38.0); cr.move_to(x + 12.0, y + 42.0); let _ = cr.show_text(day_s);
        round_rect(cr, x + 14.0, y + 52.0, 140.0, 3.0, 1.5);
        cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.90); let _ = cr.fill();
        cr.select_font_face("JetBrainsMono Nerd Font", gtk4::cairo::FontSlant::Normal, gtk4::cairo::FontWeight::Bold);
        cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.96); cr.set_font_size(12.5);
        cr.move_to(x + 14.0, y + 74.0); let _ = cr.show_text(date_s);
        cr.set_source_rgba(0.95, 0.96, 0.99, 0.96); cr.set_font_size(23.0);
        cr.move_to(x + 14.0, y + 104.0); let _ = cr.show_text(tm_s);
        cr.set_source_rgba(0.78, 0.81, 0.91, 0.92); cr.set_font_size(11.0);
        cr.move_to(x + 14.0, y + 126.0); let _ = cr.show_text(wx);
    }

    // 1. NOW PLAYING + 32-BAND VISUALIZER
    if vis[1] {
        let (x, y) = (pos[1].0 as f64, pos[1].1 as f64);
        draw_card(cr, x, y, 310.0, 140.0, bg_rgb, acc_rgb, op, style.0, style.1, style.2);
        cr.select_font_face("JetBrainsMono Nerd Font", gtk4::cairo::FontSlant::Normal, gtk4::cairo::FontWeight::Bold);
        cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95); cr.set_font_size(10.0);
        cr.move_to(x + 16.0, y + 20.0);
        let _ = cr.show_text(if AUDIO_RUNNING.load(Ordering::Relaxed) { "NOW PLAYING  •  LIVE" } else { "NOW PLAYING  •  IDLE" });
        let title: String = media_info.0.chars().take(27).collect();
        cr.set_source_rgba(0.94, 0.95, 0.99, 0.96); cr.set_font_size(11.0);
        cr.move_to(x + 16.0, y + 38.0); let _ = cr.show_text(&title);
        let bw = (278.0 - 2.5 * 31.0) / 32.0;
        for (i, &v) in bands.iter().enumerate() {
            let bh = (v * 68.0).max(4.0);
            cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.35 + 0.65 * v);
            cr.rectangle(x + 16.0 + i as f64 * (bw + 2.5), y + 126.0 - bh, bw, bh); let _ = cr.fill();
        }
    }

    // 2. SYSTEM RINGS
    if vis[2] {
        let (x, y) = (pos[2].0 as f64, pos[2].1 as f64);
        draw_card(cr, x, y, 260.0, 98.0, bg_rgb, acc_rgb, op, style.0, style.1, style.2);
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

    // 3. NETWORK & UPTIME
    if vis[3] {
        let (x, y) = (pos[3].0 as f64, pos[3].1 as f64);
        draw_card(cr, x, y, 225.0, 76.0, bg_rgb, acc_rgb, op, style.0, style.1, style.2);
        cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95); cr.set_font_size(10.0);
        cr.move_to(x + 16.0, y + 21.0); let _ = cr.show_text("NETWORK & UPTIME");
        cr.set_source_rgba(0.94, 0.95, 0.99, 0.96); cr.set_font_size(11.0);
        cr.move_to(x + 16.0, y + 42.0); let _ = cr.show_text(&net_data.0);
        cr.set_source_rgba(0.75, 0.78, 0.88, 0.90); cr.set_font_size(10.0);
        cr.move_to(x + 16.0, y + 61.0); let _ = cr.show_text(&net_data.1);
    }

    // 4. CALENDAR + EVENTS & BIRTHDAYS
    if vis[4] {
        let (x, y) = (pos[4].0 as f64, pos[4].1 as f64);
        draw_card(cr, x, y, 270.0, 210.0, bg_rgb, acc_rgb, op, style.0, style.1, style.2);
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
                round_rect(cr, cx - 3.0, cy - 11.0, 22.0, 15.0, 5.0);
                cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95); let _ = cr.fill();
                cr.set_source_rgba(bg_rgb.0, bg_rgb.1, bg_rgb.2, 1.0);
            } else { cr.set_source_rgba(0.92, 0.94, 0.98, 0.92); }
            cr.set_font_size(9.8);
            cr.move_to(cx + if day < 10 { 4.0 } else { 1.0 }, cy);
            let _ = cr.show_text(&day.to_string());
            if has_ev {
                cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95);
                cr.new_sub_path(); cr.arc(cx + 8.0, cy + 4.0, 2.0, 0.0, 2.0 * PI); let _ = cr.fill();
            }
        }
        let next_ev = events_txt.lines().find(|l| !l.trim().is_empty()).unwrap_or("Click day or right-click to add event");
        cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.90); cr.set_font_size(9.2);
        cr.move_to(x + 16.0, y + 195.0);
        let short_ev: String = next_ev.chars().take(32).collect();
        let _ = cr.show_text(&format!("★ {}", short_ev));
    }

    // 5. ANIMATED GREETING CARD (Matrix / Dots Flow / Pulse)
    if vis[5] {
        let (x, y) = (pos[5].0 as f64, pos[5].1 as f64);
        draw_card(cr, x, y, 310.0, 84.0, bg_rgb, acc_rgb, op, style.0, style.1, style.2);
        let t = frame as f64 * 0.08;
        match anim_mode % 3 {
            0 => { // Matrix rain glyphs
                let glyphs = ["0", "1", "ｱ", "ｳ", "ｴ", "ｵ", "ｶ", "ｷ"];
                cr.set_font_size(9.0);
                for col in 0..18 {
                    let gx = x + 14.0 + col as f64 * 16.0;
                    let gy = y + 16.0 + ((t * 14.0 + col as f64 * 19.0) % 58.0);
                    cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.25);
                    cr.move_to(gx, gy); let _ = cr.show_text(glyphs[(col + (frame as usize / 6)) % glyphs.len()]);
                }
            }
            1 => { // Dots flow wave
                for i in 0..16 {
                    let dx = x + 18.0 + i as f64 * 18.0;
                    let dy = y + 42.0 + (t + i as f64 * 0.45).sin() * 20.0;
                    cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.30);
                    cr.new_sub_path(); cr.arc(dx, dy, 3.0, 0.0, 2.0 * PI); let _ = cr.fill();
                }
            }
            _ => { // Concentric pulse rings
                let r = 10.0 + (t * 8.0) % 34.0;
                cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.28 * (1.0 - r / 44.0));
                cr.set_line_width(1.6); cr.new_sub_path(); cr.arc(x + 275.0, y + 42.0, r, 0.0, 2.0 * PI); let _ = cr.stroke();
            }
        }
        cr.set_source_rgba(0.95, 0.96, 0.99, 0.96); cr.set_font_size(14.5);
        cr.move_to(x + 18.0, y + 38.0); let _ = cr.show_text(greeting);
        let mode_lbl = match anim_mode % 3 { 0 => "Preset: Matrix Rain (Click to switch)", 1 => "Preset: Dots Flow (Click to switch)", _ => "Preset: Pulse Wave (Click to switch)" };
        cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.90); cr.set_font_size(9.2);
        cr.move_to(x + 18.0, y + 62.0); let _ = cr.show_text(mode_lbl);
    }

    // 6. COMPASS WIDGET (120 x 120)
    if vis[6] {
        let (x, y) = (pos[6].0 as f64, pos[6].1 as f64);
        draw_card(cr, x, y, 120.0, 120.0, bg_rgb, acc_rgb, op, style.0, style.1, style.2);
        let (cx, cy, r) = (x + 60.0, y + 60.0, 42.0);
        cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.25); cr.set_line_width(1.5);
        cr.new_sub_path(); cr.arc(cx, cy, r, 0.0, 2.0 * PI); let _ = cr.stroke();
        cr.set_source_rgba(0.92, 0.94, 0.98, 0.90); cr.set_font_size(9.5);
        cr.move_to(cx - 4.0, cy - 28.0); let _ = cr.show_text("N");
cr.move_to(cx - 4.0, cy + 35.0); let _ = cr.show_text("S");
cr.move_to(cx + 28.0, cy + 3.0); let _ = cr.show_text("E");
cr.move_to(cx - 35.0, cy + 3.0); let _ = cr.show_text("W");
let ang = (frame as f64 * 0.025).sin() * 0.35 - PI / 2.0;
cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95); cr.set_line_width(2.5);
cr.move_to(cx, cy); cr.line_to(cx + ang.cos() * 24.0, cy + ang.sin() * 24.0); let _ = cr.stroke();
}
// 7. RECYCLE BIN WIDGET (130 x 120)
if vis[7] {
let (x, y) = (pos[7].0 as f64, pos[7].1 as f64);
draw_card(cr, x, y, 130.0, 120.0, bg_rgb, acc_rgb, op, style.0, style.1, style.2);
cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.95); cr.set_font_size(10.0);
cr.move_to(x + 16.0, y + 24.0); let _ = cr.show_text("TRASH BIN");
cr.set_source_rgba(0.95, 0.96, 0.99, 0.96); cr.set_font_size(20.0);
cr.move_to(x + 16.0, y + 60.0); let _ = cr.show_text(&format!("{} items", trash_count));
cr.set_source_rgba(0.75, 0.78, 0.88, 0.88); cr.set_font_size(9.0);
cr.move_to(x + 16.0, y + 86.0); let _ = cr.show_text("Click: Open");
cr.move_to(x + 16.0, y + 102.0); let _ = cr.show_text("Dbl-Click: Empty");
}
}


pub fn render_menu(
    cr: &Context,
    open: bool,
    mx: f64,
    my: f64,
    hover_idx: isize,
    items: &[String],
    bg_rgb: (f64, f64, f64),
    acc_rgb: (f64, f64, f64),
) {
    if !open || items.is_empty() { return; }
    let mw = 235.0;
    let row_h = 26.0;
    let mh = 14.0 + items.len() as f64 * row_h;
    draw_card(cr, mx, my, mw, mh, bg_rgb, acc_rgb, 0.97, 16.0, 1.1, 0.35);
    cr.select_font_face("JetBrainsMono Nerd Font", gtk4::cairo::FontSlant::Normal, gtk4::cairo::FontWeight::Normal);
    cr.set_font_size(10.5);
    for (i, label) in items.iter().enumerate() {
        let ry = my + 7.0 + i as f64 * row_h;
        if i as isize == hover_idx {
            round_rect(cr, mx + 6.0, ry, mw - 12.0, row_h - 2.0, 8.0);
            cr.set_source_rgba(acc_rgb.0, acc_rgb.1, acc_rgb.2, 0.24);
            let _ = cr.fill();
        }
        cr.set_source_rgba(0.94, 0.95, 0.99, 0.96);
        cr.move_to(mx + 14.0, ry + 16.5);
        let _ = cr.show_text(label);
    }
}
