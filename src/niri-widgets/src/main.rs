use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CssProvider, DrawingArea, GestureClick, GestureDrag,
    Grid, Label, Orientation, Popover, ScrolledWindow, TextView, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::{Cell, RefCell},
    env,
    f64::consts::PI,
    fs,
    io::Read,
    process::{Command, Stdio},
    rc::Rc,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

#[derive(Clone)]
struct WidgetCfg {
    mond_on: bool,
    media_on: bool,
    sys_on: bool,
    note_on: bool,
    net_on: bool,
    cal_on: bool,
    snap: bool,
    opacity: f64,
}

impl Default for WidgetCfg {
    fn default() -> Self {
        Self { mond_on: true, media_on: true, sys_on: true, note_on: true, net_on: true, cal_on: true, snap: true, opacity: 0.86 }
    }
}

fn cfg_path() -> String {
    format!("{}/.config/niri/widgets.conf", env::var("HOME").unwrap_or_default())
}

fn load_cfg() -> WidgetCfg {
    let mut c = WidgetCfg::default();
    if let Ok(raw) = fs::read_to_string(cfg_path()) {
        for l in raw.lines() {
            if let Some((k, v)) = l.split_once('=') {
                match k.trim() {
                    "mond" => c.mond_on = v.trim() != "0",
                    "media" => c.media_on = v.trim() != "0",
                    "sys" => c.sys_on = v.trim() != "0",
                    "note" => c.note_on = v.trim() != "0",
                    "net" => c.net_on = v.trim() != "0",
                    "cal" => c.cal_on = v.trim() != "0",
                    "snap" => c.snap = v.trim() != "0",
                    "opacity" => if let Ok(o) = v.trim().parse::<f64>() { c.opacity = o.clamp(0.2, 1.0); },
                    _ => {}
                }
            }
        }
    }
    c
}

fn set_cfg_kv(key: &str, val: &str) {
    let dir = format!("{}/.config/niri", env::var("HOME").unwrap_or_default());
    let _ = fs::create_dir_all(&dir);
    let p = cfg_path();
    let mut lines: Vec<String> = fs::read_to_string(&p)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim_start().starts_with(&format!("{}=", key)))
        .map(|s| s.to_string())
        .collect();
    lines.push(format!("{}={}", key, val));
    let _ = fs::write(&p, lines.join("\n") + "\n");
}

fn load_pos(key: &str, def_x: i32, def_y: i32, scr_w: i32, scr_h: i32) -> (i32, i32) {
    if let Ok(raw) = fs::read_to_string(cfg_path()) {
        for l in raw.lines() {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == key {
                    if let Some((xs, ys)) = v.trim().split_once(',') {
                        if let (Ok(x), Ok(y)) = (xs.trim().parse::<i32>(), ys.trim().parse::<i32>()) {
                            return (x.clamp(0, (scr_w - 120).max(0)), y.clamp(0, (scr_h - 80).max(0)));
                        }
                    }
                }
            }
        }
    }
    (def_x.clamp(0, (scr_w - 120).max(0)), def_y.clamp(0, (scr_h - 80).max(0)))
}

fn read_palette() -> (String, String, String, String, (f64, f64, f64)) {
    let mut bg = "#181825".to_string();
    let mut fg = "#cdd6f4".to_string();
    let sub = "#a6adc8".to_string();
    let mut acc = "#cba6f7".to_string();
    let p = format!("{}/.config/gtk-4.0/gtk.css", env::var("HOME").unwrap_or_default());
    if let Ok(raw) = fs::read_to_string(p) {
        for l in raw.lines() {
            let t = l.trim();
            if t.starts_with("@define-color window_bg_color ") {
                bg = t.trim_end_matches(';').split_whitespace().last().unwrap_or(&bg).to_string();
            } else if t.starts_with("@define-color window_fg_color ") {
                fg = t.trim_end_matches(';').split_whitespace().last().unwrap_or(&fg).to_string();
            } else if t.starts_with("@define-color accent_bg_color ") {
                acc = t.trim_end_matches(';').split_whitespace().last().unwrap_or(&acc).to_string();
            }
        }
    }
    let hex = acc.trim_start_matches('#');
    let rgb = if hex.len() >= 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(203) as f64 / 255.0;
        let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(166) as f64 / 255.0;
        let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(247) as f64 / 255.0;
        (r, g, b)
    } else {
        (0.79, 0.65, 0.97)
    };
    (bg, fg, sub, acc, rgb)
}

