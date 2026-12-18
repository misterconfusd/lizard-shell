mod draw;
mod particles;
mod popups;
mod telemetry;
mod theme;
mod widgets_extra;

use draw::PAD;
use glib::ControlFlow;
use gtk4::{glib, prelude::*, Application, CssProvider, DrawingArea, Fixed, Overlay, Window};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use particles::ParticleField;
use std::{
    cell::{Cell, RefCell}, env, fs,
    os::raw::c_int,
    process::Command, rc::Rc, thread,
    sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex},
    time::{Duration, SystemTime},
};
use telemetry::*;
use theme::{cfg_path, get_kv, load_clock_cfg, load_style, read_matugen, set_kv, MatugenPalette};

static TOGGLE_LAYER: AtomicBool = AtomicBool::new(false);
extern "C" fn handle_usr1(_: c_int) { TOGGLE_LAYER.store(true, Ordering::Relaxed); }

fn load_pos(key: &str, dx: i32, dy: i32, sw: i32, sh: i32) -> (i32, i32) {
    let v = get_kv(key, "");
    if let Some((a, b)) = v.split_once(',') {
        if let (Ok(x), Ok(y)) = (a.trim().parse::<i32>(), b.trim().parse::<i32>()) {
            return (x.clamp(0, (sw - 80).max(0)), y.clamp(0, (sh - 50).max(0)));
        }
    }
    (dx, dy)
}

fn build_base_css(pal: &MatugenPalette) -> String {
    let op: f64 = get_kv("opacity", "0.86").parse().unwrap_or(0.86);
    let rad: f64 = get_kv("radius", "18").parse().unwrap_or(18.0);
    let bw: f64 = get_kv("border_w", "1.1").parse().unwrap_or(1.1);
    let ba: f64 = get_kv("border_a", "0.30").parse().unwrap_or(0.30);
    format!(
        "window.nw-win, window.nw-win.background, window.nw-win:focus, drawingarea, drawingarea:focus {{ background: transparent; background-color: transparent; outline: none; box-shadow: none; }}
         .nw-card {{ background-color: alpha({bg}, {op}); border: {bw}px solid alpha({acc}, {ba}); border-radius: {rad}px; padding: 12px 14px; }}
         .nw-hdr {{ font-size: 8.8pt; font-weight: 700; color: {acc}; letter-spacing: 2px; }}
         .nw-app-tile {{ background: alpha({acc}, 0.14); border: none; border-radius: 14px; padding: 4px; }}
         .nw-app-tile:hover {{ background: alpha({acc}, 0.30); }}
         .nw-app-lbl {{ font-size: 7.8pt; color: {fg}; }}
         .nw-pill-btn {{ background: alpha({acc}, 0.20); color: {fg}; border: none; border-radius: 8px; padding: 2px 8px; min-height: 22px; font-size: 8.2pt; }}
         .nw-calc-disp {{ background: alpha({bg}, 0.6); color: {fg}; border-radius: 10px; padding: 6px 10px; font-size: 13pt; font-weight: 700; }}
         .nw-calc-btn {{ background: alpha({acc}, 0.16); color: {fg}; border: none; border-radius: 9px; font-weight: 700; }}
         .nw-calc-btn:hover {{ background: alpha({acc}, 0.32); }}
         textview.nw-note, textview.nw-note text, textview.nw-note:focus {{ background: transparent; background-color: transparent; color: {fg}; font-size: 9.2pt; outline: none; }}
         textview.nw-note text selection {{ background-color: alpha({acc}, 0.35); color: {fg}; }}
         .nw-mitem {{ background: transparent; color: {fg}; border: none; border-radius: 8px; padding: 4px 10px; min-height: 24px; font-size: 8.6pt; }}",
        bg = pal.bg_hex, fg = pal.fg_hex, acc = pal.acc_hex, op = op, bw = bw, ba = ba, rad = rad
    )
}

fn count_trash_items() -> usize {
    let p = format!("{}/.local/share/Trash/files", env::var("HOME").unwrap_or_default());
    fs::read_dir(p).map(|rd| rd.count()).unwrap_or(0)
}

