use crate::{telemetry::*, theme::{get_align_x, get_kv, read_matugen}};
use gtk4::{cairo::{FontSlant, FontWeight}, glib, prelude::*, Box as GtkBox, Button, DrawingArea, Label, Orientation};
use std::{cell::{Cell, RefCell}, f64::consts::PI, rc::Rc, sync::{atomic::Ordering, Arc, Mutex}, time::Duration};

pub fn build_mond_clock(box_in: &GtkBox) -> Rc<dyn Fn()> {
    let area = DrawingArea::new();
    area.set_content_width(390);
    area.set_content_height(132);
    let wx = Arc::new(Mutex::new(format!("{}  •  --°C", get_kv("wx_city", "Colombo").to_uppercase())));
    {
        let wxc = wx.clone();
        std::thread::spawn(move || loop {
            if get_kv("mond", "1") != "0" && get_kv("clock_show_wx", "1") != "0" {
                let s = fetch_weather();
                if let Ok(mut g) = wxc.lock() { *g = s; }
            }
            std::thread::sleep(Duration::from_secs(1800));
        });
    }
    let wxc = wx.clone();
    area.set_draw_func(move |_, cr, _, _| {
        let pal = read_matugen();
        let (fg, acc, sec) = (pal.fg_rgb, pal.acc_rgb, pal.sec_rgb);
        let df = get_kv("clock_day_font", "Anurati");
        let bf = get_kv("clock_body_font", "JetBrainsMono Nerd Font");
        let fw = if get_kv("clock_weight", "bold") == "normal" { FontWeight::Normal } else { FontWeight::Bold };
        let sp: f64 = get_kv("clock_spacing", "4.0").parse().unwrap_or(4.0);
        let dt = glib::DateTime::now_local().ok();
        let day_s = dt.as_ref().and_then(|d| d.format("%A").ok()).map(|s| s.to_uppercase()).unwrap_or_else(|| "FRIDAY".into());
        let date_s = dt.as_ref().and_then(|d| d.format("%d %B, %Y").ok()).map(|s| s.to_uppercase()).unwrap_or_default();
        let fmt = if get_kv("clock_24h", "0") == "1" { "%H:%M:%S" } else { "%I:%M:%S %p" };
        let tm_s = dt.as_ref().and_then(|d| d.format(fmt).ok()).map(|s| s.to_string()).unwrap_or_default();

        let mut y = 34.0;
        if get_kv("clock_show_day", "1") != "0" {
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.97);
            cr.select_font_face(&df, FontSlant::Normal, fw); cr.set_font_size(34.0);
            let mut x = 4.0;
            for ch in day_s.chars() {
                let s = ch.to_string(); cr.move_to(x, y); let _ = cr.show_text(&s);
                x += cr.text_extents(&s).map(|e| e.x_advance()).unwrap_or(14.0) + sp;
            }
            y += 11.0;
        } else { y = 14.0; }
        if get_kv("clock_show_bar", "1") != "0" {
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.92); cr.rectangle(4.0, y, 136.0, 3.0); let _ = cr.fill(); y += 19.0;
        }
        cr.select_font_face(&bf, FontSlant::Normal, fw);
        if get_kv("clock_show_date", "1") != "0" { cr.set_source_rgba(acc.0, acc.1, acc.2, 0.96); cr.set_font_size(12.0); cr.move_to(4.0, y); let _ = cr.show_text(&date_s); y += 26.0; }
        if get_kv("clock_show_time", "1") != "0" { cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96); cr.set_font_size(22.0); cr.move_to(4.0, y); let _ = cr.show_text(&tm_s); y += 20.0; }
        if get_kv("clock_show_wx", "1") != "0" {
            let ws = wxc.lock().map(|g| g.clone()).unwrap_or_default();
            cr.set_source_rgba(sec.0, sec.1, sec.2, 0.92); cr.set_font_size(10.5); cr.move_to(4.0, y); let _ = cr.show_text(&ws); y += 16.0;
        }
        let tag = get_kv("clock_tag", "COLOMBO • SRI LANKA");
        if get_kv("clock_show_tag", "1") != "0" && !tag.trim().is_empty() {
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.85); cr.set_font_size(9.2); cr.move_to(4.0, y); let _ = cr.show_text(&tag);
        }
    });
    box_in.append(&area);
    let ac = area.clone();
    Rc::new(move || ac.queue_draw())
}

pub fn build_media_widget(box_in: &GtkBox) -> Rc<dyn Fn()> {
    let lbl = Label::new(Some("No Active Media")); lbl.add_css_class("nw-row-txt");
    lbl.set_xalign(get_align_x("media") as f32); lbl.set_max_width_chars(28); lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    box_in.append(&lbl);
    let bands = Arc::new(Mutex::new([0.0f64; 32]));
    start_audio_thread(bands.clone());
    let state = Rc::new(RefCell::new(([0.0f64; 32], [0.0f64; 32], 0.0f64)));
    let area = DrawingArea::new(); area.set_content_width(278); area.set_content_height(68);
    let (bc, st) = (bands.clone(), state);
    area.set_draw_func(move |_, cr, w, h| {
        if get_kv("media_show_bars", "1") == "0" { return; }
        let pal = read_matugen(); let (fg, acc, sec) = (pal.fg_rgb, pal.acc_rgb, pal.sec_rgb);
        let (wf, hf) = (w as f64, h as f64);
        let cy = hf * 0.56;
        cr.set_line_cap(gtk4::cairo::LineCap::Round); cr.set_line_join(gtk4::cairo::LineJoin::Round);

        let raw = bc.lock().map(|g| *g).unwrap_or([0.0; 32]);
        let active = AUDIO_RUNNING.load(Ordering::Relaxed);
        let (ref mut pos, ref mut vel, ref mut ph) = *st.borrow_mut();
        *ph += 0.065;

        for i in 0..32usize {
            let target = if active && raw[i] > 0.045 { raw[i].clamp(0.0, 1.0) } else { 0.0 };
            let l = pos[i.saturating_sub(1)];
            let r = pos[(i + 1).min(31)];
            let sm_t = target * 0.5 + (l + r) * 0.25;
            vel[i] = (vel[i] + (sm_t - pos[i]) * 0.22) * 0.74;
            pos[i] = (pos[i] + vel[i]).clamp(0.0, 1.0);
        }

        let sample = |u: f64| -> f64 {
            let f = u * 31.0;
            let i0 = (f.floor() as usize).min(31);
            let i1 = (i0 + 1).min(31);
            let t = (1.0 - ((f - i0 as f64) * PI).cos()) * 0.5;
            pos[i0] * (1.0 - t) + pos[i1] * t
        };

        let bass: f64 = pos[0..8].iter().sum::<f64>() / 8.0;
        let mids: f64 = pos[8..20].iter().sum::<f64>() / 12.0;

        let draw_fluid = |base_amp: f64, freq: f64, spd: f64, energy: f64, col_top: (f64, f64, f64), col_bot: (f64, f64, f64), alpha_top: f64, alpha_bot: f64| {
            let steps = 84;
            cr.save().ok();
            let br = 12.0;
            cr.new_sub_path();
            cr.move_to(0.0, 0.0);
            cr.line_to(wf, 0.0);
            cr.line_to(wf, hf - br);
            cr.arc(wf - br, hf - br, br, 0.0, PI / 2.0);
            cr.arc(br, hf - br, br, PI / 2.0, PI);
            cr.close_path();
            cr.clip();

            cr.new_path();
            cr.move_to(0.0, hf);
            for k in 0..=steps {
                let u = k as f64 / steps as f64;
                let env = (u * PI).sin().powf(1.25);
                let wave = (u * PI * freq + *ph * spd).sin() * 0.72 + (u * PI * (freq * 1.6) - *ph * spd * 0.75).cos() * 0.28;
                let amp = (base_amp + sample(u) * 0.80 + energy * 0.65) * env * (cy - 6.0);
                cr.line_to(u * wf, cy - wave * amp);
            }
            cr.line_to(wf, hf);
            cr.close_path();

            let grad = gtk4::cairo::LinearGradient::new(0.0, cy - 24.0, 0.0, hf);
            grad.add_color_stop_rgba(0.0, col_top.0, col_top.1, col_top.2, alpha_top);
            grad.add_color_stop_rgba(1.0, col_bot.0, col_bot.1, col_bot.2, alpha_bot);
            let _ = cr.set_source(&grad);
            let _ = cr.fill();
            cr.restore().ok();
        };

        // Deep back liquid swell + vibrant foreground solid fluid (zero lines)
        draw_fluid(0.14, 1.8, -0.65, mids, sec, acc, 0.34, 0.06);
        draw_fluid(0.20, 1.4,  0.85, bass, acc, sec, 0.88, 0.22);
    });
    box_in.append(&area);
    let ac = area.clone();
    Rc::new(move || ac.queue_draw())
}

