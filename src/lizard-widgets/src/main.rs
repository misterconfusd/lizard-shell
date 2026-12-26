mod cards;
mod telemetry;
mod theme;
mod widgets_display;
mod widgets_interactive;

use cards::make_widget_win;
use gtk4::{glib, prelude::*, Application, CssProvider, Window};
use gtk4_layer_shell::{Layer, LayerShell};
use std::{cell::Cell, env, fs, os::raw::c_int, rc::Rc, sync::atomic::{AtomicBool, Ordering}, time::{Duration, SystemTime}};
use theme::{cfg_path, get_kv, read_matugen, MatugenPalette};
use widgets_display::*;
use widgets_interactive::*;

static TOGGLE_LAYER: AtomicBool = AtomicBool::new(false);
static REFRESH_WX: AtomicBool = AtomicBool::new(false);
extern "C" fn handle_usr1(_: c_int) { TOGGLE_LAYER.store(true, Ordering::Relaxed); }
extern "C" fn handle_usr2(_: c_int) { REFRESH_WX.store(true, Ordering::Relaxed); }

#[allow(dead_code)]
fn load_pos(key: &str, dx: i32, dy: i32, sw: i32, sh: i32) -> (i32, i32) {
    let cols = 24;
    let rows = 16;
    let cw = (sw as f64) / (cols as f64);
    let ch = (sh as f64) / (rows as f64);
    if let Some((ga, gb)) = get_kv(&format!("{}_grid", key), "").split_once(',') {
        if let (Ok(col), Ok(row)) = (ga.trim().parse::<i32>(), gb.trim().parse::<i32>()) {
            let x = (col.clamp(0, cols - 2) as f64 * cw).round() as i32;
            let y = (row.clamp(0, rows - 2) as f64 * ch).round() as i32;
            return (x.clamp(0, (sw - 80).max(0)), y.clamp(0, (sh - 50).max(0)));
        }
    }
    if let Some((a, b)) = get_kv(&format!("{}_pos", key), "").split_once(',') {
        if let (Ok(x), Ok(y)) = (a.trim().parse::<i32>(), b.trim().parse::<i32>()) {
            let col = ((x as f64) / cw).round() as i32;
            let row = ((y as f64) / ch).round() as i32;
            let gx = (col.clamp(0, cols - 2) as f64 * cw).round() as i32;
            let gy = (row.clamp(0, rows - 2) as f64 * ch).round() as i32;
            return (gx.clamp(0, (sw - 80).max(0)), gy.clamp(0, (sh - 50).max(0)));
        }
    }
    // Scale default 1920x1080 coordinates proportionally to current screen resolution and snap to grid
    let sx = (dx as f64) * (sw as f64) / 1920.0;
    let sy = (dy as f64) * (sh as f64) / 1080.0;
    let col = (sx / cw).round() as i32;
    let row = (sy / ch).round() as i32;
    let gx = (col.clamp(0, cols - 2) as f64 * cw).round() as i32;
    let gy = (row.clamp(0, rows - 2) as f64 * ch).round() as i32;
    (gx.clamp(0, (sw - 80).max(0)), gy.clamp(0, (sh - 50).max(0)))
}

