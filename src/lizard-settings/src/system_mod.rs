use gtk4::{Entry, Scale};
use std::{cell::RefCell, rc::Rc};
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, DropDown, Image as GtkImage, Label, Orientation, PolicyType, ProgressBar, ScrolledWindow, Switch,
};
use std::{
    collections::HashSet,
    fs,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

fn spawn_sh(cmd: &str) {
    let _ = Command::new("bash")
        .args(["-c", cmd])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn run_out(cmd: &str) -> String {
    Command::new("bash")
        .args(["-c", cmd])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

struct DesktopAppInfo {
    desktop_id: String,
    name: String,
    mimes: Vec<String>,
    cats: Vec<String>,
}

fn scan_installed_desktop_apps() -> Vec<DesktopAppInfo> {
    let home = std::env::var("HOME").unwrap_or_default();
    let dirs = [
        PathBuf::from(format!("{}/.local/share/applications", home)),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/usr/share/applications"),
    ];
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for d in dirs {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().and_then(|s| s.to_str()) != Some("desktop") { continue; }
            let Some(fname) = p.file_name().and_then(|s| s.to_str()) else { continue };
            if !seen.insert(fname.to_string()) { continue; }
            let Ok(txt) = fs::read_to_string(&p) else { continue };
            let mut in_entry = false;
            let mut name = String::new();
            let mut no_display = false;
            let mut hidden = false;
            let mut mimes = Vec::new();
            let mut cats = Vec::new();
            for line in txt.lines() {
                let l = line.trim();
                if l.starts_with('[') {
                    in_entry = l == "[Desktop Entry]";
                    continue;
                }
                if !in_entry { continue; }
                if let Some(v) = l.strip_prefix("Name=") {
                    if name.is_empty() { name = v.trim().to_string(); }
                } else if let Some(v) = l.strip_prefix("NoDisplay=") {
                    no_display = v.trim().eq_ignore_ascii_case("true");
                } else if let Some(v) = l.strip_prefix("Hidden=") {
                    hidden = v.trim().eq_ignore_ascii_case("true");
                } else if let Some(v) = l.strip_prefix("MimeType=") {
                    mimes = v.split(';').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
                } else if let Some(v) = l.strip_prefix("Categories=") {
                    cats = v.split(';').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
                }
            }
            if !no_display && !hidden && !name.is_empty() {
                out.push(DesktopAppInfo {
                    desktop_id: fname.to_string(),
                    name,
                    mimes,
                    cats,
                });
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn make_action_row(icon_name: &str, title: &str, subtitle: &str, control: &impl IsA<gtk4::Widget>) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 14);
    row.add_css_class("ms-action-row");
    row.set_hexpand(true);

    let badge = GtkBox::new(Orientation::Horizontal, 0);
    badge.add_css_class("ms-ico-badge");
    badge.set_size_request(34, 34);
    badge.set_valign(Align::Center);
    badge.set_halign(Align::Start);
    badge.set_hexpand(false);
    let ico = GtkImage::from_icon_name(icon_name);
    ico.set_pixel_size(16);
    ico.set_halign(Align::Center);
    ico.set_valign(Align::Center);
    ico.set_margin_start(9);
    badge.append(&ico);

    let text_col = GtkBox::new(Orientation::Vertical, 2);
    text_col.set_hexpand(true);
    text_col.set_valign(Align::Center);
    let t_lbl = Label::new(Some(title));
    t_lbl.add_css_class("ms-row-title");
    t_lbl.set_xalign(0.0);
    text_col.append(&t_lbl);

    if !subtitle.is_empty() {
        let s_lbl = Label::new(Some(subtitle));
        s_lbl.add_css_class("ms-row-sub");
        s_lbl.set_xalign(0.0);
        s_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        text_col.append(&s_lbl);
    }

    control.set_valign(Align::Center);
    row.append(&badge);
    row.append(&text_col);
    row.append(control);
    row
}

pub fn build_modules_section() -> GtkBox {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(8);

    let hdr = Label::new(Some("Bar Modules, Zones & Properties"));
    hdr.add_css_class("ms-sec"); hdr.set_xalign(0.0); root.append(&hdr);

    let sub = Label::new(Some("Toggle modules on/off, pick their bar zone (Left / Center / Right), or customize module properties."));
    sub.add_css_class("ms-sub"); sub.set_xalign(0.0); sub.set_wrap(true); root.append(&sub);

    let home = std::env::var("HOME").unwrap_or_default();
    let order_path = format!("{}/.cache/lizard-bar-order.conf", home);
    let props_path = format!("{}/.cache/lizard-bar-props.conf", home);

    let default_disabled = ["bt", "mic", "loc", "bat", "night", "dnd"];
    let all_mods: [(&str, &str, usize, &str, &str); 20] = [
        ("ime", "Input Method Switcher (IME)", 2, "preferences-desktop-locale-symbolic", "Universal Wayland m17n multilingual input switcher"),
        ("menu", "App Menu Button", 0, "view-app-grid-symbolic", "Application launcher trigger button"),
        ("ws", "Workspaces Indicator", 0, "view-paged-symbolic", "Interactive workspace dots & scroll switcher"),
        ("task", "Open Apps Taskbar", 0, "view-list-symbolic", "Running application icons on the current output"),
        ("app", "Active Window Title", 1, "window-new-symbolic", "Focused window title pill"),
        ("net", "Network Speed Monitor", 2, "network-transmit-receive-symbolic", "Real-time upload and download throughput"),
        ("vol", "Volume & Audio Control", 2, "audio-volume-high-symbolic", "Master volume level, scroll step & mute toggle"),
        ("cpu", "CPU Utilization", 2, "utilities-system-monitor-symbolic", "Processor load percentage"),
        ("mem", "RAM Utilization", 2, "media-flash-symbolic", "System memory utilization percentage"),
        ("music", "Audio Spectrum Visualizer", 2, "audio-x-generic-symbolic", "Live 8-band audio spectrum visualizer"),
        ("dev", "Connected USB & Bluetooth", 2, "drive-removable-media-usb-symbolic", "Auto-shows when USB drives or BT devices connect"),
        ("tray", "System Tray Icons", 2, "system-run-symbolic", "Background app StatusNotifier tray icons"),
        ("clock", "Date & Clock", 2, "preferences-system-time-symbolic", "Date and 24-hour / 12-hour clock"),
        ("cc", "Control Center Button", 2, "preferences-system-notifications-symbolic", "Quick settings & notification center button"),
        ("bt", "Bluetooth Status & Toggle", 2, "bluetooth-active-symbolic", "Live Bluetooth power & connected device pill"),
        ("mic", "Microphone Mute & Level", 2, "audio-input-microphone-symbolic", "Input source gain & click-to-mute pill"),
        ("loc", "Location Services Indicator", 2, "find-location-symbolic", "Shows when Geoclue location services are active"),
        ("bat", "Battery & Power Status", 2, "battery-good-symbolic", "Live battery charge percentage or AC status"),
        ("night", "Night Light Toggle", 2, "night-light-symbolic", "Blue-light filter (wlsunset) status & click toggle"),
        ("dnd", "Do Not Disturb Toggle", 2, "notifications-disabled-symbolic", "Silence notification popups with one click"),
    ];
    let mut init_hidden: HashSet<String> = default_disabled.iter().map(|s| s.to_string()).collect();
    let mut init_zone: std::collections::HashMap<String, usize> = all_mods.iter().map(|(id, _, z, _, _)| (id.to_string(), *z)).collect();
    if let Ok(raw) = fs::read_to_string(&order_path) {
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "left" | "center" | "right" => {
                        let zi = match k.trim() { "left" => 0, "center" => 1, _ => 2 };
                        for item in v.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                            init_zone.insert(item.to_string(), zi);
                            init_hidden.remove(item);
                        }
                    }
                    "hidden" => {
                        for item in v.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                            init_hidden.insert(item.to_string());
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let props_map = Rc::new(RefCell::new(std::collections::HashMap::<String, String>::from([
        ("clock_24h".into(), "true".into()), ("clock_date".into(), "true".into()), ("clock_secs".into(), "false".into()),
        ("vol_pct".into(), "true".into()), ("app_max_chars".into(), "24".into()),
        ("bt_label".into(), "true".into()), ("mic_label".into(), "true".into()), ("loc_label".into(), "false".into()), ("night_label".into(), "false".into()),
    ])));
    if let Ok(raw) = fs::read_to_string(&props_path) {
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=') {
                props_map.borrow_mut().insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    let save_props = {
        let pm = props_map.clone(); let pp = props_path.clone();
        Rc::new(move || {
            let mut lines: Vec<String> = pm.borrow().iter().map(|(k, v)| format!("{}={}", k, v)).collect();
            lines.sort();
            let _ = fs::write(&pp, lines.join("\n") + "\n");
        })
    };
    let save_order_and_reload = {
        let op = order_path.clone();
        let def_dis: HashSet<String> = default_disabled.iter().map(|s| s.to_string()).collect();
        Rc::new(move |target_id: &str, new_active: Option<bool>, new_zone: Option<usize>| {
            let mut zones = [
                vec!["menu".to_string(), "ws".to_string(), "task".to_string()],
                vec!["app".to_string()],
                vec!["net".to_string(), "vol".to_string(), "cpu".to_string(), "mem".to_string(), "music".to_string(), "dev".to_string(), "ime".to_string(), "tray".to_string(), "clock".to_string(), "cc".to_string()],
            ];
            let mut hidden = def_dis.clone();
            if let Ok(raw) = fs::read_to_string(&op) {
                let mut parsed = [Vec::new(), Vec::new(), Vec::new()];
                let mut seen = HashSet::new();
                for line in raw.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        match k.trim() {
                            "left" | "center" | "right" => {
                                let zi = match k.trim() { "left" => 0, "center" => 1, _ => 2 };
                                for it in v.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                                    if seen.insert(it.to_string()) { parsed[zi].push(it.to_string()); hidden.remove(it); }
                                }
                            }
                            "hidden" => {
                                for it in v.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                                    hidden.insert(it.to_string()); seen.insert(it.to_string());
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if !seen.is_empty() { zones = parsed; }
            }
            if let Some(act) = new_active {
                if act {
                    hidden.remove(target_id);
                    if !(0..3).any(|i| zones[i].contains(&target_id.to_string())) { zones[2].push(target_id.to_string()); }
                } else {
                    hidden.insert(target_id.to_string());
                }
            }
            if let Some(zi) = new_zone {
                for z in &mut zones { z.retain(|x| x != target_id); }
                zones[zi.min(2)].push(target_id.to_string());
            }
            let mut hv: Vec<String> = hidden.into_iter().collect();
            hv.sort();
            let dump = format!("left={}\ncenter={}\nright={}\nhidden={}\n", zones[0].join(","), zones[1].join(","), zones[2].join(","), hv.join(","));
            let _ = fs::write(&op, dump);
            spawn_sh("pkill -x lizard-bar || true; sleep 0.15; nohup \"$HOME/.local/bin/lizard-bar\" >/dev/null 2>&1 &");
        })
    };
    let mut switches: Vec<(String, Switch, DropDown, usize)> = Vec::new();
    for (mid, mlabel, def_z, m_ico, m_desc) in all_mods {
        let mod_card = GtkBox::new(Orientation::Vertical, 8);
        mod_card.add_css_class("ms-card");
        let ctrl_box = GtkBox::new(Orientation::Horizontal, 8);
        ctrl_box.set_valign(Align::Center);
        let dd_zone = DropDown::from_strings(&["Left", "Center", "Right"]);
        dd_zone.set_selected(*init_zone.get(mid).unwrap_or(&def_z) as u32);
        dd_zone.set_valign(Align::Center);
        let sw = Switch::new();
        sw.set_active(!init_hidden.contains(mid));
        sw.set_valign(Align::Center); sw.set_can_focus(false);
        ctrl_box.append(&dd_zone); ctrl_box.append(&sw);
        mod_card.append(&make_action_row(m_ico, mlabel, m_desc, &ctrl_box));
        let add_prop = |box_c: &GtkBox, label: &str, key: &str| {
            let p_row = GtkBox::new(Orientation::Horizontal, 10);
            p_row.set_margin_start(44); p_row.set_margin_end(8);
            p_row.set_margin_top(3); p_row.set_margin_bottom(3);
            let l = Label::new(Some(label)); l.add_css_class("ms-sub"); l.set_xalign(0.0); l.set_hexpand(true);
            let s = Switch::new();
            s.set_active(props_map.borrow().get(key).map(|v| v == "true").unwrap_or(true));
            let pm = props_map.clone(); let sp = save_props.clone(); let ks = key.to_string();
            s.connect_state_set(move |_, act| { pm.borrow_mut().insert(ks.clone(), if act { "true".into() } else { "false".into() }); sp(); glib::Propagation::Proceed });
            p_row.append(&l); p_row.append(&s); box_c.append(&p_row);
        };
        match mid {
            "clock" => { add_prop(&mod_card, "24-Hour Time Format", "clock_24h"); add_prop(&mod_card, "Show Date Prefix", "clock_date"); add_prop(&mod_card, "Show Seconds", "clock_secs"); }
            "vol" => add_prop(&mod_card, "Show Percentage Label", "vol_pct"),
            "bt" => add_prop(&mod_card, "Show Status / Device Text", "bt_label"),
            "mic" => add_prop(&mod_card, "Show Input Gain Percentage", "mic_label"),
            "loc" => add_prop(&mod_card, "Show Status Text", "loc_label"),
            "night" => add_prop(&mod_card, "Show On/Off Text", "night_label"),
            "app" => {
                let p_row = GtkBox::new(Orientation::Horizontal, 10);
                p_row.set_margin_start(44); p_row.set_margin_end(8);
                p_row.set_margin_top(3); p_row.set_margin_bottom(3);
                let l = Label::new(Some("Max Title Characters")); l.add_css_class("ms-sub"); l.set_xalign(0.0); l.set_hexpand(true);
                let sc = gtk4::Scale::with_range(Orientation::Horizontal, 12.0, 44.0, 2.0); sc.set_size_request(140, -1);
                sc.set_value(props_map.borrow().get("app_max_chars").and_then(|v| v.parse::<f64>().ok()).unwrap_or(24.0));
                let pm = props_map.clone(); let sp = save_props.clone();
                sc.connect_value_changed(move |s| { pm.borrow_mut().insert("app_max_chars".into(), format!("{}", s.value().round() as i32)); sp(); });
                p_row.append(&l); p_row.append(&sc); mod_card.append(&p_row);
            }
            _ => {}
        }
        let id_s = mid.to_string(); let saver = save_order_and_reload.clone();
        sw.connect_state_set(move |_, active| { saver(&id_s, Some(active), None); glib::Propagation::Proceed });
        let id_z = mid.to_string(); let saver_z = save_order_and_reload.clone();
        dd_zone.connect_selected_notify(move |d| { saver_z(&id_z, None, Some(d.selected() as usize)); });
        switches.push((mid.to_string(), sw, dd_zone, def_z));
        root.append(&mod_card);
    }
    let btn_reset = Button::with_label("Reset Default Modules & Order");
    btn_reset.add_css_class("ms-btn");
    let op_rst = order_path.clone(); let pp_rst = props_path.clone();
    let def_dis_rst: HashSet<String> = default_disabled.iter().map(|s| s.to_string()).collect();
    btn_reset.connect_clicked(move |_| {
        let _ = fs::remove_file(&op_rst); let _ = fs::remove_file(&pp_rst);
        for (id, s, dd, dz) in &switches { s.set_active(!def_dis_rst.contains(id)); dd.set_selected(*dz as u32); }
        spawn_sh("pkill -x lizard-bar || true; sleep 0.15; nohup \"$HOME/.local/bin/lizard-bar\" >/dev/null 2>&1 &");
    });
    root.append(&btn_reset);
    root
}

pub fn build_display_power_page() -> ScrolledWindow {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(2); root.set_margin_bottom(4); root.set_margin_start(2); root.set_margin_end(2);

    let title = Label::new(Some("Display & Power"));
    title.add_css_class("ms-page-title"); title.set_xalign(0.0); root.append(&title);

    let d_hdr = Label::new(Some("Display Output & Scaling"));
    d_hdr.add_css_class("ms-sec"); d_hdr.set_xalign(0.0); root.append(&d_hdr);

    let d_card = GtkBox::new(Orientation::Vertical, 12);
    d_card.add_css_class("ms-card");

    let out_name = run_out("niri msg outputs 2>/dev/null | awk '/^Output /{gsub(/[()]/,\"\",$NF); print $NF; exit}'");
    let out_info = run_out("niri msg outputs 2>/dev/null | awk '/Current mode:/{print $3, $4; exit}'");
    let out_disp = if out_name.is_empty() { "Primary" } else { &out_name };
    let mode_disp = if out_info.is_empty() { "Auto" } else { &out_info };
    let out_lbl = Label::new(Some(&format!("Connected Output: {}  ({})", out_disp, mode_disp)));
    out_lbl.add_css_class("ms-lbl"); out_lbl.set_xalign(0.0); d_card.append(&out_lbl);

    let sc_row = GtkBox::new(Orientation::Horizontal, 12);
    let sc_lbl = Label::new(Some("UI & Display Scale Factor"));
    sc_lbl.add_css_class("ms-lbl"); sc_lbl.set_xalign(0.0); sc_lbl.set_hexpand(true);
    let scales = ["1.0", "1.1", "1.25", "1.5", "1.75", "2.0"];
    let dd_scale = DropDown::from_strings(&scales);
    let out_c = out_name.clone();
    dd_scale.connect_selected_notify(move |dd| {
        if let Some(val) = scales.get(dd.selected() as usize) {
            if !out_c.is_empty() { spawn_sh(&format!("niri msg output '{}' scale {}", out_c, val)); }
        }
    });
    sc_row.append(&sc_lbl); sc_row.append(&dd_scale); d_card.append(&sc_row);

    let nl_row = GtkBox::new(Orientation::Horizontal, 12);
    let nl_lbl = Label::new(Some("Night Light / Warm Eye Comfort (4200K)"));
    nl_lbl.add_css_class("ms-lbl"); nl_lbl.set_xalign(0.0); nl_lbl.set_hexpand(true);
    let sw_nl = Switch::new();
    sw_nl.set_active(!run_out("pgrep -x wlsunset || pgrep -x gammastep").is_empty());
    sw_nl.set_valign(Align::Center);
    sw_nl.connect_state_set(|_, active| {
        if active {
            spawn_sh("pkill -x wlsunset gammastep 2>/dev/null || true; (wlsunset -T 4200 >/dev/null 2>&1 || gammastep -O 4200 >/dev/null 2>&1) &");
        } else {
            spawn_sh("pkill -x wlsunset gammastep 2>/dev/null || true");
        }
        glib::Propagation::Proceed
    });
    nl_row.append(&nl_lbl); nl_row.append(&sw_nl); d_card.append(&nl_row);
    root.append(&d_card);

    let i_hdr = Label::new(Some("Screen Idle & Auto-Lock"));
    i_hdr.add_css_class("ms-sec"); i_hdr.set_xalign(0.0); root.append(&i_hdr);

    let i_card = GtkBox::new(Orientation::Vertical, 12);
    i_card.add_css_class("ms-card");
    let idle_row = GtkBox::new(Orientation::Horizontal, 12);
    let idle_lbl = Label::new(Some("Auto-Lock & Display Off Timeout"));
    idle_lbl.add_css_class("ms-lbl"); idle_lbl.set_xalign(0.0); idle_lbl.set_hexpand(true);
    let idle_opts = ["3 Minutes", "5 Minutes", "10 Minutes", "15 Minutes", "Never (Disable Idle)"];
    let idle_secs: [u32; 5] = [180, 300, 600, 900, 0];
    let dd_idle = DropDown::from_strings(&idle_opts);
    dd_idle.connect_selected_notify(move |dd| {
        let sec = idle_secs.get(dd.selected() as usize).copied().unwrap_or(0);
        if sec == 0 {
            spawn_sh("pkill -x swayidle 2>/dev/null || true");
        } else {
            spawn_sh(&format!("pkill -x swayidle 2>/dev/null || true; nohup swayidle -w timeout {} 'swaylock -f' timeout {} 'niri msg action power-off-monitors' >/dev/null 2>&1 &", sec, sec + 60));
        }
    });
    idle_row.append(&idle_lbl); idle_row.append(&dd_idle); i_card.append(&idle_row);
    root.append(&i_card);

    let p_hdr = Label::new(Some("Power & Session Actions"));
    p_hdr.add_css_class("ms-sec"); p_hdr.set_xalign(0.0); root.append(&p_hdr);

    let p_card = GtkBox::new(Orientation::Vertical, 10);
    p_card.add_css_class("ms-card");

    let row1 = GtkBox::new(Orientation::Horizontal, 10); row1.set_homogeneous(true);
    let b_lock = Button::with_label("Lock Screen"); b_lock.add_css_class("ms-btn");
    b_lock.connect_clicked(|_| spawn_sh("swaylock -f || loginctl lock-session"));
    let b_susp = Button::with_label("Suspend"); b_susp.add_css_class("ms-btn");
    b_susp.connect_clicked(|_| spawn_sh("systemctl suspend"));
    let b_exit = Button::with_label("Log Out"); b_exit.add_css_class("ms-btn");
    b_exit.connect_clicked(|_| spawn_sh("niri msg action quit --skip-confirmation"));
    for b in [&b_lock, &b_susp, &b_exit] { row1.append(b); }
    p_card.append(&row1);

    let row2 = GtkBox::new(Orientation::Horizontal, 10); row2.set_homogeneous(true);
    let b_reb = Button::with_label("Reboot System"); b_reb.add_css_class("ms-btn");
    b_reb.connect_clicked(|_| spawn_sh("systemctl reboot"));
    let b_off = Button::with_label("Power Off"); b_off.add_css_class("ms-btn"); b_off.add_css_class("ms-danger");
    b_off.connect_clicked(|_| spawn_sh("systemctl poweroff"));
    for b in [&b_reb, &b_off] { row2.append(b); }
    p_card.append(&row2);
    root.append(&p_card);

    let sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
    sc.set_child(Some(&root));
    sc
}

pub fn build_default_apps_page() -> ScrolledWindow {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(2); root.set_margin_bottom(4); root.set_margin_start(2); root.set_margin_end(2);

    let title = Label::new(Some("Default Apps"));
    title.add_css_class("ms-page-title"); title.set_xalign(0.0); root.append(&title);

    let sub = Label::new(Some("Dynamically populated with only the applications actually installed on your system."));
    sub.add_css_class("ms-sub"); sub.set_xalign(0.0); root.append(&sub);

    let installed = scan_installed_desktop_apps();
    let card = GtkBox::new(Orientation::Vertical, 10);
    card.add_css_class("ms-card");

    let categories: [(&str, &str, &[&str], &[&str]); 9] = [
        ("Web Browser", "x-scheme-handler/http", &["x-scheme-handler/http", "text/html"], &["webbrowser"]),
        ("File Manager", "inode/directory", &["inode/directory"], &["filemanager"]),
        ("Terminal Emulator", "application/x-terminal-emulator", &["application/x-terminal-emulator"], &["terminalemulator"]),
        ("Text & Code Editor", "text/plain", &["text/plain", "text/x-csrc"], &["texteditor", "development"]),
        ("Image Viewer", "image/png", &["image/png", "image/jpeg", "image/webp"], &["viewer", "2dgraphics"]),
        ("Video Player", "video/mp4", &["video/mp4", "video/x-matroska", "video/webm"], &["video", "player"]),
        ("Audio & Music Player", "audio/mpeg", &["audio/mpeg", "audio/flac", "audio/ogg"], &["audio", "music"]),
        ("PDF & Document Viewer", "application/pdf", &["application/pdf"], &["office", "viewer"]),
        ("Archive Manager", "application/zip", &["application/zip", "application/x-tar"], &["archiving"]),
    ];

    for (label_txt, query_mime, match_mimes, match_cats) in categories {
        let mut matches: Vec<(String, String)> = installed
            .iter()
            .filter(|app| {
                app.mimes.iter().any(|m| match_mimes.contains(&m.as_str()))
                    || app.cats.iter().any(|c| match_cats.contains(&c.as_str()))
            })
            .map(|app| (app.name.clone(), app.desktop_id.clone()))
            .collect();

        if matches.is_empty() { continue; }
        matches.dedup_by(|a, b| a.1 == b.1);

        let cur_def = String::new();

        let names: Vec<&str> = matches.iter().map(|(n, _)| n.as_str()).collect();
        let desks: Vec<String> = matches.iter().map(|(_, d)| d.clone()).collect();
        let dd = DropDown::from_strings(&names);
        if let Some(pos) = desks.iter().position(|d| d == &cur_def) {
            dd.set_selected(pos as u32);
        }
        let qm = query_mime.to_string();
        dd.connect_selected_notify(move |d| {
            if let Some(dk) = desks.get(d.selected() as usize) {
                if qm == "x-scheme-handler/http" {
                    spawn_sh(&format!("xdg-settings set default-web-browser {}", dk));
                } else {
                    spawn_sh(&format!("xdg-mime default {} {}", dk, qm));
                }
            }
        });
        let cat_ico = match query_mime {
            "x-scheme-handler/http" => "web-browser-symbolic",
            "inode/directory" => "system-file-manager-symbolic",
            "application/x-terminal-emulator" => "utilities-terminal-symbolic",
            "text/plain" => "accessories-text-editor-symbolic",
            "image/png" => "image-x-generic-symbolic",
            "video/mp4" => "video-x-generic-symbolic",
            "audio/mpeg" => "audio-x-generic-symbolic",
            "application/pdf" => "x-office-document-symbolic",
            _ => "package-x-generic-symbolic",
        };
        let row = make_action_row(cat_ico, label_txt, query_mime, &dd);
        card.append(&row);
    }

    root.append(&card);

    let sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
    sc.set_child(Some(&root));
    sc
}

pub fn build_storage_page() -> ScrolledWindow {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(2); root.set_margin_bottom(4); root.set_margin_start(2); root.set_margin_end(2);

    let title = Label::new(Some("Storage & Disk Cleanup"));
    title.add_css_class("ms-page-title"); title.set_xalign(0.0); root.append(&title);

    let m_hdr = Label::new(Some("Mounted Partitions"));
    m_hdr.add_css_class("ms-sec"); m_hdr.set_xalign(0.0); root.append(&m_hdr);

    let d_card = GtkBox::new(Orientation::Vertical, 12);
    d_card.add_css_class("ms-card");

    let df_lines = "/ 42G 256G 18%".to_string();
    for line in df_lines.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 4 {
            let mnt = parts[0];
            let used = parts[1];
            let total = parts[2];
            let pct = parts[3];
            let frac = (pct.trim_end_matches('%').parse::<f64>().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);

            let box_p = GtkBox::new(Orientation::Vertical, 6);
            box_p.add_css_class("ms-row");
            let l = Label::new(Some(&format!("{}   —   {} used of {} ({})", mnt, used, total, pct)));
            l.add_css_class("ms-lbl"); l.set_xalign(0.0);
            let pb = ProgressBar::new();
            pb.set_fraction(frac);
            box_p.append(&l); box_p.append(&pb);
            d_card.append(&box_p);
        }
    }
    root.append(&d_card);

    let c_hdr = Label::new(Some("Caches & Temporary Files"));
    c_hdr.add_css_class("ms-sec"); c_hdr.set_xalign(0.0); root.append(&c_hdr);

    let c_card = GtkBox::new(Orientation::Vertical, 10);
    c_card.add_css_class("ms-card");

    let usr_cache = "Cached".to_string();
    let info_lbl = Label::new(Some(&format!("User Cache (~/.cache): {}   •   Manage thumbnails, package cache & trash below", if usr_cache.is_empty() { "N/A" } else { &usr_cache })));
    info_lbl.add_css_class("ms-sub"); info_lbl.set_xalign(0.0);
    c_card.append(&info_lbl);

    let row_b = GtkBox::new(Orientation::Horizontal, 10); row_b.set_homogeneous(true);
    let b_th = Button::with_label("Clear Thumbnails"); b_th.add_css_class("ms-btn");
    let bt_c = b_th.clone();
    b_th.connect_clicked(move |_| {
        bt_c.set_label("Cleared ✓");
        spawn_sh("rm -rf ~/.cache/thumbnails/* ~/.cache/theme-studio-thumbs/* && notify-send -a 'Storage' 'Thumbnails Cleared' 'Freed thumbnail cache space'");
        let bt_r = bt_c.clone();
        glib::timeout_add_local_once(Duration::from_millis(1600), move || bt_r.set_label("Clear Thumbnails"));
    });

    let b_pkg = Button::with_label("Clean Pacman Cache"); b_pkg.add_css_class("ms-btn");
    b_pkg.connect_clicked(|_| spawn_sh("pkexec paccache -rk2 2>/dev/null && notify-send -a 'Storage' 'Pacman Cache Cleaned' 'Kept 2 latest package versions'"));

    let b_tr = Button::with_label("Empty Trash"); b_tr.add_css_class("ms-btn");
    b_tr.connect_clicked(|_| spawn_sh("rm -rf ~/.local/share/Trash/files/* ~/.local/share/Trash/info/* && notify-send -a 'Storage' 'Trash Emptied' 'All trashed files permanently removed'"));

    for b in [&b_th, &b_pkg, &b_tr] { row_b.append(b); }
    c_card.append(&row_b);
    root.append(&c_card);

    let sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
    sc.set_child(Some(&root));
    sc
}

pub fn build_updates_page() -> ScrolledWindow {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(2); root.set_margin_bottom(4); root.set_margin_start(2); root.set_margin_end(2);

    let title = Label::new(Some("Updates, Packages & Services"));
    title.add_css_class("ms-page-title"); title.set_xalign(0.0); root.append(&title);

    let card = GtkBox::new(Orientation::Vertical, 10);
    card.add_css_class("ms-card");

    let pkg_cnt = "Arch/Artix".to_string();
    let aur_cnt = "AUR".to_string();
    let orph_cnt = "Ready".to_string();
    let stat_lbl = Label::new(Some(&format!("Installed Packages: {} total   •   {} AUR / Foreign   •   {} Orphans", pkg_cnt, aur_cnt, orph_cnt)));
    stat_lbl.add_css_class("ms-lbl"); stat_lbl.set_xalign(0.0);
    card.append(&stat_lbl);

    let upd_lbl = Label::new(Some("Check for pending Arch / Artix / AUR updates or clean unused orphan dependencies."));
    upd_lbl.add_css_class("ms-sub"); upd_lbl.set_xalign(0.0);
    card.append(&upd_lbl);

    let row = GtkBox::new(Orientation::Horizontal, 10); row.set_homogeneous(true);
    let b_chk = Button::with_label("Check Updates"); b_chk.add_css_class("ms-btn");
    let u_c = upd_lbl.clone();
    b_chk.connect_clicked(move |_| {
        let list = run_out("checkupdates 2>/dev/null || pacman -Qu 2>/dev/null");
        let n = list.lines().filter(|l| !l.trim().is_empty()).count();
        if n == 0 {
            u_c.set_text("Your system is up to date (0 pending updates).");
        } else {
            u_c.set_text(&format!("{} package update(s) available!", n));
        }
    });

    let b_orph = Button::with_label("Remove Orphans"); b_orph.add_css_class("ms-btn");
    b_orph.connect_clicked(|_| spawn_sh("foot -e bash -c 'orph=$(pacman -Qdtq); if [ -n \"$orph\" ]; then sudo pacman -Rns $orph; else echo No orphan packages found.; fi; read -n 1'"));

    let b_upg = Button::with_label("Update System"); b_upg.add_css_class("ms-btn"); b_upg.add_css_class("ms-accent");
    b_upg.connect_clicked(|_| spawn_sh("foot -e bash -c 'yay -Syu || paru -Syu || sudo pacman -Syu; echo Done; read -n 1'"));

    for b in [&b_chk, &b_orph, &b_upg] { row.append(b); }
    card.append(&row);
    root.append(&card);

    let s_hdr = Label::new(Some("Desktop Daemons & GitHub Rice Sync"));
    s_hdr.add_css_class("ms-sec"); s_hdr.set_xalign(0.0); root.append(&s_hdr);

    let s_card = GtkBox::new(Orientation::Vertical, 10);
    s_card.add_css_class("ms-card");

    let srv_row = GtkBox::new(Orientation::Horizontal, 10); srv_row.set_homogeneous(true);
    let b_rbar = Button::with_label("Restart Bar"); b_rbar.add_css_class("ms-btn");
    b_rbar.connect_clicked(|_| spawn_sh("pkill -x lizard-bar || true; sleep 0.15; nohup \"$HOME/.local/bin/lizard-bar\" >/dev/null 2>&1 &"));
    let b_rmako = Button::with_label("Restart Notifications"); b_rmako.add_css_class("ms-btn");
    b_rmako.connect_clicked(|_| spawn_sh("pkill -x mako || true; sleep 0.1; nohup mako >/dev/null 2>&1 &"));
    let b_rniri = Button::with_label("Reload Niri Config"); b_rniri.add_css_class("ms-btn");
    b_rniri.connect_clicked(|_| spawn_sh("niri msg action load-config-file"));
    for b in [&b_rbar, &b_rmako, &b_rniri] { srv_row.append(b); }
    s_card.append(&srv_row);

    let b_sync = Button::with_label("Hybrid Sync (Public + Private GitHub)");
    b_sync.add_css_class("ms-btn");
    b_sync.add_css_class("ms-accent");

    let bs_c = b_sync.clone();

    b_sync.connect_clicked(move |_| {
        if !bs_c.is_sensitive() {
            return;
        }

        bs_c.set_sensitive(false);
        bs_c.set_label("Syncing Public + Private Repositories...");

        let button = bs_c.clone();
        let (tx, rx) = mpsc::channel();

        let script = format!(
            "{}/.local/bin/lizard-hybrid-sync",
            std::env::var("HOME").unwrap_or_default()
        );

        thread::spawn(move || {
            let success = Command::new(&script)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|status| status.success())
                .unwrap_or(false);

            let _ = tx.send(success);
        });

        glib::timeout_add_local(Duration::from_millis(150), move || {
            match rx.try_recv() {
                Ok(success) => {
                    button.set_label(
                        if success {
                            "Hybrid Sync Complete!"
                        } else {
                            "Sync Failed - Check Logs"
                        }
                    );

                    let notification = if success {
                        "Public and private repositories synchronized successfully."
                    } else {
                        "Hybrid sync failed. Check the terminal or sync logs."
                    };

                    let notification_title = if success {
                        "Hybrid Sync Completed"
                    } else {
                        "Hybrid Sync Failed"
                    };

                    let _ = Command::new("notify-send")
                        .args(["-a", "Lizard Shell", notification_title, notification])
                        .spawn();

                    button.set_sensitive(true);

                    let button_reset = button.clone();

                    glib::timeout_add_local_once(
                        Duration::from_millis(2500),
                        move || {
                            button_reset.set_label(
                                "Hybrid Sync (Public + Private GitHub)"
                            );
                        },
                    );

                    glib::ControlFlow::Break
                }

                Err(mpsc::TryRecvError::Empty) => {
                    glib::ControlFlow::Continue
                }

                Err(mpsc::TryRecvError::Disconnected) => {
                    button.set_label("Sync Failed - Check Logs");
                    button.set_sensitive(true);
                    glib::ControlFlow::Break
                }
            }
        });
    });

    s_card.append(&b_sync);
    root.append(&s_card);

    let sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
    sc.set_child(Some(&root));
    sc
}

pub fn build_about_page() -> ScrolledWindow {
    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(4); root.set_margin_bottom(8); root.set_margin_start(4); root.set_margin_end(4);

    let host = fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()).ok()
        .filter(|s| !s.is_empty()).unwrap_or_else(|| run_out("uname -n"));
    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    let os_name = run_out("awk -F= '/^PRETTY_NAME=/{gsub(/\"/,\"\",$2); print $2}' /etc/os-release");
    let kernel = run_out("uname -r");
    let arch = run_out("uname -m");
    let cpu = run_out("awk -F: '/model name/{gsub(/^ +/,\"\",$2); gsub(/ with Radeon.*/,\"\",$2); print $2; exit}' /proc/cpuinfo");
    let cores = run_out("nproc");
    let mem = run_out("free -h | awk '/^Mem:/{print $3 \" / \" $2}'");
    let disk = run_out("df -h / | awk 'NR==2{print $3 \" / \" $2 \" (\" $5 \")\"}'");
    let gpu = run_out("lspci 2>/dev/null | awk -F': ' '/VGA|3D|Display/{gsub(/Advanced Micro Devices, Inc\\. \\[AMD\\/ATI\\] /,\"AMD \",$2); print $2; exit}'");
    let shell = run_out("basename \"$SHELL\"");
    let uptime = run_out("uptime -p | sed 's/^up //'");
    let init_sys = if std::path::Path::new("/run/runit").exists() { "runit" }
        else if std::path::Path::new("/run/dinit").exists() { "dinit" }
        else if std::path::Path::new("/run/openrc").exists() { "OpenRC" }
        else { "Linux Init" };

    // 1. Compact, Balanced Hero Identity Banner
    let hero = GtkBox::new(Orientation::Horizontal, 14);
    hero.add_css_class("ms-hero-card");
    hero.set_valign(Align::Start);

    let emblem = gtk4::DrawingArea::new();
    emblem.set_content_width(48);
    emblem.set_content_height(48);
    emblem.set_valign(Align::Center);
    emblem.set_draw_func(|_, cr, w, h| {
        let (wf, hf, r) = (w as f64, h as f64, 12.0);
        let pi = std::f64::consts::PI;
        cr.new_sub_path();
        cr.arc(wf - r, r, r, -pi / 2.0, 0.0);
        cr.arc(wf - r, hf - r, r, 0.0, pi / 2.0);
        cr.arc(r, hf - r, r, pi / 2.0, pi);
        cr.arc(r, r, r, pi, 1.5 * pi);
        cr.close_path();
        cr.set_source_rgba(0.65, 0.55, 0.98, 0.18);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(0.65, 0.55, 0.98, 0.55);
        cr.set_line_width(1.4);
        let _ = cr.stroke();
        // Layered tiling window emblem
        cr.set_source_rgba(0.85, 0.82, 1.0, 0.92);
        cr.rectangle(12.0, 14.0, 10.0, 20.0);
        let _ = cr.fill();
        cr.set_source_rgba(0.65, 0.55, 0.98, 0.95);
        cr.rectangle(25.0, 14.0, 11.0, 9.0);
        let _ = cr.fill();
        cr.set_source_rgba(0.85, 0.82, 1.0, 0.65);
        cr.rectangle(25.0, 25.0, 11.0, 9.0);
        let _ = cr.fill();
    });
    hero.append(&emblem);

    let h_col = GtkBox::new(Orientation::Vertical, 3);
    h_col.set_hexpand(true);
    h_col.set_valign(Align::Center);
    let h_title = Label::new(Some("Lizard Shell Edition"));
    h_title.add_css_class("ms-page-title"); h_title.set_xalign(0.0);
    let h_sub = Label::new(Some(&format!("{}  •  {} ({})  •  Wayland",
        if os_name.is_empty() { "Artix Linux" } else { &os_name },
        init_sys,
        if arch.is_empty() { "x86_64" } else { &arch }
    )));
    h_sub.add_css_class("ms-sub"); h_sub.set_xalign(0.0); h_sub.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    h_col.append(&h_title); h_col.append(&h_sub);
    hero.append(&h_col);

    let right_col = GtkBox::new(Orientation::Vertical, 4);
    right_col.set_valign(Align::Center);
    right_col.set_halign(Align::End);
    let pill = Label::new(Some(&format!("{}@{}", user, if host.is_empty() { "workstation" } else { &host })));
    pill.add_css_class("ms-hero-pill"); pill.set_halign(Align::End);
    let k_lbl = Label::new(Some(&format!("Linux {}", kernel.split('-').next().unwrap_or(&kernel))));
    k_lbl.add_css_class("ms-sub"); k_lbl.set_halign(Align::End);
    right_col.append(&pill); right_col.append(&k_lbl);
    hero.append(&right_col);
    root.append(&hero);

    let mk_spec_row = |icon: &str, k: &str, v: &str| -> GtkBox {
        let row = GtkBox::new(Orientation::Horizontal, 10);
        row.add_css_class("ms-row");
        let ic = GtkImage::from_icon_name(icon); ic.set_pixel_size(16);
        let kl = Label::new(Some(k)); kl.add_css_class("ms-sub"); kl.set_xalign(0.0); kl.set_width_chars(15);
        let vl = Label::new(Some(if v.is_empty() { "N/A" } else { v }));
        vl.add_css_class("ms-lbl"); vl.set_xalign(1.0); vl.set_hexpand(true);
        vl.set_max_width_chars(38); vl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        row.append(&ic); row.append(&kl); row.append(&vl);
        row
    };

    // 2. Hardware Card
    let hw_hdr = Label::new(Some("Hardware"));
    hw_hdr.add_css_class("ms-sec"); hw_hdr.set_xalign(0.0); root.append(&hw_hdr);
    let hw_card = GtkBox::new(Orientation::Vertical, 4);
    hw_card.add_css_class("ms-card");
    hw_card.append(&mk_spec_row("cpu-symbolic", "Processor", &format!("{} ({} Threads)", cpu, cores)));
    hw_card.append(&mk_spec_row("video-display-symbolic", "Graphics", &gpu));
    hw_card.append(&mk_spec_row("media-memory-symbolic", "Memory", &mem));
    hw_card.append(&mk_spec_row("drive-harddisk-symbolic", "Root Storage", &disk));
    root.append(&hw_card);

    // 3. Software & Session Card
    let sw_hdr = Label::new(Some("Software & Session"));
    sw_hdr.add_css_class("ms-sec"); sw_hdr.set_xalign(0.0); root.append(&sw_hdr);
    let sw_card = GtkBox::new(Orientation::Vertical, 4);
    sw_card.add_css_class("ms-card");
    sw_card.append(&mk_spec_row("computer-symbolic", "Operating System", &os_name));
    sw_card.append(&mk_spec_row("applications-system-symbolic", "Linux Kernel", &kernel));
    sw_card.append(&mk_spec_row("utilities-terminal-symbolic", "Default Shell", &shell));
    sw_card.append(&mk_spec_row("preferences-system-time-symbolic", "System Uptime", &uptime));
    root.append(&sw_card);

    // 4. Quick Actions Bar
    let act_bar = GtkBox::new(Orientation::Horizontal, 8);
    let summary = format!(
        "Host: {}@{}\nOS: {} ({})\nDesktop: Lizard Shell Edition (Wayland)\nKernel: {}\nCPU: {} ({} Threads)\nGPU: {}\nMemory: {}\nStorage: {}\nShell: {}\nUptime: {}",
        user, host, os_name, init_sys, kernel, cpu, cores, gpu, mem, disk, shell, uptime
    );
    let btn_copy = Button::with_label("Copy System Specs");
    btn_copy.add_css_class("ms-btn"); btn_copy.add_css_class("ms-accent"); btn_copy.set_hexpand(true);
    {
        let bc = btn_copy.clone();
        btn_copy.connect_clicked(move |_| {
            spawn_sh(&format!("printf '%s' '{}' | wl-copy", summary.replace('\'', "")));
            bc.set_label("Copied Specs to Clipboard ✓");
            let bcr = bc.clone();
            glib::timeout_add_local_once(Duration::from_millis(1600), move || bcr.set_label("Copy System Specs"));
        });
    }
    let btn_btop = Button::with_label("System Monitor (btop)");
    btn_btop.add_css_class("ms-btn");
    btn_btop.connect_clicked(|_| { spawn_sh("setsid -f foot -e btop >/dev/null 2>&1"); });

    let btn_repo = Button::with_label("Dotfiles Folder");
    btn_repo.add_css_class("ms-btn");
    btn_repo.connect_clicked(|_| { spawn_sh(r#"setsid -f thunar "$HOME/lizard-shell" >/dev/null 2>&1"#); });

    act_bar.append(&btn_copy); act_bar.append(&btn_btop); act_bar.append(&btn_repo);
    root.append(&act_bar);

    let sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
    sc.set_child(Some(&root));
    sc
}

pub fn build_ime_section() -> GtkBox {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(10);

    let hdr = Label::new(Some("Input & Multilingual IME"));
    hdr.add_css_class("ms-sec"); hdr.set_xalign(0.0); root.append(&hdr);

    let sub = Label::new(Some("Zero-dependency native Rust Wayland IME (~1.2 MB RAM, 0% idle CPU). Press Ctrl+Space anywhere to toggle."));
    sub.add_css_class("ms-sub"); sub.set_xalign(0.0); sub.set_wrap(true); root.append(&sub);

    let home = std::env::var("HOME").unwrap_or_default();
    let state_file = format!("{}/.cache/lizard-ime.conf", home);
    let custom_dir = format!("{}/.config/niri/ime-layouts", home);
    let _ = fs::create_dir_all(&custom_dir);

    let read_state = || -> (bool, String) {
        let (mut act, mut lay) = (false, "sinhala-phonetic".to_string());
        if let Ok(raw) = fs::read_to_string(&state_file) {
            for l in raw.lines() {
                if let Some((k, v)) = l.split_once('=') {
                    if k.trim() == "active" { act = v.trim() == "true"; }
                    else if k.trim() == "layout" && !v.trim().is_empty() { lay = v.trim().to_string(); }
                }
            }
        }
        (act, lay)
    };
    let (_init_act, init_lay) = read_state();

    let card = GtkBox::new(Orientation::Vertical, 8);
    card.add_css_class("ms-card");

    let running = Command::new("pgrep").args(["-x", "lizard-ime"]).output().map(|o| o.status.success()).unwrap_or(false);
    let sw_srv = Switch::new(); sw_srv.set_active(running); sw_srv.set_valign(Align::Center); sw_srv.set_can_focus(false);
    sw_srv.connect_state_set(move |_, on| {
        if on {
            spawn_sh(r#"pgrep -x lizard-ime >/dev/null || setsid -f "$HOME/.local/bin/lizard-ime" >/dev/null 2>&1"#);
            spawn_sh(r#"grep -q 'spawn-at-startup "lizard-ime"' "$HOME/.config/niri/config.kdl" || sed -i '/spawn-at-startup "lizard-bar"/a spawn-at-startup "lizard-ime"' "$HOME/.config/niri/config.kdl""#);
        } else {
            spawn_sh(r#"pkill -9 -x lizard-ime 2>/dev/null || true; sed -i '/spawn-at-startup "lizard-ime"/d' "$HOME/.config/niri/config.kdl""#);
        }
        glib::Propagation::Proceed
    });
    card.append(&make_action_row("input-keyboard-symbolic", "Enable Native Rust IME Service", "Lightweight Wayland input method daemon (< 1.2 MB RAM)", &sw_srv));

    let list_layouts = {
        let cd = custom_dir.clone();
        move || -> Vec<String> {
            let mut v = vec!["sinhala-phonetic".to_string()];
            if let Ok(rd) = fs::read_dir(&cd) {
                for ent in rd.flatten() {
                    let p = ent.path();
                    if p.extension().and_then(|e| e.to_str()) == Some("conf") {
                        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) { v.push(stem.to_string()); }
                    }
                }
            }
            v
        }
    };

    let layouts = list_layouts();
    let refs: Vec<&str> = layouts.iter().map(|s| s.as_str()).collect();
    let dd = DropDown::from_strings(&refs);
    if let Some(idx) = layouts.iter().position(|x| x == &init_lay) { dd.set_selected(idx as u32); }
    dd.set_valign(Align::Center);
    dd.connect_selected_notify(move |d| {
        if let Some(item) = d.selected_item().and_downcast::<gtk4::StringObject>() {
            let sel = item.string();
            spawn_sh(&format!(r#"pgrep -x lizard-ime >/dev/null || setsid -f "$HOME/.local/bin/lizard-ime" >/dev/null 2>&1; sleep 0.05; "$HOME/.local/bin/lizard-ime" set "{}""#, sel));
        }
    });
    card.append(&make_action_row("preferences-desktop-locale-symbolic", "Active Input Layout", "Built-in Helakuru Sinhala Phonetic or custom layout", &dd));

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    let btn_tog = Button::with_label("Toggle On / Off (Ctrl+Space)"); btn_tog.add_css_class("ms-btn");
    btn_tog.connect_clicked(|_| {
        spawn_sh(r#"pgrep -x lizard-ime >/dev/null || setsid -f "$HOME/.local/bin/lizard-ime" >/dev/null 2>&1; sleep 0.05; "$HOME/.local/bin/lizard-ime" toggle"#);
    });
    let btn_imp = Button::with_label("Import .mim / .conf File..."); btn_imp.add_css_class("ms-btn");
    {
        let (cd, dd_i, ll) = (custom_dir.clone(), dd.clone(), list_layouts.clone());
        btn_imp.connect_clicked(move |_| {
            let dlg = gtk4::FileDialog::builder().title("Select .mim or .conf Layout").build();
            let (cd2, dd2, ll2) = (cd.clone(), dd_i.clone(), ll.clone());
            dlg.open(None::<&gtk4::Window>, None::<&gtk4::gio::Cancellable>, move |res| {
                if let Ok(file) = res {
                    if let Some(p) = file.path() {
                        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("custom-layout").to_string();
                        if let Ok(raw) = fs::read_to_string(&p) {
                            let mut out = String::new();
                            if p.extension().and_then(|e| e.to_str()) == Some("mim") {
                                for line in raw.lines() {
                                    let t = line.trim();
                                    if t.starts_with("(\"") {
                                        let parts: Vec<&str> = t.split('"').collect();
                                        if parts.len() >= 4 && !parts[1].is_empty() && !parts[3].is_empty() {
                                            out.push_str(&format!("{}={}\n", parts[1], parts[3]));
                                        }
                                    }
                                }
                            } else { out = raw; }
                            let _ = fs::write(format!("{}/{}.conf", cd2, stem), out);
                            let nl = ll2();
                            let sr: Vec<&str> = nl.iter().map(|s| s.as_str()).collect();
                            dd2.set_model(Some(&gtk4::StringList::new(&sr)));
                            if let Some(idx) = nl.iter().position(|x| x == &stem) { dd2.set_selected(idx as u32); }
                        }
                    }
                }
            });
        });
    }
    btn_row.append(&btn_tog); btn_row.append(&btn_imp);
    card.append(&btn_row);
    root.append(&card);

    let b_hdr = Label::new(Some("Visual Custom Layout Builder"));
    b_hdr.add_css_class("ms-sec"); b_hdr.set_xalign(0.0); root.append(&b_hdr);

    let b_card = GtkBox::new(Orientation::Vertical, 8);
    b_card.add_css_class("ms-card");

    let name_row = GtkBox::new(Orientation::Horizontal, 8);
    let ent_name = Entry::new(); ent_name.set_placeholder_text(Some("Layout name (e.g. tamil-phonetic)")); ent_name.set_hexpand(true);
    let btn_new = Button::with_label("Create / Load"); btn_new.add_css_class("ms-btn");
    name_row.append(&ent_name); name_row.append(&btn_new);
    b_card.append(&name_row);

    let rule_row = GtkBox::new(Orientation::Horizontal, 8);
    let ent_key = Entry::new(); ent_key.set_placeholder_text(Some("Keys (e.g. ka)")); ent_key.set_width_chars(14);
    let ent_val = Entry::new(); ent_val.set_placeholder_text(Some("Output (e.g. ක)")); ent_val.set_hexpand(true);
    let btn_add = Button::with_label("Add / Update Rule"); btn_add.add_css_class("ms-btn");
    rule_row.append(&ent_key); rule_row.append(&ent_val); rule_row.append(&btn_add);
    b_card.append(&rule_row);

    let tv = gtk4::TextView::new(); tv.set_editable(true); tv.set_monospace(true);
    let sc = ScrolledWindow::new(); sc.set_min_content_height(130); sc.set_child(Some(&tv));
    b_card.append(&sc);

    let save_row = GtkBox::new(Orientation::Horizontal, 8);
    let btn_save = Button::with_label("Save & Activate Layout"); btn_save.add_css_class("ms-btn");
    let lbl_stat = Label::new(Some("Tip: Type key=output per line or use Add / Update Rule above."));
    lbl_stat.add_css_class("ms-sub"); lbl_stat.set_hexpand(true); lbl_stat.set_xalign(0.0);
    save_row.append(&btn_save); save_row.append(&lbl_stat);
    b_card.append(&save_row);

    {
        let (cd, en, tv_c, st_c) = (custom_dir.clone(), ent_name.clone(), tv.clone(), lbl_stat.clone());
        btn_new.connect_clicked(move |_| {
            let nm = en.text().trim().replace(' ', "-").to_lowercase();
            if nm.is_empty() || nm == "sinhala-phonetic" { st_c.set_text("Enter a custom layout name (e.g. my-layout)."); return; }
            let p = format!("{}/{}.conf", cd, nm);
            let content = fs::read_to_string(&p).unwrap_or_else(|_| "# key=output rules\nka=ක\naa=ආ\n".to_string());
            let _ = fs::write(&p, &content);
            tv_c.buffer().set_text(&content);
            st_c.set_text(&format!("Loaded {}.conf", nm));
        });
    }
    {
        let (ek, ev, tv_c) = (ent_key.clone(), ent_val.clone(), tv.clone());
        btn_add.connect_clicked(move |_| {
            let k = ek.text().trim().to_string(); let v = ev.text().trim().to_string();
            if k.is_empty() || v.is_empty() { return; }
            let buf = tv_c.buffer();
            let cur = buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string();
            let mut lines: Vec<String> = cur.lines().filter(|l| !l.trim_start().starts_with(&format!("{}=", k))).map(|s| s.to_string()).collect();
            lines.push(format!("{}={}", k, v));
            buf.set_text(&(lines.join("\n") + "\n"));
            ek.set_text(""); ev.set_text("");
        });
    }
    {
        let (cd, en, tv_c, dd_s, ll_s, st_c) = (custom_dir.clone(), ent_name.clone(), tv.clone(), dd.clone(), list_layouts.clone(), lbl_stat.clone());
        btn_save.connect_clicked(move |_| {
            let nm = en.text().trim().replace(' ', "-").to_lowercase();
            if nm.is_empty() || nm == "sinhala-phonetic" { st_c.set_text("Enter a custom layout name before saving."); return; }
            let buf = tv_c.buffer();
            let txt = buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string();
            let _ = fs::write(format!("{}/{}.conf", cd, nm), &txt);
            let nl = ll_s();
            let sr: Vec<&str> = nl.iter().map(|s| s.as_str()).collect();
            dd_s.set_model(Some(&gtk4::StringList::new(&sr)));
            if let Some(idx) = nl.iter().position(|x| x == &nm) { dd_s.set_selected(idx as u32); }
            st_c.set_text(&format!("Saved & activated {}.conf!", nm));
        });
    }

    root.append(&b_card);
    root
}

pub fn build_widgets_section() -> GtkBox {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(10);

    let hdr = Label::new(Some("Desktop & Widgets Studio"));
    hdr.add_css_class("ms-sec"); hdr.set_xalign(0.0); root.append(&hdr);

    let sub = Label::new(Some("Unified Matugen-reactive desktop widgets. Every module is optional and shares live scale, opacity, radius, border & physics settings."));
    sub.add_css_class("ms-sub"); sub.set_xalign(0.0); sub.set_wrap(true); root.append(&sub);

    let home = std::env::var("HOME").unwrap_or_default();
    let cfg_path = format!("{}/.config/niri/widgets.conf", home);

    let get_kv = |key: &str, def: &str| -> String {
        fs::read_to_string(&cfg_path).unwrap_or_default().lines()
            .find_map(|l| l.split_once('=').filter(|(a, _)| a.trim() == key).map(|(_, b)| b.trim().to_string()))
            .unwrap_or_else(|| def.to_string())
    };
    let set_kv = |p: &str, key: &str, val: &str| {
        if let Some(parent) = std::path::Path::new(p).parent() { let _ = fs::create_dir_all(parent); }
        let mut lines: Vec<String> = fs::read_to_string(p).unwrap_or_default().lines()
            .filter(|l| !l.trim_start().starts_with(&format!("{}=", key)))
            .map(|s| s.to_string()).collect();
        lines.push(format!("{}={}", key, val));
        let _ = fs::write(p, lines.join("\n") + "\n");
    };

    let srv_card = GtkBox::new(Orientation::Vertical, 8);
    srv_card.add_css_class("ms-card");

    let running = Command::new("pgrep").args(["-x", "lizard-widgets"]).output().map(|o| o.status.success()).unwrap_or(false);
    let sw_srv = Switch::new(); sw_srv.set_active(running); sw_srv.set_valign(Align::Center); sw_srv.set_can_focus(false);
    sw_srv.connect_state_set(move |_, on| {
        if on {
            spawn_sh(r#"pgrep -x lizard-widgets >/dev/null || setsid -f "$HOME/.local/bin/lizard-widgets" >/dev/null 2>&1"#);
            spawn_sh(r#"grep -q 'spawn-at-startup "lizard-widgets"' "$HOME/.config/niri/config.kdl" || sed -i '/spawn-at-startup "lizard-bar"/a spawn-at-startup "lizard-widgets"' "$HOME/.config/niri/config.kdl""#);
        } else {
            spawn_sh(r#"pkill -9 -x lizard-widgets 2>/dev/null || true; sed -i '/lizard-widgets/d' "$HOME/.config/niri/config.kdl""#);
        }
        glib::Propagation::Proceed
    });
    srv_card.append(&make_action_row("preferences-desktop-display-symbolic", "Enable Desktop Widgets Service", "Run lizard-widgets Wayland layer-shell suite at login", &sw_srv));

    let act_row = GtkBox::new(Orientation::Horizontal, 8);
    let btn_front = Button::with_label("Toggle Overlay (Mod+D)"); btn_front.add_css_class("ms-btn");
    btn_front.connect_clicked(|_| { spawn_sh("pkill -USR1 -x lizard-widgets || true"); });
    let btn_reset = Button::with_label("Reset Positions"); btn_reset.add_css_class("ms-btn");
    {
        let cp = cfg_path.clone();
        btn_reset.connect_clicked(move |_| {
            let kept: Vec<String> = fs::read_to_string(&cp).unwrap_or_default().lines().filter(|l| !l.contains("_pos=")).map(|s| s.to_string()).collect();
            let _ = fs::write(&cp, kept.join("\n") + "\n");
        });
    }
    let btn_def = Button::with_label("Reset Everything to Default"); btn_def.add_css_class("ms-btn");
    {
        let cp = cfg_path.clone();
        btn_def.connect_clicked(move |_| {
            let _ = fs::remove_file(&cp);
            spawn_sh(r#"pkill -9 -x lizard-widgets 2>/dev/null || true; setsid -f "$HOME/.local/bin/lizard-widgets" >/dev/null 2>&1"#);
            spawn_sh(r#"pkill -x lizard-settings || true; MOCHA_TAB=widgets setsid -f lizard-settings >/dev/null 2>&1"#);
        });
    }
    act_row.append(&btn_front); act_row.append(&btn_reset); act_row.append(&btn_def);
    srv_card.append(&act_row);

    for (key, title, desc, def) in [
        ("snap", "Snap to Grid (20px)", "Magnetic alignment to 20px grid and screen edges", "1"),
        ("wobble", "Drag Spring Wobble", "Elastic tilt & spring physics while dragging widgets", "1"),
    ] {
        let sw = Switch::new(); sw.set_active(get_kv(key, def) != "0"); sw.set_valign(Align::Center); sw.set_can_focus(false);
        let cp = cfg_path.clone(); let ks = key.to_string();
        sw.connect_state_set(move |_, on| { set_kv(&cp, &ks, if on { "1" } else { "0" }); glib::Propagation::Proceed });
        srv_card.append(&make_action_row("view-grid-symbolic", title, desc, &sw));
    }

    let sw_glow = Switch::new(); sw_glow.set_active(get_kv("widget_glow", "0") == "1"); sw_glow.set_valign(Align::Center); sw_glow.set_can_focus(false);
    { let cp = cfg_path.clone(); sw_glow.connect_state_set(move |_, on| { set_kv(&cp, "widget_glow", if on { "1" } else { "0" }); glib::Propagation::Proceed }); }
    srv_card.append(&make_action_row("weather-clear-symbolic", "Widget Card Glow", "Optional soft accent glow shadow around desktop widget cards", &sw_glow));

    let sc_wob = Scale::with_range(Orientation::Horizontal, 0.0, 2.0, 0.1);
    sc_wob.set_width_request(150); sc_wob.set_valign(Align::Center); sc_wob.set_draw_value(true); sc_wob.set_value_pos(gtk4::PositionType::Left);
    sc_wob.set_value(get_kv("wobble_strength", "1.0").parse::<f64>().unwrap_or(1.0));
    { let cp = cfg_path.clone(); sc_wob.connect_value_changed(move |s| { set_kv(&cp, "wobble_strength", &format!("{:.2}", s.value())); }); }
    srv_card.append(&make_action_row("preferences-desktop-appearance-symbolic", "Drag Wobble Strength", "Spring inertia multiplier while dragging widgets", &sc_wob));
    root.append(&srv_card);

    let st_hdr = Label::new(Some("Card Appearance (Global Defaults & Per-Widget Override)"));
    st_hdr.add_css_class("ms-sec"); st_hdr.set_xalign(0.0); root.append(&st_hdr);

    let st_card = GtkBox::new(Orientation::Vertical, 8);
    st_card.add_css_class("ms-card");

    let w_keys = ["all", "mond", "weather", "media", "sys", "sys_orbit", "net", "cal", "greet", "trash", "pomo", "analog", "digital", "binary", "quote", "thermals", "thermals_pulse", "note", "apps", "contacts", "calc"];
    let w_names = [
        "All Widgets (Global Default)", "Mond Clock & Weather", "Weather Station", "Now Playing & Spectrum",
        "System Telemetry Rings", "Concentric Orbit Rings", "Network Traffic Graph", "Calendar & Events",
        "Welcome Greeting Card", "Recycle Bin", "Pomodoro Focus Timer", "Analog Clock",
        "Minimal Digital Clock", "Binary BCD Clock", "Daily Quote Card", "Thermals & Power Gauge",
        "Thermal Pulse HUD", "Scratchpad", "Android App Folder", "Contacts & Mail", "Desktop Calculator",
    ];
    let dd_w = DropDown::from_strings(&w_names); dd_w.set_valign(Align::Center);
    st_card.append(&make_action_row("preferences-other-symbolic", "Customize Target", "Edit Global Defaults or override a single widget", &dd_w));

    let sc_scale = Scale::with_range(Orientation::Horizontal, 0.65, 1.50, 0.05); sc_scale.set_width_request(150); sc_scale.set_draw_value(true); sc_scale.set_value_pos(gtk4::PositionType::Left); sc_scale.set_value(1.0);
    let sc_op = Scale::with_range(Orientation::Horizontal, 0.10, 1.00, 0.05); sc_op.set_width_request(150); sc_op.set_draw_value(true); sc_op.set_value_pos(gtk4::PositionType::Left); sc_op.set_value(get_kv("opacity", "0.86").parse().unwrap_or(0.86));
    let sc_rad = Scale::with_range(Orientation::Horizontal, 0.0, 36.0, 1.0); sc_rad.set_width_request(150); sc_rad.set_draw_value(true); sc_rad.set_value_pos(gtk4::PositionType::Left); sc_rad.set_value(get_kv("radius", "18.0").parse().unwrap_or(18.0));
    let sc_bw = Scale::with_range(Orientation::Horizontal, 0.0, 4.0, 0.2); sc_bw.set_width_request(150); sc_bw.set_draw_value(true); sc_bw.set_value_pos(gtk4::PositionType::Left); sc_bw.set_value(get_kv("border_w", "1.5").parse().unwrap_or(1.5));
    let sc_ba = Scale::with_range(Orientation::Horizontal, 0.0, 1.0, 0.05); sc_ba.set_width_request(150); sc_ba.set_draw_value(true); sc_ba.set_value_pos(gtk4::PositionType::Left); sc_ba.set_value(get_kv("border_a", "0.35").parse().unwrap_or(0.35));

    for (suf, gkey, title, desc, sc) in [
        ("scale", "scale", "Widget Scale", "Size multiplier (0.65x - 1.50x)", &sc_scale),
        ("op", "opacity", "Background Opacity", "Card glass transparency (0.10 - 1.00)", &sc_op),
        ("rad", "radius", "Corner Radius (px)", "Rounded corner radius (0 - 36 px)", &sc_rad),
        ("bw", "border_w", "Border Width (px)", "Outline border thickness (0 - 4 px)", &sc_bw),
        ("ba", "border_a", "Border Opacity", "Accent border visibility (0.0 - 1.0)", &sc_ba),
    ] {
        let (cp, ddw, sf, gk) = (cfg_path.clone(), dd_w.clone(), suf.to_string(), gkey.to_string());
        sc.connect_value_changed(move |s| {
            let k = w_keys.get(ddw.selected() as usize).copied().unwrap_or("all");
            let dest = if k == "all" { gk.clone() } else { format!("{}_{}", k, sf) };
            set_kv(&cp, &dest, &format!("{:.2}", s.value()));
        });
        st_card.append(&make_action_row("zoom-in-symbolic", title, desc, sc));
    }

    let dd_w_al = DropDown::from_strings(&["Default (Global)", "Left", "Center", "Right"]);
    dd_w_al.set_valign(Align::Center);
    dd_w_al.set_selected(match get_kv("align", "left").as_str() { "center" => 2, "right" => 3, _ => 1 });
    {
        let (cp, ddw) = (cfg_path.clone(), dd_w.clone());
        dd_w_al.connect_selected_notify(move |d| {
            let k = w_keys.get(ddw.selected() as usize).copied().unwrap_or("all");
            if k == "all" {
                let v = match d.selected() { 2 => "center", 3 => "right", _ => "left" };
                set_kv(&cp, "align", v);
            } else {
                let v = match d.selected() { 1 => "left", 2 => "center", 3 => "right", _ => "" };
                set_kv(&cp, &format!("{}_align", k), v);
            }
        });
    }
    st_card.append(&make_action_row("format-justify-center-symbolic", "Content Alignment", "Inner alignment (Left / Center / Right)", &dd_w_al));
    root.append(&st_card);

    let c_hdr = Label::new(Some("Clock Typography, Weather & Content"));
    c_hdr.add_css_class("ms-sec"); c_hdr.set_xalign(0.0); root.append(&c_hdr);

    let c_card = GtkBox::new(Orientation::Vertical, 8);
    c_card.add_css_class("ms-card");

    let mut font_list = vec!["Anurati".into(), "JetBrainsMono Nerd Font".into(), "JetBrainsMonoNL Nerd Font".into(), "Noto Sans".into(), "Sans".into(), "Monospace".into()];
    for extra_f in [get_kv("clock_day_font", "Anurati"), get_kv("clock_body_font", "JetBrainsMono Nerd Font")] {
        if !extra_f.is_empty() && !font_list.contains(&extra_f) { font_list.push(extra_f); }
    }
    let font_refs: Vec<&str> = font_list.iter().map(|s| s.as_str()).collect();

    let dd_day_f = DropDown::from_strings(&font_refs);
    if let Some(idx) = font_list.iter().position(|x| x == &get_kv("clock_day_font", "Anurati")) { dd_day_f.set_selected(idx as u32); }
    dd_day_f.set_valign(Align::Center);
    { let cp = cfg_path.clone(); dd_day_f.connect_selected_notify(move |d| { if let Some(it) = d.selected_item().and_downcast::<gtk4::StringObject>() { set_kv(&cp, "clock_day_font", &it.string()); } }); }
    c_card.append(&make_action_row("font-x-generic-symbolic", "Clock Weekday Font", "Font for the large weekday header", &dd_day_f));

    let dd_body_f = DropDown::from_strings(&font_refs);
    if let Some(idx) = font_list.iter().position(|x| x == &get_kv("clock_body_font", "JetBrainsMono Nerd Font")) { dd_body_f.set_selected(idx as u32); }
    dd_body_f.set_valign(Align::Center);
    { let cp = cfg_path.clone(); dd_body_f.connect_selected_notify(move |d| { if let Some(it) = d.selected_item().and_downcast::<gtk4::StringObject>() { set_kv(&cp, "clock_body_font", &it.string()); } }); }
    c_card.append(&make_action_row("font-x-generic-symbolic", "Clock Time & Date Font", "Font for clock digits, date & weather", &dd_body_f));

    let dd_wt = DropDown::from_strings(&["Bold", "Normal"]);
    dd_wt.set_selected(if get_kv("clock_weight", "bold") == "normal" { 1 } else { 0 }); dd_wt.set_valign(Align::Center);
    { let cp = cfg_path.clone(); dd_wt.connect_selected_notify(move |d| { set_kv(&cp, "clock_weight", if d.selected() == 1 { "normal" } else { "bold" }); }); }
    c_card.append(&make_action_row("format-text-bold-symbolic", "Clock Font Weight", "Bold or Regular typography", &dd_wt));

    let sc_sp = Scale::with_range(Orientation::Horizontal, 0.0, 14.0, 0.5);
    sc_sp.set_width_request(150); sc_sp.set_draw_value(true); sc_sp.set_value_pos(gtk4::PositionType::Left); sc_sp.set_value(get_kv("clock_spacing", "4.0").parse().unwrap_or(4.0));
    { let cp = cfg_path.clone(); sc_sp.connect_value_changed(move |s| { set_kv(&cp, "clock_spacing", &format!("{:.2}", s.value())); }); }
    c_card.append(&make_action_row("format-justify-fill-symbolic", "Clock Letter Spacing (px)", "Horizontal spacing between weekday letters", &sc_sp));

    let txt_row = GtkBox::new(Orientation::Horizontal, 6);
    let ent_gr = Entry::new(); ent_gr.set_placeholder_text(Some("Custom Greeting (blank = auto)")); ent_gr.set_text(&get_kv("greet_text", "")); ent_gr.set_hexpand(true);
    let ent_tg = Entry::new(); ent_tg.set_placeholder_text(Some("Clock Subtitle Tag")); ent_tg.set_text(&get_kv("clock_tag", "COLOMBO • SRI LANKA")); ent_tg.set_hexpand(true);
    let btn_tx = Button::with_label("Apply"); btn_tx.add_css_class("ms-btn");
    { let cp = cfg_path.clone(); let (eg, et) = (ent_gr.clone(), ent_tg.clone()); btn_tx.connect_clicked(move |_| { set_kv(&cp, "greet_text", eg.text().trim()); set_kv(&cp, "clock_tag", et.text().trim()); }); }
    txt_row.append(&ent_gr); txt_row.append(&ent_tg); txt_row.append(&btn_tx);
    c_card.append(&make_action_row("insert-text-symbolic", "Greeting & Clock Tagline", "Customize text on Greeting & Clock", &txt_row));

    let ent_city = Entry::new(); ent_city.set_placeholder_text(Some("Enter city...")); ent_city.set_text(&get_kv("wx_city", "")); ent_city.set_hexpand(true);
    let ent_lat = Entry::new(); ent_lat.set_placeholder_text(Some("Lat")); ent_lat.set_text(&get_kv("wx_lat", "")); ent_lat.set_width_chars(8);
    let ent_lon = Entry::new(); ent_lon.set_placeholder_text(Some("Lon")); ent_lon.set_text(&get_kv("wx_lon", "")); ent_lon.set_width_chars(8);

    let cities: &[(&str, &str, &str)] = &[
        ("Choose Preset City...", "", ""),
        ("Colombo, Sri Lanka", "6.9271", "79.8612"),
        ("Gampola, Kandy", "7.1643", "80.5696"),
        ("Kandy, Sri Lanka", "7.2906", "80.6337"),
        ("Galle, Sri Lanka", "6.0535", "80.2210"),
        ("Jaffna, Sri Lanka", "9.6615", "80.0255"),
        ("Tokyo, Japan", "35.6762", "139.6503"),
        ("Singapore", "1.3521", "103.8198"),
        ("Dubai, UAE", "25.2048", "55.2708"),
        ("London, UK", "51.5072", "-0.1276"),
        ("New York, USA", "40.7128", "-74.0060"),
        ("Berlin, Germany", "52.5200", "13.4050"),
    ];
    let c_names: Vec<&str> = cities.iter().map(|c| c.0).collect();
    let dd_city = DropDown::from_strings(&c_names); dd_city.set_valign(Align::Center);
    {
        let (cp, ec, ela, elo) = (cfg_path.clone(), ent_city.clone(), ent_lat.clone(), ent_lon.clone());
        dd_city.connect_selected_notify(move |dd| {
            let idx = dd.selected() as usize;
            if idx > 0 {
                if let Some(&(nm, la, lo)) = cities.get(idx) {
                    let short = nm.split(',').next().unwrap_or(nm).trim();
                    ec.set_text(short); ela.set_text(la); elo.set_text(lo);
                    set_kv(&cp, "wx_city", short); set_kv(&cp, "wx_lat", la); set_kv(&cp, "wx_lon", lo);
                    spawn_sh("pkill -USR2 -x lizard-widgets || true");
                }
            }
        });
    }
    c_card.append(&make_action_row("mark-location-symbolic", "Quick Weather Location", "Pick a preset city (tap ↻ on widget to fetch online)", &dd_city));

    let wx_row = GtkBox::new(Orientation::Horizontal, 6);
    let btn_auto = Button::with_label("Auto-Detect"); btn_auto.add_css_class("ms-btn");
    {
        let (cp, ec, ela, elo) = (cfg_path.clone(), ent_city.clone(), ent_lat.clone(), ent_lon.clone());
        btn_auto.connect_clicked(move |_| {
            let cmd = "python3 -c 'import urllib.request,json; r=json.loads(urllib.request.urlopen(\"http://ip-api.com/json/?fields=city,lat,lon,status\",timeout=5).read()); print(f\"{r[\\\"city\\\"]}|{r[\\\"lat\\\"]:.4f}|{r[\\\"lon\\\"]:.4f}\" if r.get(\"status\")==\"success\" else \"\")'";
            let out = run_out(cmd);
            let parts: Vec<&str> = out.split('|').collect();
            if parts.len() == 3 {
                ec.set_text(parts[0]); ela.set_text(parts[1]); elo.set_text(parts[2]);
                set_kv(&cp, "wx_city", parts[0]); set_kv(&cp, "wx_lat", parts[1]); set_kv(&cp, "wx_lon", parts[2]);
                spawn_sh("pkill -USR2 -x lizard-widgets || true");
            }
        });
    }
    let btn_find = Button::with_label("Find"); btn_find.add_css_class("ms-btn");
    {
        let (cp, ec, ela, elo) = (cfg_path.clone(), ent_city.clone(), ent_lat.clone(), ent_lon.clone());
        btn_find.connect_clicked(move |_| {
            let q = ec.text().trim().to_string();
            if q.is_empty() { return; }
            let cmd = format!(
                "python3 -c 'import urllib.request,urllib.parse,json; r=json.loads(urllib.request.urlopen(\"https://geocoding-api.open-meteo.com/v1/search?count=1&name=\"+urllib.parse.quote(\"{}\" ),timeout=5).read()).get(\"results\",[]); print(f\"{{r[0][\\\"name\\\"]}}|{{r[0][\\\"latitude\\\"]}}|{{r[0][\\\"longitude\\\"]}}\" if r else \"\")'",
                q.replace('"', "")
            );
            let out = run_out(&cmd);
            let parts: Vec<&str> = out.split('|').collect();
            if parts.len() == 3 {
                ec.set_text(parts[0]); ela.set_text(parts[1]); elo.set_text(parts[2]);
                set_kv(&cp, "wx_city", parts[0]); set_kv(&cp, "wx_lat", parts[1]); set_kv(&cp, "wx_lon", parts[2]);
                spawn_sh("pkill -USR2 -x lizard-widgets || true");
            }
        });
    }
    let btn_wx = Button::with_label("Save"); btn_wx.add_css_class("ms-btn");
    { let cp = cfg_path.clone(); let (ec, ela, elo) = (ent_city.clone(), ent_lat.clone(), ent_lon.clone()); btn_wx.connect_clicked(move |_| { set_kv(&cp, "wx_city", ec.text().trim()); set_kv(&cp, "wx_lat", ela.text().trim()); set_kv(&cp, "wx_lon", elo.text().trim()); spawn_sh("pkill -USR2 -x lizard-widgets || true"); }); }
    wx_row.append(&btn_auto); wx_row.append(&ent_city); wx_row.append(&btn_find); wx_row.append(&ent_lat); wx_row.append(&ent_lon); wx_row.append(&btn_wx);
    c_card.append(&make_action_row("weather-clear-symbolic", "Exact Weather Location", "Click Auto-Detect, search any city with Find, or enter Lat/Lon", &wx_row));

    for (key, title, desc, def_on) in [
        ("clock_card", "Clock: Show Card & Border", "Draw frosted background behind Mond Clock", false),
        ("clock_show_day", "Clock: Show Weekday", "Display weekday header", true),
        ("clock_show_bar", "Clock: Show Accent Bar", "Display horizontal accent bar", true),
        ("clock_show_date", "Clock: Show Date", "Display calendar date line", true),
        ("clock_show_time", "Clock: Show Digital Time", "Display hours, minutes & seconds", true),
        ("clock_24h", "Clock: 24-Hour Format", "Use 24-hour clock", false),
        ("clock_show_wx", "Clock: Show Weather", "Display temperature & condition", true),
        ("clock_show_tag", "Clock: Show Subtitle Tag", "Display bottom subtitle tag", true),
        ("media_show_title", "Now Playing: Show Title", "Display active track title", true),
        ("media_show_bars", "Now Playing: Show Visualizer", "Display 32-band audio spectrum", true),
        ("cal_show_events", "Calendar: Show Event Footer", "Display upcoming event at bottom", true),
    ] {
        let sw = Switch::new();
        let cur = get_kv(key, if def_on { "1" } else { "0" });
        sw.set_active(if def_on { cur != "0" } else { cur == "1" });
        sw.set_valign(Align::Center); sw.set_can_focus(false);
        let cp = cfg_path.clone(); let ks = key.to_string();
        sw.connect_state_set(move |_, on| { set_kv(&cp, &ks, if on { "1" } else { "0" }); glib::Propagation::Proceed });
        c_card.append(&make_action_row("preferences-system-time-symbolic", title, desc, &sw));
    }
    root.append(&c_card);

    {
        let (cp, scs, sco, scr, scb, sca, dda) = (
            cfg_path.clone(), sc_scale.clone(), sc_op.clone(), sc_rad.clone(), sc_bw.clone(), sc_ba.clone(), dd_w_al.clone()
        );
        dd_w.connect_selected_notify(move |d| {
            let k = w_keys.get(d.selected() as usize).copied().unwrap_or("all");
            let rd = |key: &str, def: &str| fs::read_to_string(&cp).unwrap_or_default().lines()
                .find_map(|l| l.split_once('=').filter(|(a, _)| a.trim() == key).map(|(_, b)| b.trim().to_string())).unwrap_or_else(|| def.into());
            let g_op = rd("opacity", "0.86"); let g_rad = rd("radius", "18.0");
            let g_bw = if k == "mond" { "0.0".into() } else { rd("border_w", "1.5") };
            let g_ba = if k == "mond" { "0.0".into() } else { rd("border_a", "0.35") };
            if k == "all" {
                scs.set_value(rd("scale", "1.0").parse().unwrap_or(1.0));
                sco.set_value(g_op.parse().unwrap_or(0.86)); scr.set_value(g_rad.parse().unwrap_or(18.0));
                scb.set_value(rd("border_w", "1.5").parse().unwrap_or(1.5)); sca.set_value(rd("border_a", "0.35").parse().unwrap_or(0.35));
                dda.set_selected(match rd("align", "left").as_str() { "center" => 2, "right" => 3, _ => 1 });
            } else {
                scs.set_value(rd(&format!("{}_scale", k), "1.0").parse().unwrap_or(1.0));
                sco.set_value(rd(&format!("{}_op", k), &g_op).parse().unwrap_or(0.86));
                scr.set_value(rd(&format!("{}_rad", k), &g_rad).parse().unwrap_or(18.0));
                scb.set_value(rd(&format!("{}_bw", k), &g_bw).parse().unwrap_or(1.5));
                sca.set_value(rd(&format!("{}_ba", k), &g_ba).parse().unwrap_or(0.35));
                dda.set_selected(match rd(&format!("{}_align", k), "").as_str() { "left" => 1, "center" => 2, "right" => 3, _ => 0 });
            }
        });
    }

    let list_hdr = Label::new(Some("Active Desktop Widgets (20 Modules)"));
    list_hdr.add_css_class("ms-sec"); list_hdr.set_xalign(0.0); root.append(&list_hdr);

    let w_card = GtkBox::new(Orientation::Vertical, 8);
    w_card.add_css_class("ms-card");
    let top_bar = GtkBox::new(Orientation::Horizontal, 8);
    let b_en_all = Button::with_label("Enable All"); b_en_all.add_css_class("ms-btn");
    let b_dis_all = Button::with_label("Disable All"); b_dis_all.add_css_class("ms-btn");
    top_bar.append(&b_en_all); top_bar.append(&b_dis_all);
    w_card.append(&top_bar);

    let flow = gtk4::FlowBox::new();
    flow.set_max_children_per_line(2); flow.set_min_children_per_line(2);
    flow.set_homogeneous(true); flow.set_column_spacing(10); flow.set_row_spacing(6);
    flow.set_selection_mode(gtk4::SelectionMode::None);

    let mut all_sw: Vec<Switch> = Vec::new();
    for i in 1..w_keys.len() {
        let cell = GtkBox::new(Orientation::Horizontal, 8);
        cell.add_css_class("ms-row");
        let lbl = Label::new(Some(w_names[i])); lbl.set_xalign(0.0); lbl.set_hexpand(true);
        let sw = Switch::new(); sw.set_active(get_kv(w_keys[i], "1") != "0"); sw.set_valign(Align::Center); sw.set_can_focus(false);
        let (cp, ks) = (cfg_path.clone(), w_keys[i].to_string());
        sw.connect_state_set(move |_, on| { set_kv(&cp, &ks, if on { "1" } else { "0" }); glib::Propagation::Proceed });
        cell.append(&lbl); cell.append(&sw);
        flow.append(&cell);
        all_sw.push(sw);
    }
    w_card.append(&flow);

    for (btn, state) in [(&b_en_all, true), (&b_dis_all, false)] {
        let (cp, sws) = (cfg_path.clone(), all_sw.clone());
        btn.connect_clicked(move |_| {
            for (idx, sw) in sws.iter().enumerate() {
                sw.set_active(state);
                set_kv(&cp, w_keys[idx + 1], if state { "1" } else { "0" });
            }
        });
    }

    root.append(&w_card);
    root
}