fn start_audio_thread(bands: Arc<Mutex<[f64; 24]>>) {
    thread::spawn(move || {
        const N: usize = 512;
        const SR: f64 = 16000.0;
        let mut coeffs = [0.0f64; 24];
        for i in 0..24 {
            let freq = 65.0 * (100.0f64).powf(i as f64 / 23.0);
            let k = (0.5 + (N as f64 * freq) / SR).floor();
            coeffs[i] = 2.0 * ((2.0 * PI * k) / N as f64).cos();
        }
        loop {
            let Ok(mut proc) = Command::new("parec")
                .args(["--raw", "--format=s16le", "--rate=16000", "--channels=1", "-d", "@DEFAULT_MONITOR@"])
                .stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
            else { thread::sleep(Duration::from_secs(3)); continue; };
            let Some(mut out) = proc.stdout.take() else { let _ = proc.kill(); thread::sleep(Duration::from_secs(3)); continue; };
            let mut raw = [0u8; N * 2];
            let mut samples = [0.0f64; N];
            while out.read_exact(&mut raw).is_ok() {
                let mut energy = 0.0;
                for i in 0..N {
                    let s = i16::from_le_bytes([raw[i * 2], raw[i * 2 + 1]]) as f64 / 32768.0;
                    let win = 0.5 * (1.0 - ((2.0 * PI * i as f64) / (N as f64 - 1.0)).cos());
                    samples[i] = s * win;
                    energy += s * s;
                }
                if let Ok(mut b) = bands.lock() {
                    if energy < 1e-6 {
                        for v in b.iter_mut() { *v *= 0.72; }
                    } else {
                        for idx in 0..24 {
                            let c = coeffs[idx];
                            let (mut q1, mut q2) = (0.0, 0.0);
                            for &x in &samples {
                                let q0 = c * q1 - q2 + x;
                                q2 = q1; q1 = q0;
                            }
                            let mag = (q1 * q1 + q2 * q2 - q1 * q2 * c).max(0.0).sqrt() / (N as f64 * 0.25);
                            let tilted = (mag * (1.0 + idx as f64 * 0.14)).clamp(0.0, 1.0);
                            b[idx] = (b[idx] * 0.55 + tilted * 0.45).clamp(0.02, 1.0);
                        }
                    }
                }
            }
            let _ = proc.wait();
            thread::sleep(Duration::from_secs(2));
        }
    });
}

fn read_cpu_times() -> (u64, u64) {
    if let Ok(s) = fs::read_to_string("/proc/stat") {
        if let Some(l) = s.lines().next() {
            let nums: Vec<u64> = l.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
            if nums.len() >= 4 {
                return (nums[3] + nums.get(4).copied().unwrap_or(0), nums.iter().sum());
            }
        }
    }
    (0, 1)
}

fn read_mem_pct() -> f64 {
    let (mut tot, mut avail) = (1u64, 0u64);
    if let Ok(s) = fs::read_to_string("/proc/meminfo") {
        for l in s.lines() {
            if l.starts_with("MemTotal:") { tot = l.split_whitespace().nth(1).and_then(|x| x.parse().ok()).unwrap_or(1); }
            else if l.starts_with("MemAvailable:") { avail = l.split_whitespace().nth(1).and_then(|x| x.parse().ok()).unwrap_or(0); }
        }
    }
    ((tot.saturating_sub(avail)) as f64 / tot.max(1) as f64).clamp(0.0, 1.0)
}

fn read_disk_pct() -> f64 {
    unsafe {
        let mut st: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(b"/\0".as_ptr() as *const libc::c_char, &mut st) == 0 && st.f_blocks > 0 {
            return (st.f_blocks.saturating_sub(st.f_bfree) as f64 / st.f_blocks as f64).clamp(0.0, 1.0);
        }
    }
    0.0
}

