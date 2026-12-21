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

fn load_pos(key: &str, dx: i32, dy: i32, sw: i32, sh: i32) -> (i32, i32) {
    if let Some((a, b)) = get_kv(&format!("{}_pos", key), "").split_once(',') {
        if let (Ok(x), Ok(y)) = (a.trim().parse::<i32>(), b.trim().parse::<i32>()) {
            return (x.clamp(0, (sw - 80).max(0)), y.clamp(0, (sh - 50).max(0)));
        }
    }
    (dx, dy)
}

fn base_css(pal: &MatugenPalette) -> String {
    format!(
        "window.nw-win, window.nw-win.background, window.nw-win:focus, drawingarea, drawingarea:focus {{ background: transparent; background-color: transparent; outline: none; box-shadow: none; }}
         .nw-hdr {{ font-size: 8.6pt; font-weight: 700; color: {acc}; letter-spacing: 2px; }}
         .nw-row-txt {{ font-size: 9.2pt; color: {fg}; }}
         .nw-app-tile {{ background: alpha({acc}, 0.14); border: none; border-radius: 14px; padding: 4px; }}
         .nw-app-tile:hover {{ background: alpha({acc}, 0.30); }}
         .nw-app-lbl {{ font-size: 7.8pt; color: {fg}; }}
         
        
        .nw-card {{ box-shadow: none; }}
        .nw-hdr {{ color: {acc}; letter-spacing: 1.3px; font-weight: 800; }}
        .nw-row-txt {{ color: {fg}; }}
        .nw-app-lbl {{ color: alpha({fg}, 0.72); }}
        .nw-pill-btn, .nw-mitem {{ background: alpha({acc}, 0.12); background-image: none; color: {fg}; border: 1px solid alpha({acc}, 0.28); border-radius: 9999px; padding: 3px 10px; box-shadow: 0 1px 6px alpha({acc}, 0.16); }}
        .nw-pill-btn:hover, .nw-mitem:hover {{ background: alpha({acc}, 0.24); border-color: {acc}; }}
        .nw-app-tile {{ background: alpha({acc}, 0.09); background-image: none; border: 1px solid alpha({acc}, 0.22); border-radius: 14px; box-shadow: 0 2px 8px alpha({acc}, 0.12); }}
        .nw-app-tile:hover {{ background: alpha({acc}, 0.22); border-color: {acc}; }}
        .nw-calc-disp {{ background: alpha({acc}, 0.10); color: {fg}; border: 1px solid alpha({acc}, 0.24); border-radius: 12px; padding: 6px 10px; font-weight: 800; }}
        .nw-calc-btn {{ background: alpha({acc}, 0.11); background-image: none; color: {fg}; border: 1px solid alpha({acc}, 0.22); border-radius: 10px; min-height: 28px; box-shadow: none; }}
        .nw-calc-btn:hover {{ background: alpha({acc}, 0.25); border-color: {acc}; }}
        .nw-note {{ background: alpha({acc}, 0.07); color: {fg}; border-radius: 10px; padding: 6px; }}
        .nw-pomo-seg {{ background: alpha({acc}, 0.09); border: 1px solid alpha({acc}, 0.20); border-radius: 9999px; padding: 2px; }}
window button.nw-pomo-tab {{ min-width: 0; background: transparent; background-image: none; color: {fg}; border: none; border-radius: 9999px; padding: 2px 4px; font-size: 7.6pt; font-weight: 600; min-height: 20px; box-shadow: none; }}
window button.nw-pomo-tab:hover {{ background: alpha({acc}, 0.16); }}
window button.nw-pomo-tab.active {{ background: {acc}; background-image: none; color: {bg}; }}
window entry.nw-pomo-entry {{ min-width: 0; background: alpha({acc}, 0.12); background-image: none; color: {fg}; border: 1px solid alpha({acc}, 0.30); border-radius: 9999px; padding: 2px 8px; font-size: 8.4pt; font-weight: 700; min-height: 22px; box-shadow: none; }}
window button.nw-pomo-step {{ min-width: 0; background: alpha({acc}, 0.12); background-image: none; color: {acc}; border: 1px solid alpha({acc}, 0.26); border-radius: 9999px; padding: 0 6px; font-size: 7.8pt; font-weight: 700; min-height: 24px; box-shadow: none; }}
window button.nw-pomo-step:hover {{ background: alpha({acc}, 0.24); }}
window button.nw-pomo-primary {{ min-width: 0; background: {acc}; background-image: none; color: {bg}; border: none; border-radius: 9999px; padding: 0 10px; font-size: 8.4pt; font-weight: 700; min-height: 24px; box-shadow: 0 2px 8px alpha({acc}, 0.35); }}
window button.nw-pomo-primary:hover {{ background: alpha({acc}, 0.88); }}
.nw-pill-btn {{ background: alpha({acc}, 0.20); color: {fg}; border: none; border-radius: 8px; padding: 2px 8px; min-height: 22px; font-size: 8.2pt; }}
         .nw-calc-disp {{ background: alpha({bg}, 0.55); color: {fg}; border-radius: 10px; padding: 6px 10px; font-size: 12pt; font-weight: 700; }}
         .nw-calc-btn {{ background: alpha({acc}, 0.16); color: {fg}; border: none; border-radius: 9px; font-weight: 700; }}
         .nw-calc-btn:hover {{ background: alpha({acc}, 0.32); }}
         textview.nw-note, textview.nw-note text, textview.nw-note:focus {{ background: transparent; background-color: transparent; color: {fg}; font-size: 9.2pt; outline: none; }}
         textview.nw-note text selection {{ background-color: alpha({acc}, 0.35); color: {fg}; }}
         .nw-mitem {{ background: transparent; color: {fg}; border: none; border-radius: 8px; padding: 3px 8px; min-height: 22px; font-size: 8.5pt; }}",
        bg = pal.bg_hex, fg = pal.fg_hex, acc = pal.acc_hex
    ) + if get_kv("widget_glow", "0") == "1" { format!("\n.nw-card {{ box-shadow: 0 4px 18px alpha({}, 0.16), inset 0 0 0 1px alpha({}, 0.14); }}", pal.acc_hex, pal.acc_hex) } else { String::new() }.as_str()
}