pub fn build_media_widget(box_in: &GtkBox) -> Rc<dyn Fn()> {
    let lbl = Label::new(Some("No Active Media")); lbl.add_css_class("nw-row-txt");
    lbl.set_xalign(get_align_x("media") as f32); lbl.set_max_width_chars(28); lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    box_in.append(&lbl);
    let bands = Arc::new(Mutex::new([0.0f64; 32]));
    start_audio_thread(bands.clone());
    let state = Rc::new(RefCell::new(([0.0f64; 32], [0.0f64; 32], 0.0f64)));
    let area = DrawingArea::new(); area.set_content_width(278); area.set_content_height(68);
    let (bc, st) = (bands.clone(), state);
    area.set_draw_func(move |_, cr, w, h| {
        if get_kv("media_show_bars", "1") == "0" { return; }
        let pal = read_matugen(); let (fg, acc, sec) = (pal.fg_rgb, pal.acc_rgb, pal.sec_rgb);
        let (wf, hf) = (w as f64, h as f64);
        let cy = hf * 0.56;
        cr.set_line_cap(gtk4::cairo::LineCap::Round); cr.set_line_join(gtk4::cairo::LineJoin::Round);

        let raw = bc.lock().map(|g| *g).unwrap_or([0.0; 32]);
        let active = AUDIO_RUNNING.load(Ordering::Relaxed);
        let (ref mut pos, ref mut vel, ref mut ph) = *st.borrow_mut();
        *ph += 0.065;

        for i in 0..32usize {
            let target = if active && raw[i] > 0.045 { raw[i].clamp(0.0, 1.0) } else { 0.0 };
            let l = pos[i.saturating_sub(1)];
            let r = pos[(i + 1).min(31)];
            let sm_t = target * 0.5 + (l + r) * 0.25;
            vel[i] = (vel[i] + (sm_t - pos[i]) * 0.22) * 0.74;
            pos[i] = (pos[i] + vel[i]).clamp(0.0, 1.0);
        }

        let sample = |u: f64| -> f64 {
            let f = u * 31.0;
            let i0 = (f.floor() as usize).min(31);
            let i1 = (i0 + 1).min(31);
            let t = (1.0 - ((f - i0 as f64) * PI).cos()) * 0.5;
            pos[i0] * (1.0 - t) + pos[i1] * t
        };

        let bass: f64 = pos[0..8].iter().sum::<f64>() / 8.0;
        let mids: f64 = pos[8..20].iter().sum::<f64>() / 12.0;

        let draw_silk = |base_amp: f64, freq: f64, spd: f64, energy: f64, col: (f64, f64, f64), fill_a: f64, stroke_a: f64| {
            let steps = 80;
            let mut pts = Vec::with_capacity(steps + 1);
            for k in 0..=steps {
                let u = k as f64 / steps as f64;
                let env = (u * PI).sin().powf(1.5);
                let wave = (u * PI * freq + *ph * spd).sin();
                let amp = (base_amp + sample(u) * 0.75 + energy * 0.65) * env * (cy - 8.0);
                pts.push((u * wf, cy - wave * amp));
            }
            cr.save().ok();
            let br = 12.0;
            cr.new_sub_path();
            cr.move_to(0.0, 0.0);
            cr.line_to(wf, 0.0);
            cr.line_to(wf, hf - br);
            cr.arc(wf - br, hf - br, br, 0.0, PI / 2.0);
            cr.arc(br, hf - br, br, PI / 2.0, PI);
            cr.close_path();
            cr.clip();

            cr.new_path(); cr.move_to(0.0, hf);
            for &(x, y) in &pts { cr.line_to(x, y); }
            cr.line_to(wf, hf); cr.close_path();
            let grad = gtk4::cairo::LinearGradient::new(0.0, cy - 22.0, 0.0, hf);
            grad.add_color_stop_rgba(0.0, col.0, col.1, col.2, fill_a);
            grad.add_color_stop_rgba(1.0, col.0, col.1, col.2, 0.02);
            let _ = cr.set_source(&grad); let _ = cr.fill();
            cr.restore().ok();

            cr.new_path();
            for (k, &(x, y)) in pts.iter().enumerate() { if k == 0 { cr.move_to(x, y); } else { cr.line_to(x, y); } }
            cr.set_source_rgba(col.0, col.1, col.2, stroke_a); cr.set_line_width(1.75); let _ = cr.stroke();
        };

        draw_silk(0.10, 2.2, -0.7, mids * 0.7, fg,  0.08, 0.28);
        draw_silk(0.14, 1.8,  0.9, mids,       sec, 0.16, 0.55);
        draw_silk(0.18, 1.4,  0.6, bass,       acc, 0.26, 0.96);
    });
    box_in.append(&area);
    let ac = area.clone();
    glib::timeout_add_local(Duration::from_millis(20), move || {
        if ac.is_visible() { ac.queue_draw(); }
        glib::ControlFlow::Continue
    });
    let (lc, ac2) = (lbl, area);
    Rc::new(move || {
        lc.set_visible(get_kv("media_show_title", "1") != "0");
        lc.set_xalign(get_align_x("media") as f32);
        if lc.is_visible() { lc.set_text(&read_now_playing()); }
        ac2.set_visible(get_kv("media_show_bars", "1") != "0");
        ac2.queue_draw();
    })
}

pub fn build_sys_rings(box_in: &GtkBox) -> Rc<dyn Fn()> {
    let area = DrawingArea::new(); area.set_content_width(248); area.set_content_height(78);
    let prev = Rc::new(RefCell::new(read_cpu_times()));
    let vals = Rc::new(RefCell::new((0.0f64, read_mem_pct(), read_disk_pct(), read_bat_pct())));
    let vc = vals.clone();
    area.set_draw_func(move |_, cr, w, _| {
        let pal = read_matugen(); let (fg, acc, sec) = (pal.fg_rgb, pal.acc_rgb, pal.sec_rgb);
        let (cpu, ram, dsk, bat) = *vc.borrow();
        let mut items = vec![("CPU", cpu, acc), ("RAM", ram, sec), ("DSK", dsk, acc)];
        if let Some(b) = bat { items.push(("BAT", b, sec)); }
        let step = w as f64 / items.len() as f64;
        let a_start = 0.75 * PI;
        let a_span = 1.50 * PI;
        cr.set_line_cap(gtk4::cairo::LineCap::Round);
        for (i, (nm, v, col)) in items.iter().enumerate() {
            let cx = step * (i as f64 + 0.5);
            let cy = 31.0;
            let r = 22.0;
            let pct = v.clamp(0.0, 1.0);

            // Subtle inner dial ticks
            cr.set_line_width(1.0);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.14);
            for t in 0..=8 {
                let ta = a_start + a_span * (t as f64 / 8.0);
                cr.move_to(cx + ta.cos() * (r - 5.5), cy + ta.sin() * (r - 5.5));
                cr.line_to(cx + ta.cos() * (r - 3.5), cy + ta.sin() * (r - 3.5));
                let _ = cr.stroke();
            }

            // Track arc
            cr.set_line_width(4.8);
            cr.set_source_rgba(col.0, col.1, col.2, 0.16);
            cr.new_sub_path(); cr.arc(cx, cy, r, a_start, a_start + a_span); let _ = cr.stroke();

            if pct > 0.01 {
                // Soft glow halo
                cr.set_line_width(8.5);
                cr.set_source_rgba(col.0, col.1, col.2, 0.18);
                cr.new_sub_path(); cr.arc(cx, cy, r, a_start, a_start + a_span * pct); let _ = cr.stroke();

                // Main active gauge arc
                cr.set_line_width(4.8);
                cr.set_source_rgba(col.0, col.1, col.2, 0.96);
                cr.new_sub_path(); cr.arc(cx, cy, r, a_start, a_start + a_span * pct); let _ = cr.stroke();
            }

            // Centered percentage
            cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Bold);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.97);
            cr.set_font_size(10.0);
            let p_txt = format!("{:.0}%", pct * 100.0);
            let dx = if pct >= 0.995 { -13.0 } else if pct >= 0.10 { -10.5 } else { -7.5 };
            cr.move_to(cx + dx, cy + 3.5);
            let _ = cr.show_text(&p_txt);

            // Bottom label badge
            cr.set_source_rgba(col.0, col.1, col.2, 0.92);
            cr.set_font_size(8.6);
            cr.move_to(cx - 9.5, 69.0);
            let _ = cr.show_text(nm);
        }
    });
    box_in.append(&area);
    let ac = area.clone();
    Rc::new(move || {
        let (t1, i1) = *prev.borrow(); let (t2, i2) = read_cpu_times(); *prev.borrow_mut() = (t2, i2);
        let dt = t2.saturating_sub(t1) as f64;
        let cpu = if dt > 0.0 { 1.0 - (i2.saturating_sub(i1) as f64 / dt) } else { 0.0 };
        *vals.borrow_mut() = (cpu, read_mem_pct(), read_disk_pct(), read_bat_pct());
        ac.queue_draw();
    })
}

