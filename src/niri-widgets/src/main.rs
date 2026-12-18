mod draw;
mod popups;
mod telemetry;
mod widgets_extra;

use gtk4::prelude::*;
use gtk4::{Application, CssProvider, DrawingArea, EventControllerMotion, GestureClick, GestureDrag, Window};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{cell::{Cell, RefCell}, env, fs, process::Command, rc::Rc, sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex}, thread, time::Duration};
use telemetry::*;

static TOGGLE_LAYER: AtomicBool = AtomicBool::new(false);
extern "C" fn on_usr1(_: libc::c_int) { TOGGLE_LAYER.store(true, Ordering::Relaxed); }

fn cfg_path() -> String { format!("{}/.config/niri/widgets.conf", env::var("HOME").unwrap_or_default()) }
fn get_kv(k: &str, def: &str) -> String {
    fs::read_to_string(cfg_path()).unwrap_or_default().lines()
        .find_map(|l| l.split_once('=').filter(|(a, _)| a.trim() == k).map(|(_, b)| b.trim().to_string()))
        .unwrap_or_else(|| def.to_string())
}
fn set_kv(key: &str, val: &str) {
    let dir = format!("{}/.config/niri", env::var("HOME").unwrap_or_default());
    let _ = fs::create_dir_all(&dir);
    let p = cfg_path();
    let mut lines: Vec<String> = fs::read_to_string(&p).unwrap_or_default().lines()
        .filter(|l| !l.trim_start().starts_with(&format!("{}=", key))).map(|s| s.to_string()).collect();
    lines.push(format!("{}={}", key, val));
    let _ = fs::write(&p, lines.join("\n") + "\n");
}
fn load_pos(key: &str, dx: i32, dy: i32, sw: i32, sh: i32) -> (i32, i32) {
    if let Some((xs, ys)) = get_kv(key, "").split_once(',') {
        if let (Ok(x), Ok(y)) = (xs.trim().parse::<i32>(), ys.trim().parse::<i32>()) {
            return (x.clamp(0, (sw - 120).max(0)), y.clamp(0, (sh - 80).max(0)));
        }
    }
    (dx.clamp(0, (sw - 120).max(0)), dy.clamp(0, (sh - 80).max(0)))
}
fn snap_v(v: i32, max_b: i32, on: bool) -> i32 {
    let c = v.clamp(0, max_b.max(0));
    if !on { return c; }
    if c < 18 { return 0; }
    if (max_b - c).abs() < 18 { return max_b.max(0); }
    ((c + 10) / 20) * 20
}
fn read_palette() -> (String, String, String, (f64, f64, f64), (f64, f64, f64)) {
    let (mut bg, mut fg, mut acc) = ("#181825".to_string(), "#cdd6f4".to_string(), "#cba6f7".to_string());
    if let Ok(raw) = fs::read_to_string(format!("{}/.config/gtk-4.0/gtk.css", env::var("HOME").unwrap_or_default())) {
        for l in raw.lines() {
            let t = l.trim();
            if t.starts_with("@define-color window_bg_color ") { bg = t.trim_end_matches(';').split_whitespace().last().unwrap_or(&bg).to_string(); }
            else if t.starts_with("@define-color window_fg_color ") { fg = t.trim_end_matches(';').split_whitespace().last().unwrap_or(&fg).to_string(); }
            else if t.starts_with("@define-color accent_bg_color ") { acc = t.trim_end_matches(';').split_whitespace().last().unwrap_or(&acc).to_string(); }
        }
    }
    let hex = |h: &str| {
        let s = h.trim_start_matches('#');
        if s.len() >= 6 { (u8::from_str_radix(&s[0..2], 16).unwrap_or(24) as f64 / 255.0, u8::from_str_radix(&s[2..4], 16).unwrap_or(24) as f64 / 255.0, u8::from_str_radix(&s[4..6], 16).unwrap_or(37) as f64 / 255.0) }
        else { (0.1, 0.1, 0.15) }
    };
    (bg.clone(), fg, acc.clone(), hex(&bg), hex(&acc))
}