fn read_bat_pct() -> Option<f64> {
    if let Ok(rd) = fs::read_dir("/sys/class/power_supply") {
        for e in rd.flatten() {
            if let Ok(v) = fs::read_to_string(e.path().join("capacity")) {
                if let Ok(pct) = v.trim().parse::<f64>() { return Some((pct / 100.0).clamp(0.0, 1.0)); }
            }
        }
    }
    None
}

fn read_net_bytes() -> (u64, u64) {
    let (mut rx, mut tx) = (0u64, 0u64);
    if let Ok(s) = fs::read_to_string("/proc/net/dev") {
        for l in s.lines().skip(2) {
            if let Some((iface, rest)) = l.split_once(':') {
                let name = iface.trim();
                if name == "lo" || name.starts_with("vir") || name.starts_with("docker") { continue; }
                let cols: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if cols.len() >= 9 { rx += cols[0]; tx += cols[8]; }
            }
        }
    }
    (rx, tx)
}

fn fmt_rate(bps: u64) -> String {
    if bps >= 1_048_576 { format!("{:.1} MB/s", bps as f64 / 1_048_576.0) }
    else { format!("{} KB/s", bps / 1024) }
}

fn read_uptime() -> String {
    if let Ok(s) = fs::read_to_string("/proc/uptime") {
        if let Some(sec_s) = s.split_whitespace().next() {
            if let Ok(secs) = sec_s.parse::<f64>() {
                let mins = (secs as u64) / 60;
                return format!("Up {}h {}m", mins / 60, mins % 60);
            }
        }
    }
    "Up 0m".to_string()
}

fn fetch_colombo_weather() -> String {
    if let Ok(o) = Command::new("curl")
        .args(["-fsSL", "--max-time", "4", "https://open-meteo.com"])
        .output()
    {
        if o.status.success() {
            if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&o.stdout) {
                let temp = val["current"]["temperature_2m"].as_f64().unwrap_or(29.0);
                let desc = match val["current"]["weather_code"].as_i64().unwrap_or(0) {
                    0 => "Clear Sky", 1..=3 => "Partly Cloudy", 45 | 48 => "Misty",
                    51..=67 => "Light Rain", 80..=82 => "Rain Showers", 95..=99 => "Thunderstorm", _ => "Humid Breeze",
                };
                return format!("COLOMBO  •  {:.0}°C  •  {}", temp, desc);
            }
        }
    }
    "COLOMBO  •  29°C  •  TROPICAL".to_string()
}

fn snap_coord(val: i32, max_bound: i32, enabled: bool) -> i32 {
    let clamped = val.clamp(0, max_bound.max(0));
    if !enabled { return clamped; }
    if clamped < 18 { return 0; }
    if (max_bound - clamped).abs() < 18 { return max_bound.max(0); }
    ((clamped + 10) / 20) * 20
}

fn make_widget_win(
    app: &Application, key: &str, def_x: i32, def_y: i32, scr_w: i32, scr_h: i32,
    snap_enabled: Rc<Cell<bool>>, interactive: bool,
) -> (Window, Rc<RefCell<(i32, i32)>>, (i32, i32)) {
    let (ix, iy) = load_pos(key, def_x, def_y, scr_w, scr_h);
    let win = Window::builder().application(app).decorated(false).resizable(false).build();
    win.add_css_class("nw-win");
    win.init_layer_shell();
    win.set_layer(Layer::Bottom);
    win.set_namespace("niri-widgets");
    win.set_keyboard_mode(if interactive { KeyboardMode::OnDemand } else { KeyboardMode::None });
    win.set_anchor(Edge::Top, true);
    win.set_anchor(Edge::Left, true);
    win.set_margin(Edge::Left, ix);
    win.set_margin(Edge::Top, iy);

    let pos = Rc::new(RefCell::new((ix, iy)));
    let start_pos = Rc::new(RefCell::new((ix, iy)));
    let drag = GestureDrag::new();
    drag.set_button(1);
    {
        let (p_c, sp_c) = (pos.clone(), start_pos.clone());
        drag.connect_drag_begin(move |_, _, _| { *sp_c.borrow_mut() = *p_c.borrow(); });
    }
    {
        let (w_c, p_c, sp_c, sn_c) = (win.clone(), pos.clone(), start_pos.clone(), snap_enabled.clone());
        drag.connect_drag_update(move |_, dx, dy| {
            let (sx, sy) = *sp_c.borrow();
            let max_x = (scr_w - w_c.width().max(120)).max(0);
            let max_y = (scr_h - w_c.height().max(80)).max(0);
            let nx = snap_coord(sx + dx.round() as i32, max_x, sn_c.get());
            let ny = snap_coord(sy + dy.round() as i32, max_y, sn_c.get());
            *p_c.borrow_mut() = (nx, ny);
            w_c.set_margin(Edge::Left, nx);
            w_c.set_margin(Edge::Top, ny);
        });
    }
    {
        let (p_c, k_s) = (pos.clone(), key.to_string());
        drag.connect_drag_end(move |_, _, _| {
            let (nx, ny) = *p_c.borrow();
            set_cfg_kv(&k_s, &format!("{},{}", nx, ny));
        });
    }
    win.add_controller(drag);
    (win, pos, (def_x, def_y))
}