pub fn build_sys_orbit(box_in: &GtkBox) -> Rc<dyn Fn()> {
    let area = DrawingArea::new();
    area.set_content_width(236);
    area.set_content_height(104);
    let prev = Rc::new(RefCell::new(read_cpu_times()));
    let vals = Rc::new(RefCell::new((0.0f64, read_mem_pct(), read_disk_pct())));
    let vc = vals.clone();
    area.set_draw_func(move |_, cr, _, _| {
        let pal = read_matugen();
        let (fg, acc, sec) = (pal.fg_rgb, pal.acc_rgb, pal.sec_rgb);
        let (cpu, ram, dsk) = *vc.borrow();
        let (cx, cy) = (50.0, 52.0);
        let start = -PI / 2.0;
        cr.set_line_cap(gtk4::cairo::LineCap::Round);

        let rings = [
            (40.0, 6.2, cpu.clamp(0.0, 1.0), acc),
            (30.0, 6.2, ram.clamp(0.0, 1.0), sec),
            (20.0, 6.2, dsk.clamp(0.0, 1.0), fg),
        ];
        for (r, lw, pct, col) in rings {
            cr.set_line_width(lw);
            cr.set_source_rgba(col.0, col.1, col.2, 0.16);
            cr.new_sub_path(); cr.arc(cx, cy, r, 0.0, 2.0 * PI); let _ = cr.stroke();

            if pct > 0.01 {
                cr.set_line_width(lw + 3.5);
                cr.set_source_rgba(col.0, col.1, col.2, 0.16);
                cr.new_sub_path(); cr.arc(cx, cy, r, start, start + 2.0 * PI * pct); let _ = cr.stroke();

                cr.set_line_width(lw);
                cr.set_source_rgba(col.0, col.1, col.2, 0.95);
                cr.new_sub_path(); cr.arc(cx, cy, r, start, start + 2.0 * PI * pct); let _ = cr.stroke();
            }
        }

        cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Bold);
        let legend = [
            (format!("CPU  {:>3.0}%", cpu * 100.0), acc, 31.0),
            (format!("RAM  {:>3.0}%", ram * 100.0), sec, 55.0),
            (format!("DSK  {:>3.0}%", dsk * 100.0), fg, 79.0),
        ];
        for (txt, col, ly) in legend {
            cr.set_source_rgba(col.0, col.1, col.2, 0.96);
            cr.new_sub_path(); cr.arc(114.0, ly - 3.5, 4.0, 0.0, 2.0 * PI); let _ = cr.fill();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.95);
            cr.set_font_size(10.5);
            cr.move_to(126.0, ly);
            let _ = cr.show_text(&txt);
        }
    });
    box_in.append(&area);
    let ac = area.clone();
    Rc::new(move || {
        let (t1, i1) = *prev.borrow(); let (t2, i2) = read_cpu_times(); *prev.borrow_mut() = (t2, i2);
        let dt = t2.saturating_sub(t1) as f64;
        let cpu = if dt > 0.0 { 1.0 - (i2.saturating_sub(i1) as f64 / dt) } else { 0.0 };
        *vals.borrow_mut() = (cpu, read_mem_pct(), read_disk_pct());
        ac.queue_draw();
    })
}

pub fn build_net_widget(box_in: &GtkBox) -> Rc<dyn Fn()> {
    let top_row = GtkBox::new(Orientation::Horizontal, 8);
    let l1 = Label::new(Some("↓ 0 KB/s   ↑ 0 KB/s"));
    l1.add_css_class("nw-row-txt"); l1.set_xalign(0.0); l1.set_hexpand(true);
    let l_pk = Label::new(Some("PEAK 1 KB/s"));
    l_pk.add_css_class("nw-app-lbl"); l_pk.set_xalign(1.0);
    top_row.append(&l1); top_row.append(&l_pk);
    box_in.append(&top_row);

    let hist = Rc::new(RefCell::new(vec![(0u64, 0u64); 40]));
    let area = DrawingArea::new();
    area.set_content_width(236);
    area.set_content_height(66);
    let hc = hist.clone();
    area.set_draw_func(move |_, cr, w, h| {
        let pal = read_matugen();
        let (acc, sec) = (pal.acc_rgb, pal.sec_rgb);
        let (wf, hf) = (w as f64, h as f64);
        cr.set_line_cap(gtk4::cairo::LineCap::Round);
        cr.set_line_join(gtk4::cairo::LineJoin::Round);

        // Subtle dashed horizontal grid lines
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.14);
        cr.set_line_width(1.0);
        cr.set_dash(&[3.0, 3.0], 0.0);
        for g in [0.25, 0.50, 0.75] {
            cr.move_to(0.0, hf * g); cr.line_to(wf, hf * g); let _ = cr.stroke();
        }
        cr.set_dash(&[], 0.0);

        let buf = hc.borrow();
        let peak = buf.iter().map(|(r, t)| (*r).max(*t)).max().unwrap_or(1024).max(1024) as f64;
        let step = (wf - 8.0) / (buf.len().saturating_sub(1).max(1) as f64);

        let pts_rx: Vec<(f64, f64)> = buf.iter().enumerate().map(|(i, (rx, _))| {
            let x = i as f64 * step;
            let y = hf - ((*rx as f64 / peak).clamp(0.0, 1.0) * (hf - 10.0)) - 4.0;
            (x, y)
        }).collect();

        let pts_tx: Vec<(f64, f64)> = buf.iter().enumerate().map(|(i, (_, tx))| {
            let x = i as f64 * step;
            let y = hf - ((*tx as f64 / peak).clamp(0.0, 1.0) * (hf - 10.0)) - 4.0;
            (x, y)
        }).collect();

        let trace_smooth = |pts: &[(f64, f64)]| {
            if pts.is_empty() { return; }
            cr.move_to(pts[0].0, pts[0].1);
            for i in 0..pts.len().saturating_sub(1) {
                let (x0, y0) = pts[i];
                let (x1, y1) = pts[i + 1];
                let mx = (x0 + x1) * 0.5;
                cr.curve_to(mx, y0, mx, y1, x1, y1);
            }
        };

        // Download (RX) smooth vertical gradient fill
        if let (Some(&first), Some(&last)) = (pts_rx.first(), pts_rx.last()) {
            cr.new_path();
            trace_smooth(&pts_rx);
            cr.line_to(last.0, hf);
            cr.line_to(first.0, hf);
            cr.close_path();
            let grad = gtk4::cairo::LinearGradient::new(0.0, 0.0, 0.0, hf);
            grad.add_color_stop_rgba(0.0, acc.0, acc.1, acc.2, 0.34);
            grad.add_color_stop_rgba(1.0, acc.0, acc.1, acc.2, 0.02);
            let _ = cr.set_source(&grad);
            let _ = cr.fill();
        }

        // Download (RX) glow + smooth line
        cr.new_path(); trace_smooth(&pts_rx);
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.24); cr.set_line_width(5.0); let _ = cr.stroke();
        cr.new_path(); trace_smooth(&pts_rx);
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98); cr.set_line_width(2.0); let _ = cr.stroke();

        // Upload (TX) smooth secondary curve
        cr.new_path(); trace_smooth(&pts_tx);
        cr.set_source_rgba(sec.0, sec.1, sec.2, 0.90); cr.set_line_width(1.5); let _ = cr.stroke();

        // Live leading indicator dots
        if let Some(&(lx, ly)) = pts_rx.last() {
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.32);
            cr.new_sub_path(); cr.arc(lx, ly, 5.5, 0.0, 2.0 * PI); let _ = cr.fill();
            cr.set_source_rgba(acc.0, acc.1, acc.2, 1.0);
            cr.new_sub_path(); cr.arc(lx, ly, 2.8, 0.0, 2.0 * PI); let _ = cr.fill();
        }
        if let Some(&(lx, ly)) = pts_tx.last() {
            cr.set_source_rgba(sec.0, sec.1, sec.2, 1.0);
            cr.new_sub_path(); cr.arc(lx, ly, 2.3, 0.0, 2.0 * PI); let _ = cr.fill();
        }
    });
    box_in.append(&area);

    let prev = Rc::new(RefCell::new(read_net_bytes()));
    let ac = area.clone();
    Rc::new(move || {
        let (r1, t1) = *prev.borrow(); let (r2, t2) = read_net_bytes(); *prev.borrow_mut() = (r2, t2);
        let dr = r2.saturating_sub(r1);
        let dt = t2.saturating_sub(t1);
        l1.set_text(&format!("↓ {}   ↑ {}", fmt_rate(dr), fmt_rate(dt)));
        {
            let mut b = hist.borrow_mut();
            if !b.is_empty() { b.remove(0); }
            b.push((dr, dt));
            let pk = b.iter().map(|(r, t)| (*r).max(*t)).max().unwrap_or(1024).max(1024);
            l_pk.set_text(&format!("PEAK {}", fmt_rate(pk)));
        }
        ac.queue_draw();
    })
}