fn base_css(pal: &MatugenPalette) -> String {
    format!(
        "window.nw-win, window.nw-win.background, window.nw-win:focus, drawingarea, drawingarea:focus {{ background: transparent; background-color: transparent; outline: none; box-shadow: none; }}
         .nw-hdr {{ font-size: 8.6pt; font-weight: 700; color: {acc}; letter-spacing: 2px; }}
         .nw-row-txt {{ font-size: 9.2pt; color: {fg}; }}
         .nw-app-tile {{ background: alpha({acc}, 0.14); border: none; border-radius: 14px; padding: 4px; }}
         .nw-app-tile:hover {{ background: alpha({acc}, 0.30); }}
         .nw-app-lbl {{ font-size: 7.8pt; color: {fg}; }}
         
        
        .nw-card {{ box-shadow: none; }} .nw-note-box {{ background: rgba(255, 255, 255, 0.06); border: 1px solid rgba(255, 255, 255, 0.16); border-radius: 12px; }} window.nw-bright-bg .nw-card {{ background-color: rgba(8, 10, 16, 0.34); border-radius: 18px; }}
        .nw-hdr {{ color: {acc}; letter-spacing: 1.3px; font-weight: 800; }}
        .nw-row-txt {{ color: {fg}; }}
        .nw-app-lbl {{ color: alpha({fg}, 0.92); }}
        .nw-pill-btn, .nw-mitem {{ background: {surf}; background-image: none; color: {fg}; border: 1px solid {brd}; border-radius: 9999px; padding: 3px 10px; box-shadow: none; }}
        .nw-pill-btn:hover, .nw-mitem:hover {{ background: {acc}; color: {bg}; border-color: {acc}; }}
        .nw-app-tile {{ background: rgba(255, 255, 255, 0.08); background-image: none; border: 1px solid rgba(255, 255, 255, 0.16); border-radius: 14px; box-shadow: none; }}
        .nw-app-tile:hover {{ background: rgba(255, 255, 255, 0.18); border-color: rgba(255, 255, 255, 0.36); }}
        .nw-calc-disp {{ background: {surf}; color: {fg}; border: 1px solid {brd}; border-radius: 12px; padding: 6px 10px; font-weight: 800; }}
        .nw-calc-btn {{ background: {surf}; background-image: none; color: {fg}; border: 1px solid {brd}; border-radius: 10px; min-height: 28px; box-shadow: none; }}
        .nw-calc-btn:hover {{ background: {brd}; border-color: {acc}; }}
        .nw-note {{ background: rgba(255, 255, 255, 0.08); color: {fg}; border: 1px solid rgba(255, 255, 255, 0.24); border-radius: 10px; padding: 6px; }}
        .nw-pomo-seg {{ background: rgba(255, 255, 255, 0.09); border: 1px solid rgba(255, 255, 255, 0.26); border-radius: 9999px; padding: 2px; }}
window button.nw-pomo-tab {{ min-width: 0; background: transparent; background-image: none; color: {fg}; border: none; border-radius: 9999px; padding: 2px 4px; font-size: 7.6pt; font-weight: 600; min-height: 20px; box-shadow: none; }}
window button.nw-pomo-tab:hover {{ background: alpha({acc}, 0.16); }}
window button.nw-pomo-tab.active {{ background: {acc}; background-image: none; color: {bg}; }}
window entry.nw-pomo-entry {{ min-width: 0; background: alpha({acc}, 0.12); background-image: none; color: {fg}; border: 1px solid alpha({acc}, 0.30); border-radius: 9999px; padding: 2px 8px; font-size: 8.4pt; font-weight: 700; min-height: 22px; box-shadow: none; }}
window button.nw-pomo-step {{ min-width: 0; background: alpha({acc}, 0.12); background-image: none; color: {acc}; border: 1px solid alpha({acc}, 0.26); border-radius: 9999px; padding: 0 6px; font-size: 7.8pt; font-weight: 700; min-height: 24px; box-shadow: none; }}
window button.nw-pomo-step:hover {{ background: alpha({acc}, 0.24); }}
window button.nw-pomo-primary {{ min-width: 0; background: {acc}; background-image: none; color: {bg}; border: none; border-radius: 9999px; padding: 0 10px; font-size: 8.4pt; font-weight: 700; min-height: 24px; box-shadow: 0 2px 8px alpha({acc}, 0.35); }}
window button.nw-pomo-primary:hover {{ background: alpha({acc}, 0.88); }}
.nw-pill-btn {{ background: rgba(255, 255, 255, 0.11); background-image: linear-gradient(180deg, rgba(255,255,255,0.16), rgba(255,255,255,0.04)); color: {fg}; border: 1px solid rgba(255, 255, 255, 0.32); border-radius: 9999px; padding: 2px 10px; min-height: 22px; font-size: 8.2pt; }}
         .nw-calc-disp {{ background: rgba(255, 255, 255, 0.06); border: 1px solid rgba(255, 255, 255, 0.16); border-radius: 11px; padding: 3px 10px; }} .nw-calc-expr {{ color: alpha({fg}, 0.55); font-size: 7.4pt; font-weight: 600; }} .nw-calc-val {{ color: {fg}; font-size: 13pt; font-weight: 800; }}
         .nw-calc-btn {{ min-width: 0; min-height: 26px; padding: 0; border-radius: 9px; font-size: 8.8pt; font-weight: 700; background-image: none; box-shadow: none; }} .nw-calc-num {{ background: rgba(255, 255, 255, 0.08); color: {fg}; border: 1px solid rgba(255, 255, 255, 0.14); }} .nw-calc-num:hover {{ background: rgba(255, 255, 255, 0.16); }} .nw-calc-fn {{ background: rgba(255, 255, 255, 0.14); color: {fg}; border: 1px solid rgba(255, 255, 255, 0.22); }} .nw-calc-fn:hover {{ background: rgba(255, 255, 255, 0.24); }} .nw-calc-op {{ background: alpha({acc}, 0.22); color: {acc}; border: 1px solid alpha({acc}, 0.36); }} .nw-calc-op:hover {{ background: alpha({acc}, 0.35); }} .nw-calc-eq {{ background: {acc}; color: {bg}; border: none; }} .nw-calc-eq:hover {{ background: alpha({acc}, 0.88); }}
         .nw-calc-btn:hover {{ background: alpha({acc}, 0.32); }}
         .nw-card scrolledwindow, .nw-card viewport {{ background: transparent; background-color: transparent; }} textview.nw-note, textview.nw-note:focus {{ background: rgba(255, 255, 255, 0.08); background-color: rgba(255, 255, 255, 0.08); border: 1px solid rgba(255, 255, 255, 0.20); border-radius: 10px; color: {fg}; font-size: 9.2pt; outline: none; }} textview.nw-note text {{ background: transparent; background-color: transparent; color: {fg}; }}
         textview.nw-note text selection {{ background-color: alpha({acc}, 0.35); color: {fg}; }}
         scrolledwindow.nw-note-sc, scrolledwindow.nw-note-sc viewport {{ background: rgba(255, 255, 255, 0.08); background-image: none; border: 1px solid rgba(255, 255, 255, 0.20); border-radius: 10px; }} textview.nw-note, textview.nw-note:focus {{ background: transparent; background-color: transparent; background-image: none; color: {fg}; padding: 6px; font-size: 9.2pt; outline: none; }} window.nw-win textview.nw-note, window.nw-win textview.nw-note text, window.nw-win textview.nw-note > text, window.nw-win .view {{ background: rgba(255, 255, 255, 0.06); background-color: rgba(255, 255, 255, 0.06); background-image: none; color: {fg}; }} .nw-mitem {{ background: transparent; color: {fg}; border: none; border-radius: 8px; padding: 3px 8px; min-height: 22px; font-size: 8.5pt; }}",
        bg = pal.bg_hex, surf = pal.surf_hex, brd = pal.brd_hex, fg = pal.fg_hex, acc = pal.acc_hex
    ) + if get_kv("widget_glow", "0") == "1" { format!("\n.nw-card {{ box-shadow: 0 4px 18px alpha({}, 0.16), inset 0 0 0 1px alpha({}, 0.14); }}", pal.acc_hex, pal.acc_hex) } else { String::new() }.as_str()
}

