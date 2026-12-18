mod draw;
mod particles;
mod popups;
mod telemetry;
mod widgets_extra;

use draw::{ClockCfg, WidgetStyle, PAD};
use gtk4::prelude::*;
use gtk4::{gio::ApplicationFlags, Application, CssProvider, DrawingArea, EventControllerMotion, Fixed, GestureClick, GestureDrag, Window};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use particles::ParticleField;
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
fn build_extra_css(bg: &str, fg: &str, acc: &str) -> String {
    let op: f64 = get_kv("opacity", "0.86").parse().unwrap_or(0.86);
    let rad: f64 = get_kv("radius", "18").parse().unwrap_or(18.0);
    let bw: f64 = get_kv("border_w", "1.1").parse().unwrap_or(1.1);
    let ba: f64 = get_kv("border_a", "0.30").parse().unwrap_or(0.30);
    let mut out = format!(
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
        bg = bg, fg = fg, acc = acc, op = op, bw = bw, ba = ba, rad = rad
    );
    for k in ["note", "apps", "contacts", "calc"] {
        let st = load_style(k, op, rad, bw, ba);
        out.push_str(&format!(
            " window.nw-wob-{k} .nw-card {{ --w-scale: {sc:.2}; transform: scale({sc:.2}); background-color: alpha({bg}, {op:.2}); border: {bw:.2}px solid alpha({acc}, {ba:.2}); border-radius: {rad:.0}px; padding: 12px 14px; }}",
            k = k, sc = st.scale, bg = bg, op = st.opacity, bw = st.border_w, ba = st.border_a, rad = st.radius
        ));
    }
    out
}