pub fn build_analog_clock(box_in: &GtkBox) -> Rc<dyn Fn()> {
    let area = DrawingArea::new(); area.set_content_width(132); area.set_content_height(132);
    area.set_draw_func(|_, cr, w, h| {
        let pal = read_matugen(); let (fg, acc, sec) = (pal.fg_rgb, pal.acc_rgb, pal.sec_rgb);
        let (cx, cy, r) = (w as f64 * 0.5, h as f64 * 0.5, 54.0);
        cr.set_line_cap(gtk4::cairo::LineCap::Round);
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.14); cr.set_line_width(6.0);
        cr.new_sub_path(); cr.arc(cx, cy, r, 0.0, 2.0 * PI); let _ = cr.stroke();
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.55); cr.set_line_width(1.6);
        cr.new_sub_path(); cr.arc(cx, cy, r, 0.0, 2.0 * PI); let _ = cr.stroke();
        for i in 0..12 {
            let a = (i as f64) * PI / 6.0 - PI / 2.0;
            let (r0, r1, lw) = if i % 3 == 0 { (r - 9.0, r - 3.5, 2.0) } else { (r - 6.0, r - 3.5, 1.1) };
            cr.set_source_rgba(if i % 3 == 0 { acc.0 } else { sec.0 }, if i % 3 == 0 { acc.1 } else { sec.1 }, if i % 3 == 0 { acc.2 } else { sec.2 }, 0.85);
            cr.set_line_width(lw);
            cr.move_to(cx + a.cos() * r0, cy + a.sin() * r0); cr.line_to(cx + a.cos() * r1, cy + a.sin() * r1); let _ = cr.stroke();
        }
        if let Ok(dt) = glib::DateTime::now_local() {
            let hr = (dt.hour() % 12) as f64 + dt.minute() as f64 / 60.0;
            let mn = dt.minute() as f64 + dt.second() as f64 / 60.0;
            let sc = dt.second() as f64;
            for (ang, len, lw, col) in [
                (hr * PI / 6.0 - PI / 2.0, 27.0, 3.0, fg),
                (mn * PI / 30.0 - PI / 2.0, 40.0, 2.1, fg),
                (sc * PI / 30.0 - PI / 2.0, 45.0, 1.3, acc),
            ] {
                cr.set_source_rgba(col.0, col.1, col.2, 0.96); cr.set_line_width(lw);
                cr.move_to(cx, cy); cr.line_to(cx + ang.cos() * len, cy + ang.sin() * len); let _ = cr.stroke();
            }
            cr.set_source_rgba(acc.0, acc.1, acc.2, 1.0);
            cr.new_sub_path(); cr.arc(cx, cy, 3.2, 0.0, 2.0 * PI); let _ = cr.fill();
        }
    });
    box_in.append(&area);
    let ac = area.clone();
    Rc::new(move || ac.queue_draw())
}