fn main() {
    unsafe {
        libc::signal(libc::SIGCHLD, libc::SIG_IGN);
    }

    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handle_usr1 as *const () as usize;
        sa.sa_flags = 0;
        libc::sigaction(libc::SIGUSR1, &sa, std::ptr::null_mut());
        let mut sa2: libc::sigaction = std::mem::zeroed();
        sa2.sa_sigaction = handle_usr2 as *const () as usize;
        libc::sigaction(libc::SIGUSR2, &sa2, std::ptr::null_mut());
    }
    let app = Application::builder().application_id("org.niri.widgets").build();
    app.connect_activate(|app| {
        let (mut sw, mut sh) = (1366, 768);
        let prov = CssProvider::new();
        if let Some(d) = gtk4::gdk::Display::default() {
            if let Some(m) = d.monitors().item(0).and_downcast::<gtk4::gdk::Monitor>() {
                let g = m.geometry(); if g.width() > 0 && g.height() > 0 { sw = g.width(); sh = g.height(); }
            }
            prov.load_from_data(&base_css(&read_matugen()));
            gtk4::style_context_add_provider_for_display(&d, &prov, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }

        let specs: &[(&str, &str, i32, i32, i32, i32, bool)] = &[
            ("mond", "", 420, 20, 420, 155, false),
            ("media", "NOW PLAYING", 420, 560, 290, 120, false),
            ("sys", "SYSTEM RINGS", 420, 200, 270, 105, false),
            ("net", "NETWORK TRAFFIC", 20, 20, 235, 95, false),
            ("cal", "CALENDAR", 1620, 20, 280, 235, false),
            ("greet", "WELCOME", 420, 460, 270, 82, false),
            ("trash", "TRASH BIN", 20, 145, 175, 95, false),
            ("pomo", "FOCUS TIMER", 20, 270, 220, 115, false),
            ("analog", "ANALOG CLOCK", 1420, 20, 175, 165, false),
            ("quote", "DAILY QUOTE", 420, 335, 290, 105, false),
            ("thermals", "THERMALS & POWER", 1360, 580, 235, 105, false),
            ("note", "SCRATCHPAD", 1620, 760, 280, 175, true),
            ("apps", "APPS FOLDER", 20, 420, 240, 245, false),
            ("contacts", "CONTACTS & MAIL", 1340, 760, 260, 175, true),
            ("calc", "CALCULATOR", 1360, 215, 235, 210, false),
            ("digital", "DIGITAL CLOCK", 730, 200, 220, 100, false),
            ("binary", "BINARY CLOCK", 1640, 285, 235, 125, false),
            ("sys_orbit", "ORBIT RINGS", 1620, 445, 280, 140, false),
            ("thermals_pulse", "THERMAL PULSE", 1360, 455, 250, 115, false),
            ("weather", "WEATHER STATION", 730, 335, 285, 195, false),
        ];

        let scale_w = (sw as f64) / 1920.0;
        let scale_h = (sh as f64) / 1080.0;
        let cols = 32;
        let rows = 24;
        let cw = (sw.max(1) as f64) / (cols as f64);
        let ch = (sh.max(1) as f64) / (rows as f64);

        let mut wins: Vec<(String, Window, Rc<dyn Fn()>)> = Vec::with_capacity(specs.len());
        let mut boxes = Vec::with_capacity(specs.len());
        let mut card_widths: Vec<i32> = Vec::with_capacity(specs.len());

        for &(k, title, _dx, _dy, we, he, inter) in specs {
            let nat_w = ((we as f64) * scale_w).round() as i32;
            let (w, bx, rf) = make_widget_win(app, k, title, 0, 0, nat_w, he, sw, sh, inter);
            wins.push((k.to_string(), w, rf));
            boxes.push(bx);
            card_widths.push(nat_w);
        }

        let u_mond = build_mond_clock(&boxes[0]);
        let u_media = build_media_widget(&boxes[1]);
        let u_sys = build_sys_rings(&boxes[2]);
        let u_net = build_net_widget(&boxes[3]);
        let u_cal_gr = build_cal_and_greet(&boxes[4], &boxes[5]);
        let u_simple = build_simple_cards(&boxes[10], &boxes[9], &boxes[6]);
        let u_pomo = build_pomo_widget(&boxes[7]);
        let u_analog = build_analog_clock(&boxes[8]);
        build_note_widget(&boxes[11]);
        build_apps_widget(&boxes[12]);
        build_contacts_and_calc(&boxes[13], &boxes[14]);
        let u_clocks = build_digital_and_binary_clocks(&boxes[15], &boxes[16]);
        let u_orbit = build_sys_orbit(&boxes[17]);
        let u_tpulse = build_thermal_pulse(&boxes[18]);
        let u_weather = build_weather_widget(&boxes[19]);

        // Dynamic grid layout engine: places each visible widget at its saved/scaled grid cell and dynamically reflows collisions
        let reflow_grid = {
            let wins_c = wins.clone();
            let widths_c = card_widths.clone();
            move || {
                let mut placed: Vec<(i32, i32, i32, i32)> = Vec::new();
                let gap = 12;
                let top_safe = 14;
                let bot_safe = (sh - 58).max(260);

                let collides = |x: i32, y: i32, w: i32, h: i32, list: &[(i32, i32, i32, i32)]| -> bool {
                    for &(px, py, pw, ph) in list {
                        if x < px + pw + gap && x + w + gap > px && y < py + ph + gap && y + h + gap > py {
                            return true;
                        }
                    }
                    false
                };

                for (idx, (k, w, rf)) in wins_c.iter().enumerate() {
                    let vis = get_kv(k, "1") != "0";
                    if !vis {
                        if w.is_visible() { w.set_visible(false); }
                        continue;
                    }
                    let w_card = widths_c[idx];
                    let (_, nat_h, _, _) = w.measure(gtk4::Orientation::Vertical, w_card + 52);
                    let h_card = (nat_h - 52).max(48);

                    // Target position from saved <key>_grid or proportional default
                    let (mut cx, mut cy) = if let Some((gs, rs)) = get_kv(&format!("{}_grid", k), "").split_once(',') {
                        if let (Ok(gc), Ok(gr)) = (gs.trim().parse::<i32>(), rs.trim().parse::<i32>()) {
                            (((gc as f64) * cw).round() as i32, ((gr as f64) * ch).round() as i32)
                        } else {
                            (((specs[idx].2 as f64) * scale_w).round() as i32, ((specs[idx].3 as f64) * scale_h).round() as i32)
                        }
                    } else {
                        (((specs[idx].2 as f64) * scale_w).round() as i32, ((specs[idx].3 as f64) * scale_h).round() as i32)
                    };

                    cx = cx.clamp(14, (sw - w_card - 14).max(14));
                    cy = cy.clamp(top_safe, (bot_safe - h_card).max(top_safe));

                    if collides(cx, cy, w_card, h_card, &placed) {
                        let pref_c = ((cx as f64) / cw).round() as i32;
                        let pref_r = ((cy as f64) / ch).round() as i32;
                        let mut best: Option<(i32, i32, i32)> = None;
                        for r in 0..rows {
                            let gy = ((r as f64) * ch).round() as i32;
                            if gy < top_safe || gy + h_card > bot_safe { continue; }
                            for c in 0..cols {
                                let gx = ((c as f64) * cw).round() as i32;
                                if gx < 14 || gx + w_card > sw - 14 { continue; }
                                if !collides(gx, gy, w_card, h_card, &placed) {
                                    let dist = (c - pref_c).abs() * 2 + (r - pref_r).abs();
                                    if best.map(|(_, _, bd)| dist < bd).unwrap_or(true) {
                                        best = Some((gx, gy, dist));
                                    }
                                }
                            }
                        }
                        if let Some((bx_pos, by_pos, _)) = best {
                            cx = bx_pos;
                            cy = by_pos;
                        }
                    }

                    placed.push((cx, cy, w_card, h_card));
                    let win_x = (cx - 26).max(0);
                    let win_y = (cy - 26).max(0);
                    w.set_margin(gtk4_layer_shell::Edge::Left, win_x);
                    w.set_margin(gtk4_layer_shell::Edge::Top, win_y);
                    if !w.is_visible() { w.present(); }
                    rf();
                }
            }
        };

        reflow_grid();

        let is_top = Rc::new(Cell::new(false));
        let last_cfg = Rc::new(Cell::new(fs::metadata(cfg_path()).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH)));
        let last_mat = Rc::new(Cell::new(SystemTime::UNIX_EPOCH));
        let mat_p = format!("{}/.config/lizard-shell/colors.css", env::var("HOME").unwrap_or_default());
        let tick = Rc::new(Cell::new(0u32));

        glib::timeout_add_local(Duration::from_millis(1000), move || {
            if REFRESH_WX.swap(false, Ordering::Relaxed) { u_weather(); }
            if TOGGLE_LAYER.swap(false, Ordering::Relaxed) {
                let top = !is_top.get(); is_top.set(top);
                let lyr = if top { Layer::Overlay } else { Layer::Bottom };
                for (_, w, _) in &wins { w.set_layer(lyr); }
            }
            let c_mt = fs::metadata(cfg_path()).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            let m_mt = fs::metadata(&mat_p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            if c_mt != last_cfg.get() || m_mt != last_mat.get() {
                last_cfg.set(c_mt); last_mat.set(m_mt);
                prov.load_from_data(&base_css(&read_matugen()));
                let mut vis_changed = false;
                for (k, w, rf) in &wins {
                    let vis = get_kv(k, "1") != "0";
                    if vis != w.is_visible() {
                        vis_changed = true;
                        if vis { w.present(); } else { w.set_visible(false); }
                    }
                    if vis { rf(); }
                }
                if vis_changed { reflow_grid(); }
            }
            let n = tick.get().wrapping_add(1); tick.set(n);
                if wins[0].1.is_visible() { u_mond(); }
                if wins[1].1.is_visible() { u_media(); }
                if wins[2].1.is_visible() { u_sys(); }
                if wins[3].1.is_visible() { u_net(); }
                if wins[4].1.is_visible() || wins[5].1.is_visible() { u_cal_gr(); }
                if wins[6].1.is_visible() || wins[9].1.is_visible() || wins[10].1.is_visible() { u_simple(); }
                if wins[7].1.is_visible() { u_pomo(); }
                if wins[8].1.is_visible() { u_analog(); }
                if wins[15].1.is_visible() || wins[16].1.is_visible() { u_clocks(); }
                if wins[17].1.is_visible() { u_orbit(); }
                if wins[18].1.is_visible() { u_tpulse(); }
                if wins[19].1.is_visible() { u_weather(); }
            if n % 60 == 0 { unsafe { libc::malloc_trim(0); } }
            glib::ControlFlow::Continue
        });
    });
    app.run();
}