fn attach_ctx_menu(
    target: &Window, self_key: &'static str, snap_flag: Rc<Cell<bool>>,
    all_wins: Rc<Vec<(&'static str, &'static str, Window, Rc<RefCell<(i32, i32)>>, (i32, i32))>>,
) {
    let pop = Popover::new(); pop.set_parent(target); pop.set_has_arrow(false); pop.add_css_class("nw-pop");
    let gc = GestureClick::new(); gc.set_button(3);
    let p_c = pop.clone();
    gc.connect_pressed(move |_, _, x, y| {
        if let Some(old) = p_c.child() { p_c.set_child(Option::<&gtk4::Widget>::None); drop(old); }
        let box_m = GtkBox::new(Orientation::Vertical, 4);
        let add_item = |parent: &GtkBox, text: &str, cb: Box<dyn Fn()>| {
            let b = Button::with_label(text); b.add_css_class("nw-mitem");
            if let Some(l) = b.child().and_downcast::<Label>() { l.set_xalign(0.0); }
            let pc = p_c.clone();
            b.connect_clicked(move |_| { pc.popdown(); cb(); });
            parent.append(&b);
        };
        {
            let aw = all_wins.clone();
            add_item(&box_m, "Hide This Widget", Box::new(move || {
                for (k, _, w, _, _) in aw.iter() { if *k == self_key { w.set_visible(false); set_cfg_kv(k, "0"); } }
            }));
        }
        {
            let sf = snap_flag.clone();
            let lbl = if sf.get() { "Snap to Grid (20px): ON" } else { "Snap to Grid (20px): OFF" };
            add_item(&box_m, lbl, Box::new(move || { let n = !sf.get(); sf.set(n); set_cfg_kv("snap", if n { "1" } else { "0" }); }));
        }
        for (k, label, w, _, _) in all_wins.iter() {
            let txt = format!("{}{}", if w.is_visible() { "✓ " } else { "   " }, label);
            let wc = w.clone(); let ks = *k;
            add_item(&box_m, &txt, Box::new(move || { let n = !wc.is_visible(); wc.set_visible(n); set_cfg_kv(ks, if n { "1" } else { "0" }); }));
        }
        {
            let aw = all_wins.clone();
            add_item(&box_m, "Reset All Positions", Box::new(move || {
                for (k, _, w, pos, (dx, dy)) in aw.iter() {
                    *pos.borrow_mut() = (*dx, *dy); w.set_margin(Edge::Left, *dx); w.set_margin(Edge::Top, *dy);
                    set_cfg_kv(&format!("{}_pos", k), &format!("{},{}", dx, dy));
                }
            }));
        }
        add_item(&box_m, "Widget Settings...", Box::new(|| { let _ = Command::new("sh").args(["-c", "echo widgets > \"$HOME/.cache/mocha-settings-tab\"; pkill -x mocha-settings || true; MOCHA_TAB=widgets nohup mocha-settings >/dev/null 2>&1 &"]).spawn(); }));
        p_c.set_child(Some(&box_m));
        p_c.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        p_c.popup();
    });
    target.add_controller(gc);
}