pub fn build_pomo_widget(box_in: &GtkBox) -> Rc<dyn Fn()> {
    // 0 = 25m Focus, 1 = 5m Short, 2 = 15m Long
    let mode = Rc::new(Cell::new(0u8));
    let total_secs = Rc::new(Cell::new(1500u32));
    let secs = Rc::new(Cell::new(1500u32));
    let run = Rc::new(Cell::new(false));
    let done_count = Rc::new(Cell::new(0u8));

    let area = DrawingArea::new();
    area.set_content_width(220);
    area.set_content_height(162);
    area.set_hexpand(true);

    let draw_pill = |cr: &gtk4::cairo::Context, x: f64, y: f64, w: f64, h: f64| {
        let r = h * 0.5;
        cr.new_sub_path();
        cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
        cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
        cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
        cr.arc(x + r, y + r, r, PI, 1.5 * PI);
        cr.close_path();
    };

    {
        let (mc, tc, sc, rc, dc) = (mode.clone(), total_secs.clone(), secs.clone(), run.clone(), done_count.clone());
        area.set_draw_func(move |_, cr, w, _| {
            let pal = read_matugen();
            let (bg, fg, acc, sec) = (pal.bg_rgb, pal.fg_rgb, pal.acc_rgb, pal.sec_rgb);
            let wf = w as f64;
            let cx = wf * 0.5;
            let col = if mc.get() == 0 { acc } else { sec };
            cr.set_line_cap(gtk4::cairo::LineCap::Round);

            // 1. Top 3 minimal capsule pills: [ 25m ] [ 5m ] [ 15m ]
            let labels = ["25m", "5m", "15m"];
            let pw = 46.0;
            let ph = 20.0;
            let gap = 6.0;
            let start_x = cx - (pw * 3.0 + gap * 2.0) * 0.5;
            cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Bold);
            cr.set_font_size(8.2);
            for (i, lbl) in labels.iter().enumerate() {
                let px = start_x + i as f64 * (pw + gap);
                let py = 2.0;
                let active = mc.get() as usize == i;
                draw_pill(cr, px, py, pw, ph);
                if active {
                    cr.set_source_rgba(col.0, col.1, col.2, 0.96);
                    let _ = cr.fill();
                    cr.set_source_rgba(bg.0, bg.1, bg.2, 1.0);
                } else {
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.08);
                    let _ = cr.fill_preserve();
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.14);
                    cr.set_line_width(1.0);
                    let _ = cr.stroke();
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.78);
                }
                let tx = px + pw * 0.5 - (lbl.len() as f64 * 2.5);
                cr.move_to(tx, py + 13.0);
                let _ = cr.show_text(lbl);
            }

            // 2. Center 270° Zen Glow-Arc Ring
            let cy = 76.0;
            let r = 40.0;
            let a_start = 0.75 * PI;
            let a_span = 1.50 * PI;
            let tot = tc.get().max(1) as f64;
            let frac = (sc.get() as f64 / tot).clamp(0.0, 1.0);

            cr.set_line_width(5.0);
            cr.set_source_rgba(col.0, col.1, col.2, 0.15);
            cr.new_sub_path(); cr.arc(cx, cy, r, a_start, a_start + a_span); let _ = cr.stroke();

            if frac > 0.005 {
                cr.set_line_width(9.5);
                cr.set_source_rgba(col.0, col.1, col.2, 0.16);
                cr.new_sub_path(); cr.arc(cx, cy, r, a_start, a_start + a_span * frac); let _ = cr.stroke();

                cr.set_line_width(5.0);
                cr.set_source_rgba(col.0, col.1, col.2, 0.96);
                cr.new_sub_path(); cr.arc(cx, cy, r, a_start, a_start + a_span * frac); let _ = cr.stroke();

                let end_a = a_start + a_span * frac;
                let (lx, ly) = (cx + end_a.cos() * r, cy + end_a.sin() * r);
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.98);
                cr.new_sub_path(); cr.arc(lx, ly, 2.8, 0.0, 2.0 * PI); let _ = cr.fill();
            }

            // Centered time readout
            let s = sc.get();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.98);
            cr.set_font_size(17.5);
            let t_str = format!("{:02}:{:02}", s / 60, s % 60);
            let dx = if s >= 6000 { -32.0 } else { -26.5 };
            cr.move_to(cx + dx, cy + 4.0);
            let _ = cr.show_text(&t_str);

            // Minimal Zen status label
            let st_txt = if rc.get() {
                if mc.get() == 0 { "ZEN FOCUS" } else { "REST" }
            } else { "PAUSED" };
            cr.set_source_rgba(col.0, col.1, col.2, 0.90);
            cr.set_font_size(7.8);
            cr.move_to(cx - (st_txt.len() as f64 * 2.3), cy + 18.0);
            let _ = cr.show_text(st_txt);

            // Subtle session streak dots
            let done = dc.get() % 4;
            for i in 0..4u8 {
                let d_x = cx - 12.0 + i as f64 * 8.0;
                cr.new_sub_path(); cr.arc(d_x, 121.0, 2.1, 0.0, 2.0 * PI);
                if i < done { cr.set_source_rgba(acc.0, acc.1, acc.2, 0.92); }
                else { cr.set_source_rgba(fg.0, fg.1, fg.2, 0.18); }
                let _ = cr.fill();
            }

            // 3. Bottom pure capsule buttons: [ ▶ Start ]  ( Reset Vector Icon )
            let by = 132.0;
            let bh = 26.0;
            let start_w = 104.0;
            let rst_d = 26.0;
            let total_bw = start_w + 8.0 + rst_d;
            let bx0 = (cx - total_bw * 0.5).round();

            draw_pill(cr, bx0, by, start_w, bh);
            cr.set_source_rgba(col.0, col.1, col.2, 0.96);
            let _ = cr.fill();

            // Crisp vector Play / Pause glyph + centered label
            cr.set_source_rgba(bg.0, bg.1, bg.2, 1.0);
            let b_txt = if rc.get() { "Pause" } else { "Start" };
            cr.set_font_size(9.5);
            let ext = cr.text_extents(b_txt).unwrap();
            let icon_w = 8.0;
            let gap_t = 5.0;
            let group_w = icon_w + gap_t + ext.width();
            let gx = (bx0 + (start_w - group_w) * 0.5).round();
            let gy = by + bh * 0.5;
            if rc.get() {
                cr.rectangle(gx, gy - 4.0, 2.2, 8.0);
                cr.rectangle(gx + 4.2, gy - 4.0, 2.2, 8.0);
                let _ = cr.fill();
            } else {
                cr.new_sub_path();
                cr.move_to(gx, gy - 4.5);
                cr.line_to(gx + 7.0, gy);
                cr.line_to(gx, gy + 4.5);
                cr.close_path();
                let _ = cr.fill();
            }
            cr.move_to((gx + icon_w + gap_t).round(), (gy + ext.height() * 0.5 - 0.5).round());
            let _ = cr.show_text(b_txt);

            // Circular reset capsule with centered vector circular arrow
            let rx = (bx0 + start_w + 8.0).round();
            draw_pill(cr, rx, by, rst_d, bh);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.10);
            let _ = cr.fill_preserve();
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.20);
            cr.set_line_width(1.0);
            let _ = cr.stroke();

            let (rcx, rcy, rr) = (rx + rst_d * 0.5, by + bh * 0.5, 4.8);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92);
            cr.set_line_width(1.55);
            cr.new_sub_path();
            cr.arc(rcx, rcy, rr, -0.35 * PI, 1.35 * PI);
            let _ = cr.stroke();
            // Crisp arrowhead at arc start (-0.35 * PI)
            let ax = rcx + (-0.35 * PI).cos() * rr;
            let ay = rcy + (-0.35 * PI).sin() * rr;
            cr.new_sub_path();
            cr.move_to(ax + 0.5, ay + 0.5);
            cr.line_to(ax - 3.6, ay - 0.4);
            cr.line_to(ax - 0.8, ay - 3.6);
            cr.close_path();
            let _ = cr.fill();
        });
    }
    box_in.append(&area);

    // Direct canvas click handling for the 3 top pills & 2 bottom capsule buttons
    let click = gtk4::GestureClick::new();
    {
        let (mc, tc, sc, rc, ac) = (mode.clone(), total_secs.clone(), secs.clone(), run.clone(), area.clone());
        click.connect_pressed(move |_, _, x, y| {
            let wf = ac.width().max(220) as f64;
            let cx = wf * 0.5;
            if y <= 26.0 {
                let pw = 46.0; let gap = 6.0;
                let start_x = cx - (pw * 3.0 + gap * 2.0) * 0.5;
                for (i, dur) in [1500u32, 300, 900].iter().enumerate() {
                    let px = start_x + i as f64 * (pw + gap);
                    if x >= px && x <= px + pw {
                        rc.set(false); mc.set(i as u8); tc.set(*dur); sc.set(*dur);
                        ac.queue_draw();
                        return;
                    }
                }
            } else if y >= 128.0 {
                let start_w = 104.0; let rst_d = 26.0;
                let bx0 = cx - (start_w + 8.0 + rst_d) * 0.5;
                let rx = bx0 + start_w + 8.0;
                if x >= bx0 && x <= bx0 + start_w {
                    if sc.get() == 0 { sc.set(tc.get()); }
                    rc.set(!rc.get());
                    ac.queue_draw();
                } else if x >= rx && x <= rx + rst_d {
                    rc.set(false);
                    sc.set(tc.get());
                    ac.queue_draw();
                }
            }
        });
    }
    area.add_controller(click);

    // Scroll wheel over ring adjusts minutes (+/- 1m) cleanly without extra buttons
    let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
    {
        let (sc, tc, rc, ac) = (secs.clone(), total_secs.clone(), run.clone(), area.clone());
        scroll.connect_scroll(move |_, _, dy| {
            if !rc.get() {
                let cur = sc.get();
                let next = if dy < 0.0 { (cur + 60).min(7200) } else { cur.saturating_sub(60).max(60) };
                sc.set(next);
                tc.set(next);
                ac.queue_draw();
            }
            glib::Propagation::Stop
        });
    }
    area.add_controller(scroll);

    let ac_u = area;
    Rc::new(move || {
        if run.get() && secs.get() > 0 {
            secs.set(secs.get() - 1);
            if secs.get() == 0 {
                run.set(false);
                if mode.get() == 0 {
                    done_count.set(done_count.get().wrapping_add(1));
                    let _ = std::process::Command::new("notify-send").args(["Zen Focus", "Focus session complete."]).spawn();
                } else {
                    let _ = std::process::Command::new("notify-send").args(["Zen Rest", "Break complete."]).spawn();
                }
            }
        }
        ac_u.queue_draw();
    })
}