fn main() {
    unsafe { env::set_var("GSK_RENDERER", "cairo"); libc::signal(libc::SIGUSR1, on_usr1 as *const () as usize); }
    let app = Application::builder().application_id("org.niri.mocha.widgets").build();
    app.connect_activate(|app| {
        let snap_flag = Rc::new(Cell::new(get_kv("snap", "1") != "0"));
        let anim_mode = Rc::new(Cell::new(get_kv("anim", "0").parse::<u8>().unwrap_or(0)));
        let op: f64 = get_kv("opacity", "0.86").parse().unwrap_or(0.86);
        let rad: f64 = get_kv("radius", "18").parse().unwrap_or(18.0);
        let bw: f64 = get_kv("border_w", "1.1").parse().unwrap_or(1.1);
        let ba: f64 = get_kv("border_a", "0.30").parse().unwrap_or(0.30);
        let card_style = (rad, bw, ba);
        let (bg, fg, acc, bg_rgb, acc_rgb) = read_palette();
        let (mut sw, mut sh) = (1366, 768);
        if let Some(d) = gtk4::gdk::Display::default() {
            if let Some(mon) = d.monitors().item(0).and_downcast::<gtk4::gdk::Monitor>() {
                let g = mon.geometry(); if g.width() > 0 && g.height() > 0 { sw = g.width(); sh = g.height(); }
            }
            let css = format!(
                "window.nw-win, window.nw-win.background {{ background: transparent; }}
                 .nw-card {{ background-color: alpha({bg}, {op}); border: {bw}px solid alpha({acc}, {ba}); border-radius: {rad}px; padding: 12px 14px; }}
                 .nw-hdr {{ font-size: 8.8pt; font-weight: 700; color: {acc}; letter-spacing: 2px; }}
                 .nw-app-tile {{ background: alpha({acc}, 0.14); border: none; border-radius: 14px; padding: 4px; }}
                 .nw-app-tile:hover {{ background: alpha({acc}, 0.30); }}
                 .nw-app-lbl {{ font-size: 7.8pt; color: {fg}; }}
                 .nw-pill-btn {{ background: alpha({acc}, 0.20); color: {fg}; border: none; border-radius: 8px; padding: 2px 8px; min-height: 22px; font-size: 8.2pt; }}
                 .nw-calc-disp {{ background: alpha({bg}, 0.6); color: {fg}; border-radius: 10px; padding: 6px 10px; font-size: 13pt; font-weight: 700; }}
                 .nw-calc-btn {{ background: alpha({acc}, 0.16); color: {fg}; border: none; border-radius: 9px; font-weight: 700; }}
                 .nw-calc-btn:hover {{ background: alpha({acc}, 0.32); }}
                 textview.nw-note, textview.nw-note text {{ background: transparent; color: {fg}; font-size: 9.2pt; }}
                 popover.nw-pop, popover.nw-pop.background, popover.nw-pop > contents {{ background: none; background-color: transparent; border: none; box-shadow: none; outline: none; padding: 0; margin: 0; }}
                 .nw-menu-box {{ background-color: alpha({bg}, 0.96); border: 1px solid alpha({acc}, 0.35); border-radius: 16px; padding: 8px; }}
                 .nw-mitem {{ background: transparent; color: {fg}; border: none; border-radius: 8px; padding: 4px 10px; min-height: 24px; font-size: 8.6pt; }}
                 .nw-mitem:hover {{ background: alpha({acc}, 0.22); }}",
                bg = bg, fg = fg, acc = acc, op = op, bw = bw, ba = ba, rad = rad
            );
            let prov = CssProvider::new(); prov.load_from_data(&css);
            gtk4::style_context_add_provider_for_display(&d, &prov, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }

        let win = Window::builder().application(app).decorated(false).resizable(false).build();
        win.add_css_class("nw-win"); win.init_layer_shell(); win.set_layer(Layer::Bottom);
        win.set_namespace("niri-widgets"); win.set_keyboard_mode(KeyboardMode::None);
        for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] { win.set_anchor(e, true); }

        let defaults = [
            ("mond", "Mond Clock & Weather", ((sw / 2 - 210).max(20), 24), (420, 145)),
            ("media", "Now Playing & Spectrum", (20, (sh - 200).max(20)), (310, 140)),
            ("sys", "System Rings", ((sw - 280).max(20), 20), (260, 98)),
            ("net", "Network & Uptime", (20, 20), (225, 76)),
            ("cal", "Calendar & Events", ((sw - 290).max(20), 130), (270, 210)),
            ("greet", "Animated Greeting", ((sw / 2 - 155).max(20), 180), (310, 84)),
            ("comp", "Compass", (20, 108), (120, 120)),
            ("trash", "Recycle Bin", (150, 108), (130, 120)),
        ];
        let vis_flags = Rc::new(RefCell::new([
            get_kv("mond", "1") != "0", get_kv("media", "1") != "0", get_kv("sys", "1") != "0", get_kv("net", "1") != "0",
            get_kv("cal", "1") != "0", get_kv("greet", "1") != "0", get_kv("comp", "1") != "0", get_kv("trash", "1") != "0",
        ]));
        let positions = Rc::new(RefCell::new([
            load_pos("mond_pos", defaults[0].2 .0, defaults[0].2 .1, sw, sh),
            load_pos("media_pos", defaults[1].2 .0, defaults[1].2 .1, sw, sh),
            load_pos("sys_pos", defaults[2].2 .0, defaults[2].2 .1, sw, sh),
            load_pos("net_pos", defaults[3].2 .0, defaults[3].2 .1, sw, sh),
            load_pos("cal_pos", defaults[4].2 .0, defaults[4].2 .1, sw, sh),
            load_pos("greet_pos", defaults[5].2 .0, defaults[5].2 .1, sw, sh),
            load_pos("comp_pos", defaults[6].2 .0, defaults[6].2 .1, sw, sh),
            load_pos("trash_pos", defaults[7].2 .0, defaults[7].2 .1, sw, sh),
        ]));

        // Interactive Card Windows: Scratchpad + History, App Folder, Contacts, Calculator
        let (nx, ny) = load_pos("note_pos", (sw - 300).max(20), (sh - 230).max(20), sw, sh);
        let w_note = widgets_extra::make_card_win(app, "note_pos", nx, ny, sw, sh, 280, 175, snap_flag.clone(), true, set_kv, snap_v);
        popups::build_scratchpad(&w_note);
        if get_kv("note", "1") != "0" { w_note.present(); }

        let (ax, ay) = load_pos("apps_pos", 20, 240, sw, sh);
        let w_apps = widgets_extra::make_card_win(app, "apps_pos", ax, ay, sw, sh, 234, 240, snap_flag.clone(), false, set_kv, snap_v);
        widgets_extra::build_app_folder(&w_apps);
        if get_kv("apps", "1") != "0" { w_apps.present(); }

        let (cx, cy) = load_pos("contacts_pos", (sw - 570).max(20), (sh - 230).max(20), sw, sh);
        let w_contacts = widgets_extra::make_card_win(app, "contacts_pos", cx, cy, sw, sh, 260, 175, snap_flag.clone(), true, set_kv, snap_v);
        let (kx, ky) = load_pos("calc_pos", (sw - 510).max(20), 20, sw, sh);
        let w_calc = widgets_extra::make_card_win(app, "calc_pos", kx, ky, sw, sh, 210, 215, snap_flag.clone(), false, set_kv, snap_v);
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
        let time_txt = Rc::new(RefCell::new((String::from("F R I D A Y"), String::from("18 DECEMBER, 2026"), String::from("10:05:00 AM"), 18i32, String::from("DECEMBER 2026"), 1i32, 31i32)));
        let ev_path = format!("{}/.config/niri/calendar_events.txt", env::var("HOME").unwrap_or_default());
        let frame_cnt = Rc::new(Cell::new(0u64));

        let menu_open = Rc::new(Cell::new(false));
        let menu_xy = Rc::new(Cell::new((100.0f64, 100.0f64)));
        let menu_hover = Rc::new(Cell::new(-1isize));
        let menu_items: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let da = DrawingArea::new(); da.set_content_width(sw); da.set_content_height(sh); da.set_hexpand(true); da.set_vexpand(true);
        {
            let (vf, pos_c, b_c, st_c, nt_c, tt_c, wx_c, md_c, fc, am, ep, mo_d, mxy_d, mh_d, mi_d) = (vis_flags.clone(), positions.clone(), bands.clone(), stats.clone(), net_txt.clone(), time_txt.clone(), wx_str.clone(), media_txt.clone(), frame_cnt.clone(), anim_mode.clone(), ev_path.clone(), menu_open.clone(), menu_xy.clone(), menu_hover.clone(), menu_items.clone());
            da.set_draw_func(move |_, cr, w, h| {
                let mut pos = *pos_c.borrow();
                for i in 0..8 {
                    if w > 350 { pos[i].0 = pos[i].0.clamp(0, (w - defaults[i].3 .0).max(0)); }
                    if h > 250 { pos[i].1 = pos[i].1.clamp(0, (h - defaults[i].3 .1).max(0)); }
                }
                *pos_c.borrow_mut() = pos;
                let b = b_c.lock().map(|g| *g).unwrap_or([0.04; 32]);
                let wx = wx_c.lock().map(|g| g.clone()).unwrap_or_default();
                let md = md_c.lock().map(|g| g.clone()).unwrap_or_default();
                let evs = fs::read_to_string(&ep).unwrap_or_default();
                let trash_dir = format!("{}/.local/share/Trash/files", env::var("HOME").unwrap_or_default());
                let t_cnt = fs::read_dir(trash_dir).map(|r| r.count()).unwrap_or(0);
                let user = env::var("USER").unwrap_or_else(|_| "User".into());
                let greet = format!("Welcome back, {}", user);
                draw::render_all(cr, *vf.borrow(), pos, bg_rgb, acc_rgb, op, card_style, &tt_c.borrow(), &wx, &md, &b, *st_c.borrow(), &nt_c.borrow(), fc.get(), am.get(), &greet, &evs, t_cnt);
                draw::render_menu(cr, mo_d.get(), mxy_d.get().0, mxy_d.get().1, mh_d.get(), &mi_d.borrow(), bg_rgb, acc_rgb);
            });
        }

        // Drag + Click Interactions on Canvas (Greeting animation cycle, Trash open/empty)
        let active_drag: Rc<RefCell<Option<(usize, (i32, i32))>>> = Rc::new(RefCell::new(None));
        let drag = GestureDrag::new(); drag.set_button(1);
        {
            let (vf, pos_c, ad) = (vis_flags.clone(), positions.clone(), active_drag.clone());
            drag.connect_drag_begin(move |_, x, y| {
                let vis = *vf.borrow(); let pos = *pos_c.borrow();
                for i in (0..8).rev() {
                    if !vis[i] { continue; }
                    let (wx, wy) = pos[i]; let (ww, wh) = defaults[i].3;
                    if x >= wx as f64 && x <= (wx + ww) as f64 && y >= wy as f64 && y <= (wy + wh) as f64 { *ad.borrow_mut() = Some((i, (wx, wy))); break; }
                }
            });
}
{
let (pos_c, ad, sn, da_c) = (positions.clone(), active_drag.clone(), snap_flag.clone(), da.clone());
drag.connect_drag_update(move |_, dx, dy| {
if let Some((idx, (sx, sy))) = *ad.borrow() {
let (ww, wh) = defaults[idx].3;
pos_c.borrow_mut()[idx] = (snap_v(sx + dx.round() as i32, sw - ww, sn.get()), snap_v(sy + dy.round() as i32, sh - wh, sn.get()));
da_c.queue_draw();
}
});
}
{
let (pos_c, ad, am, da_c) = (positions.clone(), active_drag.clone(), anim_mode.clone(), da.clone());
drag.connect_drag_end(move |_, dx, dy| {
if let Some((idx, _)) = ad.borrow_mut().take() {
if dx.abs() < 4.0 && dy.abs() < 4.0 {
if idx == 5 {
let next = (am.get() + 1) % 3; am.set(next); set_kv("anim", &next.to_string()); da_c.queue_draw();
} else if idx == 7 {
let _ = Command::new("thunar").arg("trash:///").spawn();
}
} else {
let (nx, ny) = pos_c.borrow()[idx];
set_kv(&format!("{}_pos", defaults[idx].0), &format!("{},{}", nx, ny));
}
}
});
}
da.add_controller(drag);
// Right-Click Menu (including Add Calendar Event/Birthday + Empty Trash + Toggle All Widgets)
let motion = EventControllerMotion::new();
        {
            let (mo, mxy, mh, mi, dac) = (menu_open.clone(), menu_xy.clone(), menu_hover.clone(), menu_items.clone(), da.clone());
            motion.connect_motion(move |_, x, y| {
                if !mo.get() { return; }
                let (mx, my) = mxy.get();
                let cnt = mi.borrow().len() as isize;
                let idx = if x >= mx && x <= mx + 235.0 && y >= my + 7.0 && y <= my + 7.0 + cnt as f64 * 26.0 {
                    ((y - (my + 7.0)) / 26.0).floor() as isize
                } else { -1 };
                if idx != mh.get() { mh.set(idx); dac.queue_draw(); }
            });
        }
        da.add_controller(motion);

        let lc = GestureClick::new(); lc.set_button(1);
        {
            let (mo, mxy, mi, vf, sn, dac, wn, wa, wc, wk) = (menu_open.clone(), menu_xy.clone(), menu_items.clone(), vis_flags.clone(), snap_flag.clone(), da.clone(), w_note.clone(), w_apps.clone(), w_contacts.clone(), w_calc.clone());
            lc.connect_pressed(move |_, _, x, y| {
                if !mo.get() { return; }
                let (mx, my) = mxy.get();
                let cnt = mi.borrow().len() as isize;
                if x >= mx && x <= mx + 235.0 && y >= my + 7.0 && y <= my + 7.0 + cnt as f64 * 26.0 {
                    let idx = ((y - (my + 7.0)) / 26.0).floor() as usize;
                    if idx < 8 {
                        let next = !vf.borrow()[idx]; vf.borrow_mut()[idx] = next; set_kv(defaults[idx].0, if next { "1" } else { "0" });
                    } else if idx == 8 {
                        let next = !wn.is_visible(); wn.set_visible(next); set_kv("note", if next { "1" } else { "0" });
                    } else if idx == 9 {
                        let next = !wa.is_visible(); wa.set_visible(next); set_kv("apps", if next { "1" } else { "0" });
                    } else if idx == 10 {
                        let next = !wc.is_visible(); wc.set_visible(next); set_kv("contacts", if next { "1" } else { "0" });
                    } else if idx == 11 {
                        let next = !wk.is_visible(); wk.set_visible(next); set_kv("calc", if next { "1" } else { "0" });
                    } else if idx == 12 {
                        let _ = Command::new("rm").args(["-rf", &format!("{}/.local/share/Trash/files/*", env::var("HOME").unwrap_or_default())]).spawn();
                    } else if idx == 13 {
                        let n = !sn.get(); sn.set(n); set_kv("snap", if n { "1" } else { "0" });
                    } else if idx == 14 {
                        let _ = Command::new("sh").args(["-c", r#"echo widgets > "$HOME/.cache/mocha-settings-tab"; pkill -x mocha-settings || true; MOCHA_TAB=widgets nohup mocha-settings >/dev/null 2>&1 &"#]).spawn();
                    }
                }
                mo.set(false); dac.queue_draw();
            });
        }
        da.add_controller(lc);

        let gc = GestureClick::new(); gc.set_button(3);
        {
            let (mo, mxy, mh, mi, vf, sn, dac, wn, wa, wc, wk) = (menu_open.clone(), menu_xy.clone(), menu_hover.clone(), menu_items.clone(), vis_flags.clone(), snap_flag.clone(), da.clone(), w_note.clone(), w_apps.clone(), w_contacts.clone(), w_calc.clone());
            gc.connect_pressed(move |_, _, x, y| {
                let mut list = Vec::new();
                for i in 0..8 { list.push(format!("{}{}", if vf.borrow()[i] { "✓ " } else { "   " }, defaults[i].1)); }
                list.push(format!("{}Scratchpad + History", if wn.is_visible() { "✓ " } else { "   " }));
                list.push(format!("{}Apps Folder", if wa.is_visible() { "✓ " } else { "   " }));
                list.push(format!("{}Contacts & Mail", if wc.is_visible() { "✓ " } else { "   " }));
                list.push(format!("{}Calculator", if wk.is_visible() { "✓ " } else { "   " }));
                list.push("Empty Recycle Bin".to_string());
                list.push(if sn.get() { "Snap to Grid (20px): ON".into() } else { "Snap to Grid (20px): OFF".into() });
                list.push("Desktop & Widgets Settings...".to_string());
                *mi.borrow_mut() = list;
                let max_x = (sw as f64 - 245.0).max(10.0);
                let max_y = (sh as f64 - 415.0).max(10.0);
                mxy.set((x.min(max_x), y.min(max_y)));
                mh.set(-1);
                mo.set(true);
                dac.queue_draw();
            });
        }
        da.add_controller(gc); win.set_child(Some(&da)); win.present();
// 33ms loop for Visualizer, Greeting Animations, Compass & Mod+D Overlay Toggle (Exclusive Keyboard on Scratchpad)
let (da_viz, vf_viz, fc_tick, w_lay, wn_lay, wa_lay, wc_lay, wk_lay) = (da.clone(), vis_flags.clone(), frame_cnt.clone(), win.clone(), w_note.clone(), w_apps.clone(), w_contacts.clone(), w_calc.clone());
let is_top = Rc::new(Cell::new(false));
glib::timeout_add_local(Duration::from_millis(33), move || {
if TOGGLE_LAYER.swap(false, Ordering::Relaxed) {
    let next = !is_top.get();
    is_top.set(next);
    let lay = if next { Layer::Top } else { Layer::Bottom };
    let kb = if next { KeyboardMode::OnDemand } else { KeyboardMode::None };

    w_lay.set_visible(false);
    w_lay.set_layer(lay);
    w_lay.present();

    for (w, can_type) in [(&wn_lay, true), (&wc_lay, true), (&wa_lay, false), (&wk_lay, false)] {
        if w.is_visible() {
            w.set_visible(false);
            w.set_layer(lay);
            if can_type { w.set_keyboard_mode(kb); }
            w.present();
        } else {
            w.set_layer(lay);
            if can_type { w.set_keyboard_mode(kb); }
        }
    }
}
let f = fc_tick.get().wrapping_add(1); fc_tick.set(f);
if vf_viz.borrow()[5] || vf_viz.borrow()[6] || (vf_viz.borrow()[1] && AUDIO_RUNNING.load(Ordering::Relaxed)) {
da_viz.queue_draw();
}
glib::ControlFlow::Continue
});
let prev_cpu = Rc::new(RefCell::new(read_cpu_times()));
let prev_net = Rc::new(RefCell::new(read_net_bytes()));
let tick_n = Rc::new(Cell::new(0u32));
glib::timeout_add_local(Duration::from_secs(1), move || {
if let Ok(dt) = glib::DateTime::now_local() {
let day_s = dt.format("%A").map(|d| d.to_uppercase().chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
let date_s = dt.format("%d %B, %Y").map(|d| d.to_uppercase()).unwrap_or_default();
let tm_s = dt.format("%I:%M:%S %p").map(|d| d.to_string()).unwrap_or_default();
let mo_hdr = dt.format("%B %Y").map(|d| d.to_uppercase()).unwrap_or_default();
let today = dt.day_of_month(); let (yr, mo) = (dt.year(), dt.month());
let start_col = glib::DateTime::from_local(yr, mo, 1, 12, 0, 0.0).map(|f| (f.day_of_week() - 1).max(0)).unwrap_or(0);
let days_mo = match mo { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, 2 => if (yr % 4 == 0 && yr % 100 != 0) || (yr % 400 == 0) { 29 } else { 28 }, _ => 30 };
*time_txt.borrow_mut() = (day_s, date_s, tm_s, today, mo_hdr, start_col, days_mo);
}
let (i1, t1) = *prev_cpu.borrow(); let (i2, t2) = read_cpu_times(); *prev_cpu.borrow_mut() = (i2, t2);
let cpu = (1.0 - (i2.saturating_sub(i1) as f64 / t2.saturating_sub(t1).max(1) as f64)).clamp(0.0, 1.0);
*stats.borrow_mut() = (cpu, read_mem_pct(), read_disk_pct(), read_bat_pct());
let (rx1, tx1) = *prev_net.borrow(); let (rx2, tx2) = read_net_bytes(); *prev_net.borrow_mut() = (rx2, tx2);
*net_txt.borrow_mut() = (format!("↓ {}   ↑ {}", fmt_rate(rx2.saturating_sub(rx1)), fmt_rate(tx2.saturating_sub(tx1))), read_uptime());
let n = tick_n.get().wrapping_add(1); tick_n.set(n);
if n % 15 == 0 { unsafe { libc::malloc_trim(0); } }
da.queue_draw();
glib::ControlFlow::Continue
});
});
app.run();
}