fn main() {
    let app = Application::builder().application_id("org.niri.mocha.widgets").build();
    app.connect_activate(|app| {
        let cfg = load_cfg();
        let snap_flag = Rc::new(Cell::new(cfg.snap));
        let (bg, fg, sub, acc, rgb) = read_palette();
        let (mut scr_w, mut scr_h) = (1366, 768);
        if let Some(d) = gtk4::gdk::Display::default() {
            if let Some(mon) = d.monitors().item(0).and_downcast::<gtk4::gdk::Monitor>() {
                let g = mon.geometry();
                if g.width() > 0 && g.height() > 0 { scr_w = g.width(); scr_h = g.height(); }
            }
            let css = format!(
                "window.nw-win, window.nw-win.background {{ background: transparent; }}
                 .nw-card {{ background-color: alpha({bg}, {op}); border: 1px solid alpha({acc}, 0.28); border-radius: 18px; padding: 14px 18px; }}
                 .nw-mond-day {{ font-family: 'Anurati', 'Montserrat', 'JetBrainsMono Nerd Font', sans-serif; font-size: 25pt; font-weight: 700; color: {fg}; letter-spacing: 6px; }}
                 .nw-mond-date {{ font-size: 9pt; font-weight: 600; color: {acc}; letter-spacing: 3px; }}
                 .nw-mond-time {{ font-size: 15pt; font-weight: 700; color: {fg}; letter-spacing: 2px; }}
                 .nw-mond-wx {{ font-size: 8.5pt; font-weight: 600; color: {sub}; letter-spacing: 2px; }}
                 .nw-title {{ font-size: 10pt; font-weight: 700; color: {fg}; }}
                 .nw-sub {{ font-size: 8.5pt; color: {sub}; }}
                 .nw-mbtn {{ background: alpha({acc}, 0.16); color: {fg}; border: none; border-radius: 10px; padding: 4px 10px; min-height: 24px; }}
                 .nw-mbtn:hover {{ background: alpha({acc}, 0.32); }}
                 textview.nw-note, textview.nw-note text {{ background: transparent; color: {fg}; font-size: 9.2pt; }}
                 .nw-cal-day {{ font-size: 8.5pt; color: {fg}; padding: 3px 6px; border-radius: 7px; }}
                 .nw-cal-today {{ background: {acc}; color: {bg}; font-weight: 700; }}
                 popover.nw-pop, popover.nw-pop.background {{ background: transparent; box-shadow: none; }} popover.nw-pop > contents {{ background-color: alpha({bg}, 0.96); border: 1px solid alpha({acc}, 0.35); border-radius: 14px; padding: 6px; }}
                 .nw-mitem {{ background: transparent; color: {fg}; border: none; border-radius: 8px; padding: 5px 10px; min-height: 24px; font-size: 8.8pt; }}
                 .nw-mitem:hover {{ background: alpha({acc}, 0.22); }}",
                bg = bg, fg = fg, sub = sub, acc = acc, op = cfg.opacity
            );
            let prov = CssProvider::new(); prov.load_from_data(&css);
            gtk4::style_context_add_provider_for_display(&d, &prov, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }

        let (w_mond, p_mond, d_mond) = make_widget_win(app, "mond_pos", (scr_w / 2 - 190).max(20), 28, scr_w, scr_h, snap_flag.clone(), false);
        let b_mond = GtkBox::new(Orientation::Vertical, 4); b_mond.set_halign(Align::Center);
        let lbl_day = Label::new(Some("T H U R S D A Y")); lbl_day.add_css_class("nw-mond-day");
        let lbl_date = Label::new(Some("17 DECEMBER, 2026")); lbl_date.add_css_class("nw-mond-date");
        let lbl_time = Label::new(Some("11:45 PM")); lbl_time.add_css_class("nw-mond-time");
        let wx_str = Arc::new(Mutex::new(String::from("COLOMBO  •  --°C")));
        let lbl_wx = Label::new(Some("COLOMBO  •  --°C")); lbl_wx.add_css_class("nw-mond-wx");
        for w in [&lbl_day, &lbl_date, &lbl_time, &lbl_wx] { b_mond.append(w); }
        w_mond.set_child(Some(&b_mond));
        if cfg.mond_on { w_mond.present(); }
        { let wx_c = wx_str.clone(); thread::spawn(move || loop { let s = fetch_colombo_weather(); if let Ok(mut g) = wx_c.lock() { *g = s; } thread::sleep(Duration::from_secs(1800)); }); }

        let bands = Arc::new(Mutex::new([0.04f64; 24])); start_audio_thread(bands.clone());
        let (w_media, p_media, d_media) = make_widget_win(app, "media_pos", 20, (scr_h - 210).max(20), scr_w, scr_h, snap_flag.clone(), false);
        let c_media = GtkBox::new(Orientation::Vertical, 6); c_media.add_css_class("nw-card"); c_media.set_size_request(280, -1);
        let lbl_track = Label::new(Some("Nothing Playing")); lbl_track.add_css_class("nw-title"); lbl_track.set_xalign(0.0); lbl_track.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        let lbl_art = Label::new(Some("MPRIS / PipeWire")); lbl_art.add_css_class("nw-sub"); lbl_art.set_xalign(0.0); lbl_art.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        let viz = DrawingArea::new(); viz.set_content_height(42); viz.set_hexpand(true);
        {
            let b_c = bands.clone();
            viz.set_draw_func(move |_, cr, w, h| {
                let vals = b_c.lock().map(|g| *g).unwrap_or([0.04; 24]); let gap = 3.0;
                let bw = ((w as f64 - gap * 23.0) / 24.0).max(2.0);
                for (i, &v) in vals.iter().enumerate() {
                    let bh = (v * (h as f64 - 4.0)).max(3.0);
                    cr.set_source_rgba(rgb.0, rgb.1, rgb.2, 0.35 + 0.65 * v);
                    cr.rectangle(i as f64 * (bw + gap), h as f64 - bh, bw, bh); let _ = cr.fill();
                }
            });
        }
        let ctrl_row = GtkBox::new(Orientation::Horizontal, 8);
        for (txt, cmd) in [("", "previous"), (" / ", "play-pause"), ("", "next")] {
            let b = Button::with_label(txt); b.add_css_class("nw-mbtn"); let c_str = cmd.to_string();
            b.connect_clicked(move |_| { let _ = Command::new("playerctl").arg(&c_str).spawn(); }); ctrl_row.append(&b);
        }
        c_media.append(&lbl_track); c_media.append(&lbl_art); c_media.append(&viz); c_media.append(&ctrl_row);
        w_media.set_child(Some(&c_media)); if cfg.media_on { w_media.present(); }

        let stats = Rc::new(RefCell::new((0.0f64, read_mem_pct(), read_disk_pct(), read_bat_pct())));
        let (w_sys, p_sys, d_sys) = make_widget_win(app, "sys_pos", (scr_w - 290).max(20), 20, scr_w, scr_h, snap_flag.clone(), false);
        let c_sys = GtkBox::new(Orientation::Horizontal, 10); c_sys.add_css_class("nw-card");
        let sys_da = DrawingArea::new(); sys_da.set_content_width(240); sys_da.set_content_height(72);
        {
            let st_c = stats.clone();
            sys_da.set_draw_func(move |_, cr, _w, h| {
                let (cpu, ram, dsk, bat) = *st_c.borrow();
                let mut items = vec![("CPU", cpu), ("RAM", ram), ("DSK", dsk)];
                if let Some(bp) = bat { items.push(("BAT", bp)); }
                let step = 240.0 / items.len() as f64;
                for (i, (name, val)) in items.iter().enumerate() {
                    let cx = step * (i as f64 + 0.5); let cy = h as f64 * 0.44; let r = 20.0;
                    cr.set_line_width(4.2);
                    cr.set_source_rgba(rgb.0, rgb.1, rgb.2, 0.18); cr.new_sub_path(); cr.arc(cx, cy, r, 0.0, 2.0 * PI); let _ = cr.stroke();
                    cr.set_source_rgba(rgb.0, rgb.1, rgb.2, 0.92); cr.new_sub_path(); cr.arc(cx, cy, r, -PI / 2.0, -PI / 2.0 + 2.0 * PI * val.clamp(0.0, 1.0)); let _ = cr.stroke();
                    cr.set_source_rgba(0.85, 0.87, 0.95, 0.95); cr.set_font_size(9.5);
                    cr.move_to(cx - 11.0, cy + 3.5); let _ = cr.show_text(&format!("{:.0}%", val * 100.0));
                    cr.set_font_size(8.2); cr.move_to(cx - 10.0, h as f64 - 3.0); let _ = cr.show_text(name);
                }
            });
        }
        c_sys.append(&sys_da); w_sys.set_child(Some(&c_sys)); if cfg.sys_on { w_sys.present(); }

        let (w_note, p_note, d_note) = make_widget_win(app, "note_pos", (scr_w - 280).max(20), (scr_h - 190).max(20), scr_w, scr_h, snap_flag.clone(), true);
        let c_note = GtkBox::new(Orientation::Vertical, 6); c_note.add_css_class("nw-card"); c_note.set_size_request(240, 120);
        let nhdr = Label::new(Some("SCRATCHPAD")); nhdr.add_css_class("nw-mond-date"); nhdr.set_xalign(0.0);
        let note_path = format!("{}/.cache/niri-note.txt", env::var("HOME").unwrap_or_default());
        let tv = TextView::new(); tv.add_css_class("nw-note"); tv.set_wrap_mode(gtk4::WrapMode::WordChar);
        if let Ok(saved) = fs::read_to_string(&note_path) { tv.buffer().set_text(&saved); }
        { let np = note_path.clone(); tv.buffer().connect_changed(move |buf| { let _ = fs::write(&np, buf.text(&buf.start_iter(), &buf.end_iter(), false).as_str()); }); }
        let sc = ScrolledWindow::builder().vexpand(true).hexpand(true).build(); sc.set_child(Some(&tv));
        c_note.append(&nhdr); c_note.append(&sc); w_note.set_child(Some(&c_note)); if cfg.note_on { w_note.present(); }

        let (w_net, p_net, d_net) = make_widget_win(app, "net_pos", 20, 20, scr_w, scr_h, snap_flag.clone(), false);
        let c_net = GtkBox::new(Orientation::Vertical, 4); c_net.add_css_class("nw-card"); c_net.set_size_request(210, -1);
        let net_hdr = Label::new(Some("NETWORK & UPTIME")); net_hdr.add_css_class("nw-mond-date"); net_hdr.set_xalign(0.0);
        let lbl_net = Label::new(Some("↓ 0 KB/s   ↑ 0 KB/s")); lbl_net.add_css_class("nw-title"); lbl_net.set_xalign(0.0);
        let lbl_up = Label::new(Some(&read_uptime())); lbl_up.add_css_class("nw-sub"); lbl_up.set_xalign(0.0);
        c_net.append(&net_hdr); c_net.append(&lbl_net); c_net.append(&lbl_up);
        w_net.set_child(Some(&c_net)); if cfg.net_on { w_net.present(); }

        let (w_cal, p_cal, d_cal) = make_widget_win(app, "cal_pos", (scr_w - 290).max(20), 140, scr_w, scr_h, snap_flag.clone(), false);
        let c_cal = GtkBox::new(Orientation::Vertical, 6); c_cal.add_css_class("nw-card");
        let cal_hdr = Label::new(Some("DECEMBER 2026")); cal_hdr.add_css_class("nw-mond-date"); cal_hdr.set_xalign(0.0);
        let grid = Grid::new(); grid.set_column_spacing(4); grid.set_row_spacing(3);
        if let Ok(dt) = glib::DateTime::now_local() {
            if let Ok(mh) = dt.format("%B %Y") { cal_hdr.set_text(&mh.to_uppercase()); }
            let today = dt.day_of_month(); let yr = dt.year(); let mo = dt.month();
            for (ci, dname) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
                let l = Label::new(Some(dname)); l.add_css_class("nw-sub"); grid.attach(&l, ci as i32, 0, 1, 1);
            }
            if let Ok(first) = glib::DateTime::from_local(yr, mo, 1, 12, 0, 0.0) {
                let start_col = (first.day_of_week() - 1).max(0);
                let days_in_mo = match mo { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, 2 => if (yr % 4 == 0 && yr % 100 != 0) || (yr % 400 == 0) { 29 } else { 28 }, _ => 30 };
                for day in 1..=days_in_mo {
                    let slot = start_col + day - 1;
                    let l = Label::new(Some(&day.to_string())); l.add_css_class("nw-cal-day");
                    if day == today { l.add_css_class("nw-cal-today"); }
                    grid.attach(&l, slot % 7, 1 + slot / 7, 1, 1);
                }
            }
        }
        c_cal.append(&cal_hdr); c_cal.append(&grid); w_cal.set_child(Some(&c_cal)); if cfg.cal_on { w_cal.present(); }

        let all_wins = Rc::new(vec![
            ("mond", "Mond Clock & Weather", w_mond.clone(), p_mond, d_mond),
            ("media", "Music & Visualizer", w_media.clone(), p_media, d_media),
            ("sys", "System Rings", w_sys.clone(), p_sys, d_sys),
            ("note", "Scratchpad Note", w_note.clone(), p_note, d_note),
            ("net", "Network & Uptime", w_net.clone(), p_net, d_net),
            ("cal", "Mini Calendar", w_cal.clone(), p_cal, d_cal),
        ]);
        for (k, _, w, _, _) in all_wins.iter() { attach_ctx_menu(w, k, snap_flag.clone(), all_wins.clone()); }

        let viz_c = viz.clone(); let bands_tick = bands.clone();
        glib::timeout_add_local(Duration::from_millis(25), move || {
            if let Ok(b) = bands_tick.lock() { if b.iter().any(|&v| v > 0.045) { viz_c.queue_draw(); } }
            glib::ControlFlow::Continue
        });

        let prev_cpu = Rc::new(RefCell::new(read_cpu_times()));
        let prev_net = Rc::new(RefCell::new(read_net_bytes()));
        glib::timeout_add_local(Duration::from_secs(1), move || {
            if let Ok(dt) = glib::DateTime::now_local() {
                if let Ok(d) = dt.format("%A") { lbl_day.set_text(&d.to_uppercase().chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" ")); }
                if let Ok(ds) = dt.format("%d %B, %Y") { lbl_date.set_text(&ds.to_uppercase()); }
                if let Ok(ts) = dt.format("%I:%M:%S %p") { lbl_time.set_text(&ts); }
            }
            if let Ok(w) = wx_str.lock() { lbl_wx.set_text(&w); }
let (i1, t1) = *prev_cpu.borrow(); let (i2, t2) = read_cpu_times(); *prev_cpu.borrow_mut() = (i2, t2);
let cpu = (1.0 - (i2.saturating_sub(i1) as f64 / t2.saturating_sub(t1).max(1) as f64)).clamp(0.0, 1.0);
*stats.borrow_mut() = (cpu, read_mem_pct(), read_disk_pct(), read_bat_pct());
sys_da.queue_draw();
let (rx1, tx1) = *prev_net.borrow(); let (rx2, tx2) = read_net_bytes(); *prev_net.borrow_mut() = (rx2, tx2);
lbl_net.set_text(&format!("↓ {}   ↑ {}", fmt_rate(rx2.saturating_sub(rx1)), fmt_rate(tx2.saturating_sub(tx1))));
lbl_up.set_text(&read_uptime());
if let Ok(out) = Command::new("playerctl").args(["metadata", "--format", "{{title}}|||{{artist}}"]).output() {
if out.status.success() {
if let Some((t, a)) = String::from_utf8_lossy(&out.stdout).trim().split_once("|||") {
lbl_track.set_text(if t.is_empty() { "Playing" } else { t }); lbl_art.set_text(a);
}
}
}
glib::ControlFlow::Continue
});
});
app.run();
}