pub fn build_simple_cards(th_box: &GtkBox, q_box: &GtkBox, tr_box: &GtkBox) -> Rc<dyn Fn()> {
    let th_area = DrawingArea::new();
    th_area.set_content_width(226);
    th_area.set_content_height(78);
    let th_state = Rc::new(RefCell::new((read_cpu_temp_c(), read_power_details())));
    let th_sc = th_state.clone();
    th_area.set_draw_func(move |_, cr, w, _| {
        let pal = read_matugen();
        let (fg, acc, sec) = (pal.fg_rgb, pal.acc_rgb, pal.sec_rgb);
        let (temp, (bat_opt, ref pwr_txt)) = *th_sc.borrow();
        let wf = w as f64;
        cr.set_line_cap(gtk4::cairo::LineCap::Round);

        cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Bold);
        cr.set_source_rgba(fg.0, fg.1, fg.2, 0.97);
        cr.set_font_size(14.5);
        cr.move_to(2.0, 16.0);
        let _ = cr.show_text(&format!("{:.1}°C", temp));

        let badge = if temp >= 80.0 { "HIGH" } else if temp >= 62.0 { "WARM" } else { "COOL" };
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.95);
        cr.set_font_size(9.2);
        cr.move_to(wf - 34.0, 15.0);
        let _ = cr.show_text(badge);

        let frac = ((temp - 30.0) / 70.0).clamp(0.04, 1.0);
        let bar_w = wf - 6.0;
        let by = 28.0;
        cr.set_line_width(6.0);
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.16);
        cr.move_to(3.0, by); cr.line_to(3.0 + bar_w, by); let _ = cr.stroke();

        let grad = gtk4::cairo::LinearGradient::new(3.0, 0.0, 3.0 + bar_w, 0.0);
        grad.add_color_stop_rgba(0.0, sec.0, sec.1, sec.2, 0.95);
        grad.add_color_stop_rgba(1.0, acc.0, acc.1, acc.2, 0.98);
        let _ = cr.set_source(&grad);
        cr.move_to(3.0, by); cr.line_to(3.0 + bar_w * frac, by); let _ = cr.stroke();

        let mx = 3.0 + bar_w * frac;
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.30);
        cr.new_sub_path(); cr.arc(mx, by, 6.5, 0.0, 2.0 * PI); let _ = cr.fill();
        cr.set_source_rgba(fg.0, fg.1, fg.2, 1.0);
        cr.new_sub_path(); cr.arc(mx, by, 3.2, 0.0, 2.0 * PI); let _ = cr.fill();

        let b_frac = bat_opt.unwrap_or(1.0).clamp(0.0, 1.0);
        let py = 48.0;
        let segs = 12;
        let gap = 3.0;
        let sw = (bar_w - gap * (segs as f64 - 1.0)) / segs as f64;
        let lit = (b_frac * segs as f64).round() as usize;
        for i in 0..segs {
            let sx = 3.0 + i as f64 * (sw + gap);
            if i < lit { cr.set_source_rgba(sec.0, sec.1, sec.2, 0.92); }
            else { cr.set_source_rgba(sec.0, sec.1, sec.2, 0.16); }
            cr.rectangle(sx, py, sw, 5.0);
            let _ = cr.fill();
        }

        cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Normal);
        cr.set_source_rgba(sec.0, sec.1, sec.2, 0.92);
        cr.set_font_size(9.2);
        cr.move_to(2.0, 70.0);
        let _ = cr.show_text(pwr_txt);
    });
    th_box.append(&th_area);

    let quotes = ["Simplicity is the soul of efficiency.", "Make it work, make it right, make it fast.", "Small steps every day build great things.", "Stay curious, keep building, enjoy the flow."];
    let qi = Rc::new(Cell::new(0usize));
    let l_q = Label::new(Some(quotes[0])); l_q.add_css_class("nw-row-txt"); l_q.set_wrap(true); l_q.set_max_width_chars(28); l_q.set_xalign(get_align_x("quote") as f32); l_q.set_justify(if get_align_x("quote") > 0.7 { gtk4::Justification::Right } else if get_align_x("quote") > 0.3 { gtk4::Justification::Center } else { gtk4::Justification::Left });
    let b_q = Button::with_label("Next Quote"); b_q.add_css_class("nw-pill-btn");
    { let (qic, lqc) = (qi.clone(), l_q.clone()); b_q.connect_clicked(move |_| { let n = (qic.get() + 1) % quotes.len(); qic.set(n); lqc.set_text(quotes[n]); }); }
    q_box.append(&l_q); q_box.append(&b_q);

    let l_tr = Label::new(Some(&format!("{} items", count_trash()))); l_tr.add_css_class("nw-row-txt"); l_tr.set_xalign(0.0);
    let b_tr = Button::with_label("Open Trash"); b_tr.add_css_class("nw-pill-btn");
    b_tr.connect_clicked(|_| { let _ = std::process::Command::new("sh").args(["-c", "setsid -f thunar trash:/// >/dev/null 2>&1"]).spawn(); });
    tr_box.append(&l_tr); tr_box.append(&b_tr);

    let tac = th_area.clone();
    Rc::new(move || {
        *th_state.borrow_mut() = (read_cpu_temp_c(), read_power_details());
        tac.queue_draw();
        l_tr.set_text(&format!("{} items", count_trash()));
    })
}

pub fn build_thermal_pulse(box_in: &GtkBox) -> Rc<dyn Fn()> {
    let top_row = GtkBox::new(Orientation::Horizontal, 6);
    let l_now = Label::new(Some("44.0°C")); l_now.add_css_class("nw-row-txt"); l_now.set_xalign(0.0); l_now.set_hexpand(true);
    let l_mm = Label::new(Some("MIN 44°  MAX 44°")); l_mm.add_css_class("nw-app-lbl"); l_mm.set_xalign(1.0);
    top_row.append(&l_now); top_row.append(&l_mm);
    box_in.append(&top_row);

    let init_t = read_cpu_temp_c();
    let hist = Rc::new(RefCell::new(vec![init_t; 32]));
    let area = DrawingArea::new();
    area.set_content_width(226);
    area.set_content_height(56);
    let hc = hist.clone();
    area.set_draw_func(move |_, cr, w, h| {
        let pal = read_matugen();
        let (acc, sec) = (pal.acc_rgb, pal.sec_rgb);
        let (wf, hf) = (w as f64, h as f64);
        cr.set_line_cap(gtk4::cairo::LineCap::Round);

        let buf = hc.borrow();
        let min_t = buf.iter().cloned().fold(f64::INFINITY, f64::min).min(35.0);
        let max_t = buf.iter().cloned().fold(f64::NEG_INFINITY, f64::max).max(min_t + 15.0);
        let span = (max_t - min_t).max(5.0);
        let step = (wf - 8.0) / (buf.len().saturating_sub(1).max(1) as f64);

        let pts: Vec<(f64, f64)> = buf.iter().enumerate().map(|(i, &t)| {
            let x = i as f64 * step;
            let y = hf - (((t - min_t) / span).clamp(0.0, 1.0) * (hf - 10.0)) - 4.0;
            (x, y)
        }).collect();

        let trace = |ps: &[(f64, f64)]| {
            if ps.is_empty() { return; }
            cr.move_to(ps[0].0, ps[0].1);
            for i in 0..ps.len().saturating_sub(1) {
                let (x0, y0) = ps[i];
                let (x1, y1) = ps[i + 1];
                let mx = (x0 + x1) * 0.5;
                cr.curve_to(mx, y0, mx, y1, x1, y1);
            }
        };

        if let (Some(&f), Some(&l)) = (pts.first(), pts.last()) {
            cr.new_path(); trace(&pts);
            cr.line_to(l.0, hf); cr.line_to(f.0, hf); cr.close_path();
            let grad = gtk4::cairo::LinearGradient::new(0.0, 0.0, 0.0, hf);
            grad.add_color_stop_rgba(0.0, acc.0, acc.1, acc.2, 0.34);
            grad.add_color_stop_rgba(1.0, sec.0, sec.1, sec.2, 0.02);
            let _ = cr.set_source(&grad);
            let _ = cr.fill();
        }

        cr.new_path(); trace(&pts);
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.96);
        cr.set_line_width(2.0);
        let _ = cr.stroke();

        if let Some(&(lx, ly)) = pts.last() {
            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.32);
            cr.new_sub_path(); cr.arc(lx, ly, 5.2, 0.0, 2.0 * PI); let _ = cr.fill();
            cr.set_source_rgba(acc.0, acc.1, acc.2, 1.0);
            cr.new_sub_path(); cr.arc(lx, ly, 2.6, 0.0, 2.0 * PI); let _ = cr.fill();
        }
    });
    box_in.append(&area);

    let l_pwr = Label::new(Some(&read_power_details().1));
    l_pwr.add_css_class("nw-app-lbl"); l_pwr.set_xalign(0.0);
    box_in.append(&l_pwr);

    let ac = area.clone();
    Rc::new(move || {
        let t = read_cpu_temp_c();
        let (_, ptxt) = read_power_details();
        let mut b = hist.borrow_mut();
        if !b.is_empty() { b.remove(0); }
        b.push(t);
        let mn = b.iter().cloned().fold(f64::INFINITY, f64::min);
        let mx = b.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        l_now.set_text(&format!("CPU {:.1}°C", t));
        l_mm.set_text(&format!("MIN {:.0}°  MAX {:.0}°", mn, mx));
        l_pwr.set_text(&ptxt);
        ac.queue_draw();
    })
}