fn main() {
    unsafe {
        if std::env::var_os("GSK_RENDERER").is_none() {
            std::env::set_var("GSK_RENDERER", "cairo");
        }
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
            ("mond", "", (sw / 2 - 210).max(20), 20, 420, 155, false),
            ("media", "NOW PLAYING", 20, (sh - 180).max(20), 300, 130, false),
            ("sys", "SYSTEM RINGS", (sw - 280).max(20), 20, 260, 100, false),
            ("net", "NETWORK TRAFFIC", 20, 20, 220, 80, false),
            ("cal", "CALENDAR", (sw - 290).max(20), 130, 270, 240, false),
            ("greet", "WELCOME", (sw / 2 - 150).max(20), (sh - 115).max(20), 280, 80, false),
            ("trash", "TRASH BIN", 260, 20, 150, 95, false),
            ("pomo", "FOCUS TIMER", 20, 110, 210, 105, false),
            ("analog", "ANALOG CLOCK", (sw - 450).max(20), 20, 145, 145, false),
            ("quote", "DAILY QUOTE", (sw / 2 - 145).max(20), 190, 290, 100, false),
            ("thermals", "THERMALS & POWER", (sw - 510).max(20), 380, 210, 95, false),
            ("note", "SCRATCHPAD", (sw - 300).max(20), (sh - 220).max(20), 280, 175, true),
            ("apps", "APPS FOLDER", 20, 240, 234, 240, false),
            ("contacts", "CONTACTS & MAIL", (sw - 570).max(20), (sh - 220).max(20), 260, 175, true),
            ("calc", "CALCULATOR", (sw - 510).max(20), 180, 210, 215, false),
            ("digital", "DIGITAL CLOCK", (sw / 2 - 105).max(20), 305, 220, 95, false),
            ("binary", "BINARY CLOCK", (sw - 450).max(20), 185, 200, 120, false),
            ("sys_orbit", "ORBIT RINGS", (sw - 280).max(20), 395, 260, 130, false),
            ("thermals_pulse", "THERMAL PULSE", (sw - 530).max(20), 495, 250, 125, false),
            ("weather", "WEATHER STATION", 260, 125, 280, 188, false),
        ];

        let mut wins: Vec<(String, Window, Rc<dyn Fn()>)> = Vec::with_capacity(specs.len());
        let mut boxes = Vec::with_capacity(specs.len());
        for &(k, title, dx, dy, we, he, inter) in specs {
            let (ix, iy) = load_pos(k, dx, dy, sw, sh);
            let (w, bx, rf) = make_widget_win(app, k, title, ix, iy, we, he, sw, sh, inter);
            if get_kv(k, "1") != "0" { w.present(); }
            wins.push((k.to_string(), w, rf));
            boxes.push(bx);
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

        let is_top = Rc::new(Cell::new(false));
        let last_cfg = Rc::new(Cell::new(SystemTime::UNIX_EPOCH));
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
                for (k, w, rf) in &wins {
                    let vis = get_kv(k, "1") != "0";
                    if vis != w.is_visible() { if vis { w.present(); } else { w.set_visible(false); } }
                    if vis { rf(); }
                }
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