fn load_clock_cfg() -> ClockCfg {
    let mut ef = 0u32;
    if get_kv("media_show_title", "1") == "0" { ef |= 1; }
    if get_kv("media_show_bars", "1") == "0" { ef |= 2; }
    if get_kv("cal_show_events", "1") == "0" { ef |= 4; }
    ClockCfg {
        extra_flags: ef,
        day_font: get_kv("clock_day_font", "Anurati"),
        body_font: get_kv("clock_body_font", "JetBrainsMono Nerd Font"),
        bold: get_kv("clock_weight", "bold") != "normal",
        spacing: get_kv("clock_spacing", "4.0").parse().unwrap_or(4.0f64).clamp(0.0, 16.0),
        show_card: get_kv("clock_card", "0") == "1",
        show_day: get_kv("clock_show_day", "1") != "0",
        show_bar: get_kv("clock_show_bar", "1") != "0",
        show_date: get_kv("clock_show_date", "1") != "0",
        show_time: get_kv("clock_show_time", "1") != "0",
        show_wx: get_kv("clock_show_wx", "1") != "0",
        show_tag: get_kv("clock_show_tag", "1") != "0",
    }
}
fn load_style(prefix: &str, g_op: f64, g_rad: f64, bw: f64, ba: f64) -> WidgetStyle {
    WidgetStyle {
        scale: get_kv(&format!("{}_scale", prefix), "1.0").parse().unwrap_or(1.0f64).clamp(0.65, 1.5),
        opacity: get_kv(&format!("{}_op", prefix), &g_op.to_string()).parse().unwrap_or(g_op).clamp(0.1, 1.0),
        radius: get_kv(&format!("{}_rad", prefix), &g_rad.to_string()).parse().unwrap_or(g_rad).clamp(0.0, 36.0),
        border_w: get_kv(&format!("{}_bw", prefix), &bw.to_string()).parse().unwrap_or(bw),
        border_a: get_kv(&format!("{}_ba", prefix), &ba.to_string()).parse().unwrap_or(ba),
    }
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
pub fn read_palette() -> (String, String, String, (f64, f64, f64), (f64, f64, f64)) {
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
    let app = Application::builder().application_id("org.niri.mocha.widgets").flags(ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(|app| {
        let snap_flag = Rc::new(Cell::new(get_kv("snap", "1") != "0"));
        let wobble_flag = Rc::new(Cell::new(get_kv("wobble", "1") != "0"));
        let wobble_str = Rc::new(Cell::new(get_kv("wobble_strength", "1.0").parse().unwrap_or(1.0f64)));
        let clock_cfg = Rc::new(RefCell::new(load_clock_cfg()));
        let c24_flag = Rc::new(Cell::new(get_kv("clock_24h", "0") == "1"));
        let anim_mode = Rc::new(Cell::new(get_kv("anim", "0").parse::<u8>().unwrap_or(0)));
        let cg = Rc::new(RefCell::new(get_kv("greet_text", "")));
        let ct = Rc::new(RefCell::new(get_kv("clock_tag", "UDAGAMA • HILL COUNTRY")));
        let op: f64 = get_kv("opacity", "0.86").parse().unwrap_or(0.86);
        let rad: f64 = get_kv("radius", "18").parse().unwrap_or(18.0);
        let bw: f64 = get_kv("border_w", "1.1").parse().unwrap_or(1.1);
        let ba: f64 = get_kv("border_a", "0.30").parse().unwrap_or(0.30);
        let (bg, fg, acc, bg_rgb, acc_rgb) = read_palette();
        let (mut sw, mut sh) = (1366, 768);
        if let Some(d) = gtk4::gdk::Display::default() {
            if let Some(mon) = d.monitors().item(0).and_downcast::<gtk4::gdk::Monitor>() {
                let g = mon.geometry(); if g.width() > 0 && g.height() > 0 { sw = g.width(); sh = g.height(); }
            }
            let prov = CssProvider::new();
            prov.load_from_data(&build_extra_css(&bg, &fg, &acc));
            gtk4::style_context_add_provider_for_display(&d, &prov, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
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
            ("cal", "Calendar & Events", ((sw - 290).max(20), 130), (270, 210)),
            ("greet", "Animated Greeting", ((sw / 2 - 155).max(20), 185), (310, 84)),
            ("comp", "Compass", (20, 108), (120, 120)),
            ("trash", "Recycle Bin", (150, 108), (130, 120)),
        ];
        let styles = Rc::new(RefCell::new([
            load_style("mond", op, rad, bw, ba), load_style("media", op, rad, bw, ba),
            load_style("sys", op, rad, bw, ba), load_style("net", op, rad, bw, ba),
            load_style("cal", op, rad, bw, ba), load_style("greet", op, rad, bw, ba),
            load_style("comp", op, rad, bw, ba), load_style("trash", op, rad, bw, ba),
        ]));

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
        let time_txt = Rc::new(RefCell::new((String::from("F R I D A Y"), String::from("18 DECEMBER, 2026"), String::from("12:35:00 PM"), 18i32, String::from("DECEMBER 2026"), 1i32, 31i32)));
        let ev_path = format!("{}/.config/niri/calendar_events.txt", env::var("HOME").unwrap_or_default());
        let frame_cnt = Rc::new(Cell::new(0u64));
        let pf = Rc::new(RefCell::new(ParticleField::new(310.0, 84.0)));
        let wobble_idx: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));

        let fixed = Fixed::new();
        let pad_i = PAD as i32;
        let mut areas: Vec<DrawingArea> = Vec::with_capacity(8);
        let cur_positions = Rc::new(RefCell::new([(0i32, 0i32); 8]));

        for i in 0..8 {
            let (ww, wh) = defaults[i].3;
            let (px, py) = load_pos(&format!("{}_pos", defaults[i].0), defaults[i].2 .0, defaults[i].2 .1, sw, sh);
            cur_positions.borrow_mut()[i] = (px, py);
            let da = DrawingArea::new();
            da.set_content_width(ww + pad_i * 2);
            da.set_content_height(wh + pad_i * 2);
            da.set_visible(get_kv(defaults[i].0, "1") != "0");

            let (clk_c, st_c, wi_c, b_c, s_c, nt_c, tt_c, wx_c, md_c, fc_c, pf_c, cg_c, ct_c, ep_c) = (
                clock_cfg.clone(),
                styles.clone(), wobble_idx.clone(), bands.clone(), stats.clone(), net_txt.clone(), time_txt.clone(),
                wx_str.clone(), media_txt.clone(), frame_cnt.clone(), pf.clone(), cg.clone(), ct.clone(), ev_path.clone(),
            );
            da.set_draw_func(move |_, cr, _, _| {
                let b = b_c.lock().map(|g| *g).unwrap_or([0.04; 32]);
                let wx = wx_c.lock().map(|g| g.clone()).unwrap_or_default();
                let md = md_c.lock().map(|g| g.clone()).unwrap_or_default();
                let evs = fs::read_to_string(&ep_c).unwrap_or_default();
                let t_cnt = fs::read_dir(format!("{}/.local/share/Trash/files", env::var("HOME").unwrap_or_default())).map(|r| r.count()).unwrap_or(0);
                let user = env::var("USER").unwrap_or_else(|_| "User".into());
                let cg_s = cg_c.borrow();
                let greet = if cg_s.trim().is_empty() { format!("Welcome back, {}", user) } else { cg_s.clone() };
                let wob = wi_c.get() == Some(i) && pf_c.borrow().is_wobbling();
                draw::render_one(i, cr, st_c.borrow()[i], &clk_c.borrow(), wob, bg_rgb, acc_rgb, &tt_c.borrow(), &ct_c.borrow(), &wx, &md, &b, *s_c.borrow(), &nt_c.borrow(), fc_c.get(), &greet, &pf_c.borrow(), &evs, t_cnt);
            });

            fixed.put(&da, (px - pad_i) as f64, (py - pad_i) as f64);
            areas.push(da);
        }

        // Attach GestureDrag to stationary `fixed` so long holds never jitter coordinates
        let active_drag: Rc<RefCell<Option<(usize, (i32, i32), (f64, f64))>>> = Rc::new(RefCell::new(None));
        let drag = GestureDrag::new(); drag.set_button(1);
        {
            let (ar, cp, ad, wi) = (areas.clone(), cur_positions.clone(), active_drag.clone(), wobble_idx.clone());
            drag.connect_drag_begin(move |_, x, y| {
                let pos = *cp.borrow();
                for i in (0..8).rev() {
                    if !ar[i].is_visible() { continue; }
                    let (wx, wy) = pos[i];
                    let (ww, wh) = defaults[i].3;
                    if x >= wx as f64 && x <= (wx + ww) as f64 && y >= wy as f64 && y <= (wy + wh) as f64 {
                        *ad.borrow_mut() = Some((i, (wx, wy), (0.0, 0.0)));
                        wi.set(Some(i));
                        break;
                    }
                }
            });
        }
        {
            let (fx, ar, cp, ad, pf_c, wb, ws) = (fixed.clone(), areas.clone(), cur_positions.clone(), active_drag.clone(), pf.clone(), wobble_flag.clone(), wobble_str.clone());
            drag.connect_drag_update(move |_, dx, dy| {
                let cur_ad = *ad.borrow(); if let Some((idx, (sx, sy), (lx, ly))) = cur_ad {
                    let mul = ws.get(); pf_c.borrow_mut().inject_drag((dx - lx) * mul, (dy - ly) * mul, wb.get() && mul > 0.05);
                    *ad.borrow_mut() = Some((idx, (sx, sy), (dx, dy)));
                    let (ww, wh) = defaults[idx].3;
                    let nx = (sx + dx.round() as i32).clamp(0, (sw - ww).max(0));
                    let ny = (sy + dy.round() as i32).clamp(0, (sh - wh).max(0));
                    cp.borrow_mut()[idx] = (nx, ny);
                    fx.move_(&ar[idx], (nx - pad_i) as f64, (ny - pad_i) as f64);
                    ar[idx].queue_draw();
                }
            });
        }
        {
            let (fx, ar, cp, ad, sn, am) = (fixed.clone(), areas.clone(), cur_positions.clone(), active_drag.clone(), snap_flag.clone(), anim_mode.clone());
            drag.connect_drag_end(move |_, dx, dy| {
                if let Some((idx, _, _)) = ad.borrow_mut().take() {
                    if dx.abs() < 4.0 && dy.abs() < 4.0 {
                        if idx == 5 { let next = (am.get() + 1) % 3; am.set(next); set_kv("anim", &next.to_string()); ar[idx].queue_draw(); }
                        else if idx == 7 { let _ = Command::new("thunar").arg("trash:///").spawn(); }
                    } else {
                        let (cx, cy) = cp.borrow()[idx];
                        let (ww, wh) = defaults[idx].3;
                        let nx = snap_v(cx, sw - ww, sn.get());
                        let ny = snap_v(cy, sh - wh, sn.get());
                        cp.borrow_mut()[idx] = (nx, ny);
                        fx.move_(&ar[idx], (nx - pad_i) as f64, (ny - pad_i) as f64);
                        set_kv(&format!("{}_pos", defaults[idx].0), &format!("{},{}", nx, ny));
                    }
                }
            });
        }
        fixed.add_controller(drag);

        let menu_open = Rc::new(Cell::new(false));
        let menu_hover = Rc::new(Cell::new(-1isize));
        let menu_items: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let menu_da = DrawingArea::new();
        menu_da.set_content_width(250); menu_da.set_content_height(340); menu_da.set_visible(false);
        {
            let (mo, mh, mi) = (menu_open.clone(), menu_hover.clone(), menu_items.clone());
            menu_da.set_draw_func(move |_, cr, _, _| {
                draw::render_menu(cr, mo.get(), 4.0, 4.0, mh.get(), &mi.borrow(), bg_rgb, acc_rgb);
            });
        }
        let mot = EventControllerMotion::new();
        {
            let (mh, mi, mda) = (menu_hover.clone(), menu_items.clone(), menu_da.clone());
            mot.connect_motion(move |_, _, y| {
                let cnt = mi.borrow().len() as isize;
                let idx = if y >= 11.0 && y <= 11.0 + cnt as f64 * 26.0 { ((y - 11.0) / 26.0).floor() as isize } else { -1 };
                if idx != mh.get() { mh.set(idx); mda.queue_draw(); }
            });
        }
        menu_da.add_controller(mot);

        let mlc = GestureClick::new(); mlc.set_button(1);
        {
            let (mo, mi, ar, sn, mda) = (menu_open.clone(), menu_items.clone(), areas.clone(), snap_flag.clone(), menu_da.clone());
            mlc.connect_pressed(move |_, _, _, y| {
                let cnt = mi.borrow().len() as usize;
                if y >= 11.0 && y <= 11.0 + cnt as f64 * 26.0 {
                    let idx = ((y - 11.0) / 26.0).floor() as usize;
                    if idx < 8 { let next = !ar[idx].is_visible(); ar[idx].set_visible(next); set_kv(defaults[idx].0, if next { "1" } else { "0" }); }
                    else if idx == 8 { let _ = Command::new("rm").args(["-rf", &format!("{}/.local/share/Trash/files/*", env::var("HOME").unwrap_or_default())]).spawn(); }
                    else if idx == 9 { let n = !sn.get(); sn.set(n); set_kv("snap", if n { "1" } else { "0" }); }
                    else if idx == 10 { let _ = Command::new("sh").args(["-c", r#"echo widgets > "$HOME/.cache/mocha-settings-tab"; pkill -x mocha-settings || true; MOCHA_TAB=widgets setsid -f mocha-settings >/dev/null 2>&1"#]).spawn(); }
                }
                mo.set(false); mda.set_visible(false);
            });
        }
        menu_da.add_controller(mlc);
        fixed.put(&menu_da, 100.0, 100.0);

        let gc = GestureClick::new(); gc.set_button(3);
        {
            let (mo, mh, mi, ar, sn, fx, mda) = (menu_open.clone(), menu_hover.clone(), menu_items.clone(), areas.clone(), snap_flag.clone(), fixed.clone(), menu_da.clone());
            gc.connect_pressed(move |_, _, x, y| {
                let mut list = Vec::new();
                for i in 0..8 { list.push(format!("{}{}", if ar[i].is_visible() { "✓ " } else { "   " }, defaults[i].1)); }
                list.push("Empty Recycle Bin".to_string());
                list.push(if sn.get() { "Snap to Grid (20px): ON".into() } else { "Snap to Grid (20px): OFF".into() });
                list.push("Desktop & Widgets Settings...".to_string());
                *mi.borrow_mut() = list;
                let mx = x.min((sw as f64 - 255.0).max(10.0));
                let my = y.min((sh as f64 - 335.0).max(10.0));
                mh.set(-1); mo.set(true); fx.move_(&mda, mx, my); mda.set_visible(true); mda.queue_draw();
            });
        }
        fixed.add_controller(gc);
        win.set_child(Some(&fixed)); win.present();

        let live_prov = CssProvider::new();
        if let Some(d) = gtk4::gdk::Display::default() { gtk4::style_context_add_provider_for_display(&d, &live_prov, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1); }
        let (lp_t, bg_t, fg_t, acc_t, ar_t, fc_t, pf_t, am_t, wi_t, w_lay, wn_lay, wa_lay, wc_lay, wk_lay) = (
            live_prov.clone(), bg.clone(), fg.clone(), acc.clone(),
            areas.clone(), frame_cnt.clone(), pf.clone(), anim_mode.clone(), wobble_idx.clone(),
            win.clone(), w_note.clone(), w_apps.clone(), w_contacts.clone(), w_calc.clone(),
        );
        let is_top = Rc::new(Cell::new(false));
        let c24_fast = c24_flag.clone();
        let last_mtime = Rc::new(Cell::new(fs::metadata(cfg_path()).and_then(|m| m.modified()).ok()));
        glib::timeout_add_local(Duration::from_millis(33), move || {
            if TOGGLE_LAYER.swap(false, Ordering::Relaxed) {
                let next = !is_top.get(); is_top.set(next);
                let lay = if next { Layer::Top } else { Layer::Bottom };
let kb = if next { KeyboardMode::OnDemand } else { KeyboardMode::None };
w_lay.set_visible(false); w_lay.set_layer(lay); w_lay.present();
for (w, can_type) in [(&wn_lay, true), (&wc_lay, true), (&wa_lay, false), (&wk_lay, false)] {
if w.is_visible() { w.set_visible(false); w.set_layer(lay); if can_type { w.set_keyboard_mode(kb); } w.present(); }
}
}
let f = fc_t.get().wrapping_add(1); fc_t.set(f);
if f % 8 == 0 {
let cur_mtime = fs::metadata(cfg_path()).and_then(|m| m.modified()).ok();
if cur_mtime != last_mtime.get() {
last_mtime.set(cur_mtime);
for i in 0..8 { ar_t[i].set_visible(get_kv(defaults[i].0, "1") != "0"); ar_t[i].queue_draw(); }
let nop: f64 = get_kv("opacity", "0.86").parse().unwrap_or(0.86);
let nrad: f64 = get_kv("radius", "18").parse().unwrap_or(18.0);
let nbw: f64 = get_kv("border_w", "1.1").parse().unwrap_or(1.1);
let nba: f64 = get_kv("border_a", "0.30").parse().unwrap_or(0.30);
*styles.borrow_mut() = [
load_style("mond", nop, nrad, nbw, nba), load_style("media", nop, nrad, nbw, nba),
load_style("sys", nop, nrad, nbw, nba), load_style("net", nop, nrad, nbw, nba),
load_style("cal", nop, nrad, nbw, nba), load_style("greet", nop, nrad, nbw, nba),
load_style("comp", nop, nrad, nbw, nba), load_style("trash", nop, nrad, nbw, nba),
];
*cg.borrow_mut() = get_kv("greet_text", "");
*ct.borrow_mut() = get_kv("clock_tag", "UDAGAMA • HILL COUNTRY");
snap_flag.set(get_kv("snap", "1") != "0");
wobble_flag.set(get_kv("wobble", "1") != "0");
                    wobble_str.set(get_kv("wobble_strength", "1.0").parse().unwrap_or(1.0));
                    *clock_cfg.borrow_mut() = load_clock_cfg();
                    c24_fast.set(get_kv("clock_24h", "0") == "1");
                    lp_t.load_from_data(&build_extra_css(&bg_t, &fg_t, &acc_t));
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
glib::ControlFlow::Continue
});
let prev_cpu = Rc::new(RefCell::new(read_cpu_times()));
let prev_net = Rc::new(RefCell::new(read_net_bytes()));
let tick_n = Rc::new(Cell::new(0u32));
let c24_t = c24_flag.clone();
glib::timeout_add_local(Duration::from_secs(1), move || {
if let Ok(dt) = glib::DateTime::now_local() {
let day_s = dt.format("%A").map(|d| d.to_uppercase()).unwrap_or_default();
let date_s = dt.format("%d %B, %Y").map(|d| d.to_uppercase()).unwrap_or_default();
let fmt_time = if c24_t.get() { "%H:%M:%S" } else { "%I:%M:%S %p" };
                let tm_s = dt.format(fmt_time).map(|d| d.to_string()).unwrap_or_default();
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
for i in [0, 2, 3, 4, 7] { if areas[i].is_visible() { areas[i].queue_draw(); } }
let n = tick_n.get().wrapping_add(1); tick_n.set(n);
if n % 15 == 0 { unsafe { libc::malloc_trim(0); } }
glib::ControlFlow::Continue
});
});
app.run();
}