pub fn build_digital_and_binary_clocks(dig_box: &GtkBox, bin_box: &GtkBox) -> Rc<dyn Fn()> {
    let dig_area = DrawingArea::new(); dig_area.set_content_width(216); dig_area.set_content_height(78);
    dig_area.set_draw_func(|_, cr, w, _| {
        let pal = read_matugen(); let (fg, acc, sec) = (pal.fg_rgb, pal.acc_rgb, pal.sec_rgb);
        let bf = get_kv("clock_body_font", "JetBrainsMono Nerd Font");
        let is_24 = get_kv("clock_24h", "0") == "1";
        let ax = get_align_x("digital");
        if let Ok(dt) = glib::DateTime::now_local() {
            let hm = dt.format(if is_24 { "%H:%M" } else { "%I:%M" }).map(|s| s.to_string()).unwrap_or_default();
            let ss = dt.format(":%S").map(|s| s.to_string()).unwrap_or_default();
            let ampm = if is_24 { "24H".into() } else { dt.format("%p").map(|s| s.to_string()).unwrap_or_default() };
            let sub = dt.format("%a  •  %d %b %Y").map(|s| s.to_uppercase()).unwrap_or_default();

            cr.select_font_face(&bf, FontSlant::Normal, FontWeight::Bold);
            cr.set_font_size(34.0);
            let hmw = cr.text_extents(&hm).map(|e| e.width()).unwrap_or(105.0);
            let grp_w = hmw + 38.0;
            let x0 = ((w as f64 - grp_w) * ax).max(2.0);

            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.22);
            cr.move_to(x0 + 1.0, 39.0); let _ = cr.show_text(&hm);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.98);
            cr.move_to(x0, 38.0); let _ = cr.show_text(&hm);

            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.96); cr.set_font_size(15.5);
            cr.move_to(x0 + hmw + 6.0, 25.0); let _ = cr.show_text(&ss);
            cr.set_source_rgba(sec.0, sec.1, sec.2, 0.90); cr.set_font_size(9.8);
            cr.move_to(x0 + hmw + 8.0, 38.0); let _ = cr.show_text(&ampm);

            cr.select_font_face(&bf, FontSlant::Normal, FontWeight::Normal); cr.set_font_size(10.0);
            let sw = cr.text_extents(&sub).map(|e| e.width()).unwrap_or(120.0);
            cr.set_source_rgba(sec.0, sec.1, sec.2, 0.92);
            cr.move_to(((w as f64 - sw) * ax).max(2.0), 62.0); let _ = cr.show_text(&sub);
        }
    });
    dig_box.append(&dig_area);

    let bin_area = DrawingArea::new(); bin_area.set_content_width(196); bin_area.set_content_height(102);
    bin_area.set_draw_func(|_, cr, w, _| {
        let pal = read_matugen(); let (acc, sec) = (pal.acc_rgb, pal.sec_rgb);
        let (h, m, s) = glib::DateTime::now_local().map(|d| (d.hour() as u8, d.minute() as u8, d.second() as u8)).unwrap_or((12, 0, 0));
        let digits = [h / 10, h % 10, m / 10, m % 10, s / 10, s % 10];
        let col_w = w as f64 / 6.0;
        for (ci, &d) in digits.iter().enumerate() {
            let cx = col_w * (ci as f64 + 0.5);
            for bit in 0..4 {
                let cy = 13.0 + (3 - bit) as f64 * 18.0;
                if ((d >> bit) & 1) == 1 {
                    cr.set_source_rgba(acc.0, acc.1, acc.2, 0.28); cr.new_sub_path(); cr.arc(cx, cy, 8.2, 0.0, 2.0 * PI); let _ = cr.fill();
                    cr.set_source_rgba(acc.0, acc.1, acc.2, 0.98); cr.new_sub_path(); cr.arc(cx, cy, 5.2, 0.0, 2.0 * PI); let _ = cr.fill();
                } else {
                    cr.set_source_rgba(acc.0, acc.1, acc.2, 0.15); cr.new_sub_path(); cr.arc(cx, cy, 5.0, 0.0, 2.0 * PI); let _ = cr.fill();
                }
            }
        }
        cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Bold); cr.set_font_size(9.5);
        let ts = format!("{:02}:{:02}:{:02}", h, m, s);
        let tw = cr.text_extents(&ts).map(|e| e.width()).unwrap_or(52.0);
        cr.set_source_rgba(sec.0, sec.1, sec.2, 0.92);
        cr.move_to(((w as f64 - tw) * get_align_x("binary")).max(2.0), 94.0); let _ = cr.show_text(&ts);
    });
    bin_box.append(&bin_area);

    let (da, ba) = (dig_area, bin_area);
    Rc::new(move || { if da.is_visible() { da.queue_draw(); } if ba.is_visible() { ba.queue_draw(); } })
}

fn draw_weather_icon(cr: &gtk4::cairo::Context, code: i64, cx: f64, cy: f64, sc: f64, phase: f64, fg: (f64, f64, f64), acc: (f64, f64, f64), sec: (f64, f64, f64)) {
    cr.set_line_cap(gtk4::cairo::LineCap::Round);
    cr.set_line_join(gtk4::cairo::LineJoin::Round);

    let draw_cloud = |ox: f64, oy: f64, s: f64, alpha: f64| {
        cr.new_sub_path();
        cr.arc(cx + ox - 8.5 * s, cy + oy + 2.5 * s, 7.2 * s, 0.5 * PI, 1.5 * PI);
        cr.arc(cx + ox - 2.0 * s, cy + oy - 3.5 * s, 9.2 * s, PI, 2.0 * PI);
        cr.arc(cx + ox + 7.5 * s, cy + oy + 0.5 * s, 7.5 * s, 1.5 * PI, 0.5 * PI);
        cr.close_path();
        cr.set_source_rgba(fg.0, fg.1, fg.2, alpha);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.35);
        cr.set_line_width(1.0 * s.max(0.7));
        let _ = cr.stroke();
    };

    let draw_sun = |ox: f64, oy: f64, s: f64| {
        let glow = 1.0 + 0.05 * (phase * 1.1).sin();
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.16);
        cr.new_sub_path(); cr.arc(cx + ox, cy + oy, 14.5 * s * glow, 0.0, 2.0 * PI); let _ = cr.fill();
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.88);
        cr.set_line_width(1.5 * s.max(0.7));
        for k in 0..8 {
            let a = phase * 0.22 + (k as f64) * (PI / 4.0);
            cr.move_to(cx + ox + a.cos() * 10.8 * s, cy + oy + a.sin() * 10.8 * s);
            cr.line_to(cx + ox + a.cos() * 13.8 * s, cy + oy + a.sin() * 13.8 * s);
            let _ = cr.stroke();
        }
        cr.set_source_rgba(acc.0, acc.1, acc.2, 0.96);
        cr.new_sub_path(); cr.arc(cx + ox, cy + oy, 8.0 * s, 0.0, 2.0 * PI); let _ = cr.fill();
    };

    let glide = (phase * 0.65).sin() * 1.4 * sc;

    match code {
        0 => draw_sun(0.0, 0.0, sc),
        1..=3 => {
            draw_sun(-6.5 * sc, -6.5 * sc, sc * 0.78);
            draw_cloud(glide, 2.5 * sc, sc * 0.95, 0.94);
        }
        45 | 48 => {
            draw_cloud(glide * 0.7, -3.5 * sc, sc * 0.85, 0.78);
            cr.set_line_width(1.5 * sc.max(0.7));
            for (i, dy) in [6.0, 10.2].iter().enumerate() {
                let shift = (phase * 0.75 + i as f64 * 1.4).sin() * 2.0 * sc;
                cr.set_source_rgba(sec.0, sec.1, sec.2, 0.72);
                cr.move_to(cx - 10.0 * sc + shift, cy + dy * sc);
                cr.line_to(cx + 10.0 * sc + shift, cy + dy * sc);
                let _ = cr.stroke();
            }
        }
        51..=67 | 80..=82 => {
            draw_cloud(glide * 0.6, -4.5 * sc, sc * 0.92, 0.93);
            cr.set_line_width(1.5 * sc.max(0.7));
            for (i, dx) in [-6.5, -1.5, 3.5, 8.5].iter().enumerate() {
                let t = ((phase * 1.15 + i as f64 * 0.27) % 1.0 + 1.0) % 1.0;
                let ry = cy + (4.5 + t * 10.5) * sc;
                let rx = cx + dx * sc - t * 3.2 * sc;
                let alpha = (1.0 - (t - 0.5).abs() * 1.7).clamp(0.12, 0.92);
                cr.set_source_rgba(acc.0, acc.1, acc.2, alpha);
                cr.move_to(rx, ry);
                cr.line_to(rx - 2.0 * sc, ry + 4.8 * sc);
                let _ = cr.stroke();
            }
        }
        95..=99 => {
            draw_cloud(glide * 0.6, -5.0 * sc, sc * 0.94, 0.92);
            let pulse = 0.55 + 0.45 * ((phase * 2.2).sin() * 0.5 + 0.5);
            cr.set_source_rgba(acc.0, acc.1, acc.2, pulse);
            cr.new_sub_path();
            cr.move_to(cx + 1.0 * sc, cy + 2.0 * sc);
            cr.line_to(cx - 3.5 * sc, cy + 9.5 * sc);
            cr.line_to(cx + 0.5 * sc, cy + 9.5 * sc);
            cr.line_to(cx - 2.0 * sc, cy + 17.5 * sc);
            cr.line_to(cx + 5.8 * sc, cy + 8.0 * sc);
            cr.line_to(cx + 1.6 * sc, cy + 8.0 * sc);
            cr.close_path();
            let _ = cr.fill();
        }
        71..=77 => {
            draw_cloud(glide * 0.6, -4.5 * sc, sc * 0.92, 0.92);
            for (i, dx) in [-6.5, 0.0, 6.5].iter().enumerate() {
                let t = ((phase * 0.75 + i as f64 * 0.33) % 1.0 + 1.0) % 1.0;
                let sy = cy + (5.0 + t * 11.0) * sc;
                let sx = cx + dx * sc + (phase * 1.2 + i as f64).sin() * 1.5 * sc;
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.88);
                cr.new_sub_path(); cr.arc(sx, sy, 1.5 * sc, 0.0, 2.0 * PI); let _ = cr.fill();
            }
        }
        _ => draw_cloud(glide, 0.0, sc, 0.93),
    }
}