fn default_greeting() -> String {
    let h = glib::DateTime::now_local().map(|d| d.hour()).unwrap_or(12);
    if h < 12 { "GOOD MORNING!".into() } else if h < 18 { "GOOD AFTERNOON!".into() } else { "GOOD EVENING!".into() }
}

fn main() {
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handle_usr1 as *const () as usize;
        sa.sa_flags = 0;
        libc::sigaction(libc::SIGUSR1, &sa, std::ptr::null_mut());
    }
    let app = Application::builder().application_id("org.niri.widgets").build();
    app.connect_activate(|app| {
        let pal = Rc::new(RefCell::new(read_matugen()));
        let (mut sw, mut sh) = (1366, 768);
        let base_prov = CssProvider::new();
        if let Some(d) = gtk4::gdk::Display::default() {
            if let Some(mon) = d.monitors().item(0).and_downcast::<gtk4::gdk::Monitor>() {
                let g = mon.geometry(); if g.width() > 0 && g.height() > 0 { sw = g.width(); sh = g.height(); }
            }
            base_prov.load_from_data(&build_base_css(&pal.borrow()));
            gtk4::style_context_add_provider_for_display(&d, &base_prov, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }

        let win = Window::builder().application(app).decorated(false).resizable(false).build();
        win.add_css_class("nw-win"); win.init_layer_shell(); win.set_layer(Layer::Bottom);
        win.set_namespace("niri-widgets"); win.set_keyboard_mode(KeyboardMode::None);
        for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] { win.set_anchor(e, true); }

        let defaults = [
            ("mond", "Mond Clock & Weather", ((sw / 2 - 210).max(20), 24), (420, 155)),
            ("media", "Now Playing & Spectrum", (20, (sh - 200).max(20)), (310, 140)),
            ("sys", "System Rings", ((sw - 280).max(20), 20), (260, 98)),
            ("net", "Network & Uptime", (20, 20), (225, 76)),
            ("cal", "Calendar & Events", ((sw - 290).max(20), 135), (270, 210)),
            ("greet", "Greeting Card", ((sw / 2 - 155).max(20), (sh - 125).max(20)), (310, 84)),
            ("comp", "Compass", (265, 20), (120, 120)),
            ("trash", "Recycle Bin", (405, 20), (130, 120)),
        ];

        let snap_flag = Rc::new(Cell::new(get_kv("snap", "1") != "0"));
        let wobble_flag = Rc::new(Cell::new(get_kv("wobble", "1") != "0"));
        let wobble_str = Rc::new(Cell::new(get_kv("wobble_strength", "1.0").parse().unwrap_or(1.0f64)));
        let clock_cfg = Rc::new(RefCell::new(load_clock_cfg()));
        let c24_flag = Rc::new(Cell::new(get_kv("clock_24h", "0") == "1"));
        let anim_mode = Rc::new(Cell::new(get_kv("anim", "0").parse::<u8>().unwrap_or(0)));
        let custom_greet = Rc::new(RefCell::new(get_kv("greet_text", "")));
        let clock_tag = Rc::new(RefCell::new(get_kv("clock_tag", "UDAGAMA • HILL COUNTRY")));
        let styles = Rc::new(RefCell::new([
            load_style("mond"), load_style("media"), load_style("sys"), load_style("net"),
            load_style("cal"), load_style("greet"), load_style("comp"), load_style("trash"),
        ]));

        let (nx, ny) = load_pos("note_pos", (sw - 300).max(20), (sh - 230).max(20), sw, sh);
        let w_note = widgets_extra::make_card_win(app, "note_pos", nx, ny, sw, sh, 280, 175, snap_flag.clone(), true);
        popups::build_scratchpad(&w_note);
        if get_kv("note", "1") != "0" { w_note.present(); }

        let (ax, ay) = load_pos("apps_pos", 20, 240, sw, sh);
        let w_apps = widgets_extra::make_card_win(app, "apps_pos", ax, ay, sw, sh, 234, 240, snap_flag.clone(), false);
        widgets_extra::build_app_folder(&w_apps);
        if get_kv("apps", "1") != "0" { w_apps.present(); }

        let (cx, cy) = load_pos("contacts_pos", (sw - 570).max(20), (sh - 230).max(20), sw, sh);
        let w_contacts = widgets_extra::make_card_win(app, "contacts_pos", cx, cy, sw, sh, 260, 175, snap_flag.clone(), true);
        let (kx, ky) = load_pos("calc_pos", (sw - 510).max(20), 20, sw, sh);
        let w_calc = widgets_extra::make_card_win(app, "calc_pos", kx, ky, sw, sh, 210, 215, snap_flag.clone(), false);
        popups::build_contacts_and_calc(&w_contacts, &w_calc);
        if get_kv("contacts", "1") != "0" { w_contacts.present(); }
        if get_kv("calc", "1") != "0" { w_calc.present(); }

        let bands = Arc::new(Mutex::new([0.04f64; 32])); start_audio_thread(bands.clone());
        let wx_str = Arc::new(Mutex::new(String::from("UDAGAMA, GAMPOLA  •  --°C")));
        { let wc = wx_str.clone(); thread::spawn(move || loop { let s = fetch_colombo_weather(); if let Ok(mut g) = wc.lock() { *g = s; } unsafe { libc::malloc_trim(0); } thread::sleep(Duration::from_secs(1800)); }); }
        let media_txt = Arc::new(Mutex::new(read_now_playing()));
        { let mc = media_txt.clone(); thread::spawn(move || loop { thread::sleep(Duration::from_secs(2)); let np = read_now_playing(); if let Ok(mut g) = mc.lock() { *g = np; } }); }

        let stats = Rc::new(RefCell::new((0.0f64, read_mem_pct(), read_disk_pct(), read_bat_pct())));
        let net_txt = Rc::new(RefCell::new((String::from("↓ 0 KB/s   ↑ 0 KB/s"), read_uptime())));
        let time_txt = Rc::new(RefCell::new((String::from("FRIDAY"), String::from("18 DECEMBER, 2026"), String::from("12:35:00 PM"), 18i32, String::from("DECEMBER 2026"), 1i32, 31i32)));
        let ev_path = format!("{}/.config/niri/calendar_events.txt", env::var("HOME").unwrap_or_default());
        let events_str = Rc::new(RefCell::new(fs::read_to_string(&ev_path).unwrap_or_default()));
        let trash_cnt = Rc::new(Cell::new(count_trash_items()));
        let pf = Rc::new(RefCell::new(ParticleField::new(310.0, 84.0)));
        let frame_cnt = Rc::new(Cell::new(0u64));
        let wob_idx = Rc::new(Cell::new(None::<usize>));

        let overlay = Overlay::new();
        let fixed = Fixed::new();
        overlay.set_child(Some(&fixed));
        let mut areas: Vec<DrawingArea> = Vec::with_capacity(8);
        let cur_positions = Rc::new(RefCell::new(vec![(0, 0); 8]));

        for i in 0..8 {
            let (key, _, (dx, dy), (w, h)) = defaults[i];
            let (ix, iy) = load_pos(&format!("{}_pos", key), dx, dy, sw, sh);
            cur_positions.borrow_mut()[i] = (ix, iy);
            let area = DrawingArea::new();
            area.set_content_width(w + (PAD as i32) * 2);
            area.set_content_height(h + (PAD as i32) * 2);
            area.set_visible(get_kv(key, "1") != "0");

            let (pal_c, st_c, clk_c, wi_c, b_c, s_c, nt_c, tt_c, wx_c, md_c, fc_c, pf_c, cg_c, ct_c, ep_c, tr_c) = (
                pal.clone(), styles.clone(), clock_cfg.clone(), wob_idx.clone(), bands.clone(), stats.clone(),
                net_txt.clone(), time_txt.clone(), wx_str.clone(), media_txt.clone(), frame_cnt.clone(),
                pf.clone(), custom_greet.clone(), clock_tag.clone(), events_str.clone(), trash_cnt.clone(),
            );
            area.set_draw_func(move |_, cr, _, _| {
                let wx = wx_c.lock().map(|g| g.clone()).unwrap_or_default();
                let md = md_c.lock().map(|g| g.clone()).unwrap_or_default();
                let b = b_c.lock().map(|g| *g).unwrap_or([0.04; 32]);
                let cg = cg_c.borrow().clone();
                let greet = if !cg.trim().is_empty() { cg } else { default_greeting() };
                let wob = wi_c.get() == Some(i) && pf_c.borrow().is_wobbling();
                draw::render_one(
                    i, cr, st_c.borrow()[i], &clk_c.borrow(), wob, &pal_c.borrow(),
                    &tt_c.borrow(), &ct_c.borrow(), &wx, &md, &b, *s_c.borrow(), &nt_c.borrow(),
                    fc_c.get(), &greet, &pf_c.borrow(), &ep_c.borrow(), tr_c.get(),
                );
            });
            fixed.put(&area, ix as f64 - PAD, iy as f64 - PAD);
            areas.push(area);
        }

        let menu_open = Rc::new(Cell::new(false));
        let menu_pos = Rc::new(Cell::new((0.0f64, 0.0f64)));
        let menu_hover = Rc::new(Cell::new(-1isize));
        let menu_items: Rc<Vec<String>> = Rc::new(vec![
            "Toggle Mond Clock".into(), "Toggle Visualizer".into(), "Toggle System Rings".into(),
            "Toggle Network".into(), "Toggle Calendar".into(), "Toggle Greeting".into(),
            "Toggle Compass".into(), "Toggle Trash Bin".into(),
            "Toggle Scratchpad".into(), "Toggle App Folder".into(),
            "Toggle Contacts".into(), "Toggle Calculator".into(),
            "Open Settings".into(), "Reset Positions".into(),
        ]);

        let menu_area = DrawingArea::new();
        menu_area.set_content_width(sw); menu_area.set_content_height(sh); menu_area.set_can_target(false);
        {
            let (mo, mp, mh, mi, pal_m) = (menu_open.clone(), menu_pos.clone(), menu_hover.clone(), menu_items.clone(), pal.clone());
            menu_area.set_draw_func(move |_, cr, _, _| {
                let (mx, my) = mp.get();
                draw::render_menu(cr, mo.get(), mx, my, mh.get(), &mi, &pal_m.borrow());
            });
        }
        overlay.add_overlay(&menu_area);
        win.set_child(Some(&overlay));

        let active_drag = Rc::new(Cell::new(None::<usize>));
        let drag_start = Rc::new(Cell::new((0, 0)));
        let last_drag = Rc::new(Cell::new((0.0f64, 0.0f64)));

        let drag = gtk4::GestureDrag::new(); drag.set_button(1);
        {
            let (cp, ad, ds, ld, mo, ma, wi) = (cur_positions.clone(), active_drag.clone(), drag_start.clone(), last_drag.clone(), menu_open.clone(), menu_area.clone(), wob_idx.clone());
            let ar = areas.clone();
            drag.connect_drag_begin(move |_, x, y| {
                if mo.get() { mo.set(false); ma.queue_draw(); }
                let pos_v = cp.borrow();
                let mut hit = None;
                for i in (0..8).rev() {
                    if !ar[i].is_visible() { continue; }
                    let (wx, wy) = pos_v[i]; let (ww, wh) = defaults[i].3;
                    if x >= wx as f64 && x <= (wx + ww) as f64 && y >= wy as f64 && y <= (wy + wh) as f64 { hit = Some(i); break; }
                }
                ad.set(hit); ld.set((0.0, 0.0));
                if let Some(i) = hit { ds.set(pos_v[i]); wi.set(Some(i)); }
            });
        }
        {
            let (fx, ar, cp, ad, ds, ld, pf_c, wb, ws) = (fixed.clone(), areas.clone(), cur_positions.clone(), active_drag.clone(), drag_start.clone(), last_drag.clone(), pf.clone(), wobble_flag.clone(), wobble_str.clone());
            drag.connect_drag_update(move |_, dx, dy| {
                if let Some(i) = ad.get() {
                    let (lx, ly) = ld.get(); ld.set((dx, dy));
                    let mul = ws.get();
                    pf_c.borrow_mut().inject_drag((dx - lx) * mul, (dy - ly) * mul, wb.get() && mul > 0.05);
                    let (sx, sy) = ds.get(); let (ww, wh) = defaults[i].3;
                    let nx = (sx + dx.round() as i32).clamp(0, (sw - ww).max(0));
                    let ny = (sy + dy.round() as i32).clamp(0, (sh - wh).max(0));
                    cp.borrow_mut()[i] = (nx, ny);
                    fx.move_(&ar[i], nx as f64 - PAD, ny as f64 - PAD);
                    ar[i].queue_draw();
                }
            });
        }
        {
            let (fx, ar, cp, ad, sn, tc_c) = (fixed.clone(), areas.clone(), cur_positions.clone(), active_drag.clone(), snap_flag.clone(), trash_cnt.clone());
            drag.connect_drag_end(move |_, dx, dy| {
                if let Some(i) = ad.take() {
                    let (mut x, mut y) = cp.borrow()[i]; let (ww, wh) = defaults[i].3;
                    if dx.abs() < 4.0 && dy.abs() < 4.0 {
                        if i == 1 { let _ = Command::new("playerctl").arg("play-pause").spawn(); }
                        else if i == 7 {
                            let _ = Command::new("sh").args(["-c", "setsid -f thunar trash:/// >/dev/null 2>&1"]).spawn();
                            tc_c.set(count_trash_items()); ar[7].queue_draw();
                        }
                    }
                    if sn.get() {
                        x = ((x + 10) / 20) * 20; y = ((y + 10) / 20) * 20;
                        if x < 24 { x = 20; } if y < 24 { y = 20; }
                        if (sw - (x + ww)).abs() < 24 { x = (sw - ww - 20).max(0); }
                        if (sh - (y + wh)).abs() < 24 { y = (sh - wh - 20).max(0); }
                    }
                    cp.borrow_mut()[i] = (x, y);
                    fx.move_(&ar[i], x as f64 - PAD, y as f64 - PAD);
                    set_kv(&format!("{}_pos", defaults[i].0), &format!("{},{}", x, y));
                }
            });
        }
        win.add_controller(drag);

        let rclick = gtk4::GestureClick::new(); rclick.set_button(3);
        {
            let (mo, mp, mh, ma, mi) = (menu_open.clone(), menu_pos.clone(), menu_hover.clone(), menu_area.clone(), menu_items.clone());
            rclick.connect_pressed(move |_, _, x, y| {
                let h = 14.0 + mi.len() as f64 * 26.0;
                mp.set((x.min((sw as f64 - 245.0).max(0.0)), y.min((sh as f64 - h - 10.0).max(0.0))));
                mh.set(-1); mo.set(true); ma.queue_draw();
            });
        }
        win.add_controller(rclick);

        let motion = gtk4::EventControllerMotion::new();
        {
            let (mo, mp, mh, ma, mi) = (menu_open.clone(), menu_pos.clone(), menu_hover.clone(), menu_area.clone(), menu_items.clone());
            motion.connect_motion(move |_, x, y| {
                if !mo.get() { return; }
                let (mx, my) = mp.get();
                let nh = if x >= mx && x <= mx + 235.0 && y >= my + 7.0 {
                    let idx = ((y - my - 7.0) / 26.0).floor() as isize;
                    if idx >= 0 && (idx as usize) < mi.len() { idx } else { -1 }
                } else { -1 };
                if nh != mh.get() { mh.set(nh); ma.queue_draw(); }
            });
        }
        win.add_controller(motion);

        let lclick = gtk4::GestureClick::new(); lclick.set_button(1);
        {
let (mo, mh, ma, ar, wn, wa, wc, wk) = (menu_open.clone(), menu_hover.clone(), menu_area.clone(), areas.clone(), w_note.clone(), w_apps.clone(), w_contacts.clone(), w_calc.clone());
lclick.connect_pressed(move |_, _, _, _| {
if !mo.get() { return; }
let idx = mh.get(); mo.set(false); ma.queue_draw();
if idx < 0 { return; }
let u = idx as usize;
if u < 8 {
let vis = !ar[u].is_visible(); ar[u].set_visible(vis);
set_kv(defaults[u].0, if vis { "1" } else { "0" });
} else if u == 8 { let v = !wn.is_visible(); wn.set_visible(v); set_kv("note", if v { "1" } else { "0" }); }
else if u == 9 { let v = !wa.is_visible(); wa.set_visible(v); set_kv("apps", if v { "1" } else { "0" }); }
else if u == 10 { let v = !wc.is_visible(); wc.set_visible(v); set_kv("contacts", if v { "1" } else { "0" }); }
else if u == 11 { let v = !wk.is_visible(); wk.set_visible(v); set_kv("calc", if v { "1" } else { "0" }); }
else if u == 12 { let _ = Command::new("sh").args(["-c", "MOCHA_TAB=widgets setsid -f mocha-settings >/dev/null 2>&1"]).spawn(); }
else if u == 13 {
let kept: Vec<String> = fs::read_to_string(cfg_path()).unwrap_or_default().lines().filter(|l| !l.contains("_pos=")).map(|s| s.to_string()).collect();
let _ = fs::write(cfg_path(), kept.join("\n") + "\n");
}
});
}
win.add_controller(lclick);
let is_top = Rc::new(Cell::new(false));
let last_cfg_mtime = Rc::new(Cell::new(SystemTime::UNIX_EPOCH));
let last_mat_mtime = Rc::new(Cell::new(SystemTime::UNIX_EPOCH));
let mat_path = format!("{}/.config/gtk-4.0/colors.css", env::var("HOME").unwrap_or_default());
let (pal_t, bp_t, ar_t, fc_t, pf_t, am_t, wi_t, w_lay, wn_lay, wa_lay, wc_lay, wk_lay, c24_fast) = (
pal.clone(), base_prov.clone(), areas.clone(), frame_cnt.clone(), pf.clone(), anim_mode.clone(),
wob_idx.clone(), win.clone(), w_note.clone(), w_apps.clone(), w_contacts.clone(), w_calc.clone(), c24_flag.clone(),
);
glib::timeout_add_local(Duration::from_millis(33), move || {
if TOGGLE_LAYER.swap(false, Ordering::Relaxed) {
let top = !is_top.get(); is_top.set(top);
let lyr = if top { Layer::Overlay } else { Layer::Bottom };
for w in [&w_lay, &wn_lay, &wa_lay, &wc_lay, &wk_lay] { w.set_layer(lyr); }
}
let f = fc_t.get().wrapping_add(1); fc_t.set(f);
if f % 15 == 0 {
let mat_mt = fs::metadata(&mat_path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
if mat_mt != last_mat_mtime.get() {
last_mat_mtime.set(mat_mt);
let np = read_matugen();
bp_t.load_from_data(&build_base_css(&np));
*pal_t.borrow_mut() = np;
for a in &ar_t { if a.is_visible() { a.queue_draw(); } }
}
let mt = fs::metadata(cfg_path()).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
if mt != last_cfg_mtime.get() {
last_cfg_mtime.set(mt);
bp_t.load_from_data(&build_base_css(&pal_t.borrow()));
for i in 0..8 { ar_t[i].set_visible(get_kv(defaults[i].0, "1") != "0"); ar_t[i].queue_draw(); }
*styles.borrow_mut() = [
load_style("mond"), load_style("media"), load_style("sys"), load_style("net"),
load_style("cal"), load_style("greet"), load_style("comp"), load_style("trash"),
];
*custom_greet.borrow_mut() = get_kv("greet_text", "");
*clock_tag.borrow_mut() = get_kv("clock_tag", "UDAGAMA • HILL COUNTRY");
snap_flag.set(get_kv("snap", "1") != "0");
wobble_flag.set(get_kv("wobble", "1") != "0");
wobble_str.set(get_kv("wobble_strength", "1.0").parse().unwrap_or(1.0));
*clock_cfg.borrow_mut() = load_clock_cfg();
c24_fast.set(get_kv("clock_24h", "0") == "1");
am_t.set(get_kv("anim", "0").parse::<u8>().unwrap_or(0));
wn_lay.set_visible(get_kv("note", "1") != "0");
wa_lay.set_visible(get_kv("apps", "1") != "0");
wc_lay.set_visible(get_kv("contacts", "1") != "0");
wk_lay.set_visible(get_kv("calc", "1") != "0");
}
}
let wob = pf_t.borrow().is_wobbling();
if ar_t[5].is_visible() || wob {
pf_t.borrow_mut().step(310.0, 84.0, f, am_t.get());
if ar_t[5].is_visible() && (wob || f % 2 == 0) { ar_t[5].queue_draw(); }
if let Some(wi) = wi_t.get() { if wob && wi != 5 { ar_t[wi].queue_draw(); } }
}
if ar_t[1].is_visible() && AUDIO_RUNNING.load(Ordering::Relaxed) { ar_t[1].queue_draw(); }
if ar_t[6].is_visible() && f % 3 == 0 { ar_t[6].queue_draw(); }
ControlFlow::Continue
});
let prev_cpu = Rc::new(RefCell::new(read_cpu_times()));
let prev_net = Rc::new(RefCell::new(read_net_bytes()));
let tick_n = Rc::new(Cell::new(0u32));
glib::timeout_add_local(Duration::from_secs(1), move || {
if let Ok(dt) = glib::DateTime::now_local() {
let day_s = dt.format("%A").map(|d| d.to_uppercase()).unwrap_or_default();
let date_s = dt.format("%d %B, %Y").map(|d| d.to_uppercase()).unwrap_or_default();
let fmt_time = if c24_flag.get() { "%H:%M:%S" } else { "%I:%M:%S %p" };
let tm_s = dt.format(fmt_time).map(|d| d.to_string()).unwrap_or_default();
let today = dt.day_of_month();
let mo_hdr = dt.format("%B %Y").map(|d| d.to_uppercase()).unwrap_or_default();
let y = dt.year(); let m = dt.month();
let days_mo = match m { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, _ => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 } };
let start_col = (dt.day_of_week() - 1 - ((today - 1) % 7) + 7) % 7;
*time_txt.borrow_mut() = (day_s, date_s, tm_s, today, mo_hdr, start_col, days_mo);
}
if let Ok(raw) = fs::read_to_string(&ev_path) { *events_str.borrow_mut() = raw; }
trash_cnt.set(count_trash_items());
let (t1, i1) = *prev_cpu.borrow(); let (t2, i2) = read_cpu_times(); *prev_cpu.borrow_mut() = (t2, i2);
let dt = (t2.saturating_sub(t1)) as f64;
let cpu = if dt > 0.0 { 1.0 - (i2.saturating_sub(i1) as f64 / dt) } else { 0.0 };
*stats.borrow_mut() = (cpu, read_mem_pct(), read_disk_pct(), read_bat_pct());
let (rx1, tx1) = *prev_net.borrow(); let (rx2, tx2) = read_net_bytes(); *prev_net.borrow_mut() = (rx2, tx2);
*net_txt.borrow_mut() = (format!("↓ {}   ↑ {}", fmt_rate(rx2.saturating_sub(rx1)), fmt_rate(tx2.saturating_sub(tx1))), read_uptime());
for i in [0, 2, 3, 4, 7] { if areas[i].is_visible() { areas[i].queue_draw(); } }
let n = tick_n.get().wrapping_add(1); tick_n.set(n);
if n % 15 == 0 { unsafe { libc::malloc_trim(0); } }
ControlFlow::Continue
});
});
app.run();
}