pub fn build_weather_widget(box_in: &GtkBox) -> Rc<dyn Fn()> {
    let report = Arc::new(Mutex::new(load_cached_weather()));
    let syncing = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let phase = Rc::new(Cell::new(0.0f64));

    let top_row = GtkBox::new(Orientation::Horizontal, 6);
    let city_lbl = Label::new(Some(&get_kv("wx_city", "Local Weather").to_uppercase()));
    city_lbl.add_css_class("nw-hdr"); city_lbl.set_xalign(0.0); city_lbl.set_hexpand(true);
    let btn_ref = Button::with_label("↻ Refresh");
    btn_ref.add_css_class("nw-pill-btn");
    top_row.append(&city_lbl); top_row.append(&btn_ref);
    box_in.append(&top_row);

    let area = DrawingArea::new();
    area.set_content_width(256);
    area.set_content_height(132);
    {
        let (rep_c, sync_c, ph_c) = (report.clone(), syncing.clone(), phase.clone());
        area.set_draw_func(move |_, cr, w, _| {
            let pal = read_matugen();
            let (fg, acc, sec) = (pal.fg_rgb, pal.acc_rgb, pal.sec_rgb);
            let r = rep_c.lock().map(|g| g.clone()).unwrap_or_else(|_| load_cached_weather());
            let wf = w as f64;
            let ph = ph_c.get();
            cr.set_line_cap(gtk4::cairo::LineCap::Round);

            draw_weather_icon(cr, r.code, wf - 36.0, 30.0, 1.35, ph, fg, acc, sec);

            cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Bold);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.98);
            cr.set_font_size(24.0);
            cr.move_to(2.0, 26.0);
            let _ = cr.show_text(&format!("{:.1}°C", r.temp));

            cr.set_source_rgba(acc.0, acc.1, acc.2, 0.96);
            cr.set_font_size(10.5);
            cr.move_to(2.0, 44.0);
            let _ = cr.show_text(&r.cond);

            cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Normal);
            cr.set_source_rgba(sec.0, sec.1, sec.2, 0.92);
            cr.set_font_size(9.0);
            cr.move_to(2.0, 61.0);
            let _ = cr.show_text(&format!("Feels {:.0}° • Hum {}% • {:.0} km/h", r.feels, r.hum, r.wind));

            let slot_w = (wf - 8.0) / 3.0;
            for (i, sl) in r.slots.iter().take(3).enumerate() {
                let sx = i as f64 * (slot_w + 4.0);
                let sy = 71.0;
                let sh = 42.0;
                let rad = 8.0;
                cr.new_sub_path();
                cr.arc(sx + slot_w - rad, sy + rad, rad, -PI / 2.0, 0.0);
                cr.arc(sx + slot_w - rad, sy + sh - rad, rad, 0.0, PI / 2.0);
                cr.arc(sx + rad, sy + sh - rad, rad, PI / 2.0, PI);
                cr.arc(sx + rad, sy + rad, rad, PI, 1.5 * PI);
                cr.close_path();
                cr.set_source_rgba(acc.0, acc.1, acc.2, 0.12);
                let _ = cr.fill_preserve();
                cr.set_source_rgba(acc.0, acc.1, acc.2, 0.22);
                cr.set_line_width(1.0);
                let _ = cr.stroke();

                cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Bold);
                cr.set_source_rgba(sec.0, sec.1, sec.2, 0.90);
                cr.set_font_size(8.2);
                cr.move_to(sx + 6.0, sy + 13.0);
                let _ = cr.show_text(&sl.label);

                draw_weather_icon(cr, sl.code, sx + slot_w - 18.0, sy + 16.0, 0.58, ph + i as f64, fg, acc, sec);

                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.96);
                cr.set_font_size(10.5);
                cr.move_to(sx + 6.0, sy + 33.0);
                let _ = cr.show_text(&format!("{:.0}°", sl.temp));
            }

            cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Normal);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.62);
            cr.set_font_size(8.2);
            cr.move_to(2.0, 126.0);
            let st = if sync_c.load(Ordering::Relaxed) { "Syncing from Open-Meteo..." } else { &r.updated };
            let _ = cr.show_text(st);
        });
    }
    box_in.append(&area);

    {
        let (ac_anim, ph_anim) = (area.clone(), phase);
        glib::timeout_add_local(Duration::from_millis(33), move || {
            if ac_anim.is_visible() {
                ph_anim.set(ph_anim.get() + 0.08);
                ac_anim.queue_draw();
            }
            glib::ControlFlow::Continue
        });
    }

    let trigger_sync = {
        let (rep_c, sync_c, br_c, cl_c, ac_c) = (report.clone(), syncing.clone(), btn_ref.clone(), city_lbl.clone(), area.clone());
        Rc::new(move || {
            if sync_c.swap(true, Ordering::Relaxed) { return; }
            br_c.set_label("Syncing...");
            cl_c.set_text(&get_kv("wx_city", "Local Weather").to_uppercase());
            ac_c.queue_draw();
            let (rep_t, sync_t) = (rep_c.clone(), sync_c.clone());
            std::thread::spawn(move || {
                let fresh = refresh_weather_now();
                if let Ok(mut g) = rep_t.lock() { *g = fresh; }
                sync_t.store(false, Ordering::Relaxed);
            });
            let (br_r, cl_r, ac_r, sync_p) = (br_c.clone(), cl_c.clone(), ac_c.clone(), sync_c.clone());
            glib::timeout_add_local(Duration::from_millis(180), move || {
                if !sync_p.load(Ordering::Relaxed) {
                    br_r.set_label("↻ Refresh");
                    cl_r.set_text(&get_kv("wx_city", "Local Weather").to_uppercase());
                    ac_r.queue_draw();
                    return glib::ControlFlow::Break;
                }
                glib::ControlFlow::Continue
            });
        })
    };

    {
        let ts = trigger_sync.clone();
        btn_ref.connect_clicked(move |_| ts());
    }

    let (cl_u, ac_u) = (city_lbl, area);
    Rc::new(move || {
        let cfg_city = get_kv("wx_city", "Local Weather");
        cl_u.set_text(&cfg_city.to_uppercase());
        ac_u.queue_draw();
    })
}
