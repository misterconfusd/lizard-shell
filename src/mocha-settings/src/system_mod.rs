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
    let order_path = format!("{}/.cache/niri-bar-order.conf", home);
    let props_path = format!("{}/.cache/niri-bar-props.conf", home);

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
            spawn_sh("pkill -x niri-bar || true; sleep 0.15; nohup \"$HOME/.local/bin/niri-bar\" >/dev/null 2>&1 &");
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
        spawn_sh("pkill -x niri-bar || true; sleep 0.15; nohup \"$HOME/.local/bin/niri-bar\" >/dev/null 2>&1 &");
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
    b_rbar.connect_clicked(|_| spawn_sh("pkill -x niri-bar || true; sleep 0.15; nohup \"$HOME/.local/bin/niri-bar\" >/dev/null 2>&1 &"));
    let b_rmako = Button::with_label("Restart Notifications"); b_rmako.add_css_class("ms-btn");
    b_rmako.connect_clicked(|_| spawn_sh("pkill -x mako || true; sleep 0.1; nohup mako >/dev/null 2>&1 &"));
    let b_rniri = Button::with_label("Reload Niri Config"); b_rniri.add_css_class("ms-btn");
    b_rniri.connect_clicked(|_| spawn_sh("niri msg action load-config-file"));
    for b in [&b_rbar, &b_rmako, &b_rniri] { srv_row.append(b); }
    s_card.append(&srv_row);

    let b_sync = Button::with_label("Sync Dotfiles & Binaries to GitHub (sync.sh)");
    b_sync.add_css_class("ms-btn"); b_sync.add_css_class("ms-accent");
    let bs_c = b_sync.clone();
    b_sync.connect_clicked(move |_| {
        bs_c.set_label("Syncing to GitHub...");
        spawn_sh("cd \"$HOME/niri-mocha-dotfiles\" && ./sync.sh && notify-send -a 'Settings' 'GitHub Sync Complete' 'All dotfiles and binaries pushed!'");
        let bs_r = bs_c.clone();
        glib::timeout_add_local_once(Duration::from_millis(2500), move || bs_r.set_label("Sync Dotfiles & Binaries to GitHub (sync.sh)"));
    });
    s_card.append(&b_sync);
    root.append(&s_card);

    let sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
    sc.set_child(Some(&root));
    sc
}

pub fn build_about_page() -> ScrolledWindow {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(2); root.set_margin_bottom(4); root.set_margin_start(2); root.set_margin_end(2);

    let title = Label::new(Some("About This System"));
    title.add_css_class("ms-page-title"); title.set_xalign(0.0); root.append(&title);

    let card = GtkBox::new(Orientation::Vertical, 8);
    card.add_css_class("ms-card");

    let host = run_out("hostname");
    let os_name = run_out("awk -F= '/^PRETTY_NAME=/{gsub(/\"/,\"\",$2); print $2}' /etc/os-release");
    let kernel = run_out("uname -r");
    let niri_ver = "Niri Wayland".to_string();
    let cpu = run_out("awk -F: '/model name/{gsub(/^ +/,\"\",$2); print $2; exit}' /proc/cpuinfo");
    let cores = run_out("nproc");
    let mem = run_out("free -h | awk '/^Mem:/{print $3 \" used / \" $2 \" total\"}'");
    let gpu = run_out("lspci 2>/dev/null | awk -F': ' '/VGA|3D|Display/{print $2; exit}'");
    let shell = run_out("basename \"$SHELL\"");
    let uptime = run_out("uptime -p | sed 's/^up //'");

    let specs = [
        ("Device Name", host.clone()),
        ("Operating System", os_name.clone()),
        ("Desktop Shell", format!("Niri Mocha Edition ({})", if niri_ver.is_empty() { "Wayland" } else { &niri_ver })),
        ("Linux Kernel", kernel.clone()),
        ("Processor", format!("{} ({} Threads)", cpu, cores)),
        ("Graphics", gpu.clone()),
        ("Memory", mem.clone()),
        ("Shell", shell.clone()),
        ("Uptime", uptime.clone()),
    ];

    let mut summary_lines = Vec::new();
    for (k, v) in specs {
        let val = if v.is_empty() { "N/A".to_string() } else { v };
        summary_lines.push(format!("{}: {}", k, val));
        let row = GtkBox::new(Orientation::Horizontal, 12);
        row.add_css_class("ms-row");
        let kl = Label::new(Some(k));
        kl.add_css_class("ms-sub"); kl.set_xalign(0.0); kl.set_width_chars(20);
        let vl = Label::new(Some(&val));
        vl.add_css_class("ms-lbl"); vl.set_xalign(0.0); vl.set_hexpand(true);
        vl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        row.append(&kl); row.append(&vl);
        card.append(&row);
    }
    root.append(&card);

    let clip_txt = summary_lines.join("\n");
    let btn_copy = Button::with_label("Copy System Specs to Clipboard");
    btn_copy.add_css_class("ms-btn");
    let bc_c = btn_copy.clone();
    btn_copy.connect_clicked(move |_| {
        spawn_sh(&format!("printf '%s' '{}' | wl-copy", clip_txt.replace('\'', "")));
        bc_c.set_label("Copied to Clipboard ✓");
        let bc_r = bc_c.clone();
        glib::timeout_add_local_once(Duration::from_millis(1600), move || bc_r.set_label("Copy System Specs to Clipboard"));
    });
    root.append(&btn_copy);

    let sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
    sc.set_child(Some(&root));
    sc
}

pub fn build_ime_section() -> GtkBox {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(10);

    let hdr = Label::new(Some("Input Method & .mim Layouts (niri-ime)"));
    hdr.add_css_class("ms-sec"); hdr.set_xalign(0.0); root.append(&hdr);

    let sub = Label::new(Some("Toggle with Ctrl+Space or add custom .mim layouts from /usr/share/m17n or ~/.m17n.d."));
    sub.add_css_class("ms-sub"); sub.set_xalign(0.0); sub.set_wrap(true); root.append(&sub);

    let home = std::env::var("HOME").unwrap_or_default();
    let cfg_path = format!("{}/.cache/niri-ime.conf", home);
    let list_path = format!("{}/.cache/niri-ime-list.conf", home);
    let custom_dir = format!("{}/.m17n.d", home);
    let _ = fs::create_dir_all(&custom_dir);

    let read_state = || -> (bool, String) {
        let (mut act, mut lay) = (false, "si-helakuru-phonetic".to_string());
        if let Ok(raw) = fs::read_to_string(&cfg_path) {
            for l in raw.lines() {
                if let Some((k, v)) = l.split_once('=') {
                    match k.trim() {
                        "active" => act = v.trim() == "true",
                        "layout" if !v.trim().is_empty() => lay = v.trim().to_string(),
                        _ => {}
                    }
                }
            }
        }
        (act, lay)
    };

    let (init_act, init_lay) = read_state();

    // 1. Enable/Disable & Active Shortcut Card
    let status_card = GtkBox::new(Orientation::Vertical, 8);
    status_card.add_css_class("ms-card");

    let daemon_running = Command::new("pgrep").args(["-x", "niri-ime"]).output().map(|o| o.status.success()).unwrap_or(false);
    let sw_en = Switch::new();
    sw_en.set_active(daemon_running); sw_en.set_valign(Align::Center); sw_en.set_can_focus(false);
    let cp_srv = cfg_path.clone();
    sw_en.connect_state_set(move |_, on| {
        if on {
            spawn_sh("pgrep -x niri-ime >/dev/null || nohup \"$HOME/.local/bin/niri-ime\" >/dev/null 2>&1 &");
            spawn_sh(r#"grep -q 'spawn-at-startup "niri-ime"' "$HOME/.config/niri/config.kdl" || sed -i '/spawn-at-startup "niri-bar"/a spawn-at-startup "niri-ime"' "$HOME/.config/niri/config.kdl""#);
        } else {
            let _ = fs::write(&cp_srv, "active=false\nlayout=si-helakuru-phonetic\n");
            spawn_sh(r#"pkill -x niri-ime || true; sed -i '/spawn-at-startup "niri-ime"/d' "$HOME/.config/niri/config.kdl""#);
        }
        glib::Propagation::Proceed
    });
    status_card.append(&make_action_row("system-run-symbolic", "Enable niri-ime Service", "Run Wayland m17n engine in background (toggle active layout with Ctrl+Space)", &sw_en));

    // Scan all available .mim layouts on system + ~/.m17n.d
    let scan_mims = || -> Vec<String> {
        let mut set = std::collections::BTreeSet::new();
        for dir in ["/usr/share/m17n", &format!("{}/.m17n.d", std::env::var("HOME").unwrap_or_default())] {
            if let Ok(rd) = fs::read_dir(dir) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.extension().and_then(|s| s.to_str()) == Some("mim") {
                        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                            set.insert(stem.to_string());
                        }
                    }
                }
            }
        }
        set.into_iter().collect()
    };

    let all_mims = Rc::new(RefCell::new(scan_mims()));
    let dd_all = {
        let b = all_mims.borrow();
        let mim_refs: Vec<&str> = b.iter().map(|s| s.as_str()).collect();
        DropDown::from_strings(&mim_refs)
    };
    if let Some(idx) = all_mims.borrow().iter().position(|x| x == &init_lay) {
        dd_all.set_selected(idx as u32);
    }

    let btn_use = Button::with_label("Set Active");
    btn_use.add_css_class("ms-btn");
    let (dd_c, mims_c, cp_use, lp_use) = (dd_all.clone(), all_mims.clone(), cfg_path.clone(), list_path.clone());
    btn_use.connect_clicked(move |_| {
        let idx = dd_c.selected() as usize;
        if let Some(chosen) = mims_c.borrow().get(idx).cloned() {
            let _ = fs::write(&cp_use, format!("active=true\nlayout={}\n", chosen));
            let mut favs: Vec<String> = fs::read_to_string(&lp_use).unwrap_or_default().lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            if !favs.contains(&chosen) { favs.push(chosen); let _ = fs::write(&lp_use, favs.join("\n") + "\n"); }
            spawn_sh("pkill -USR1 -x niri-ime || true");
        }
    });

    let pick_row = GtkBox::new(Orientation::Horizontal, 8);
    dd_all.set_hexpand(true);
    pick_row.append(&dd_all);
    pick_row.append(&btn_use);
    status_card.append(&pick_row);

    // Import custom .mim file button
    let btn_import = Button::with_label("+ Import Custom .mim File into ~/.m17n.d");
    btn_import.add_css_class("ms-btn");
    let (cdir_c, dd_imp, mims_imp, cp_imp, lp_imp) = (custom_dir.clone(), dd_all.clone(), all_mims.clone(), cfg_path.clone(), list_path.clone());
    btn_import.connect_clicked(move |btn| {
        let dialog = gtk4::FileDialog::builder().title("Select .mim Layout File").build();
        let filter = gtk4::FileFilter::new();
        filter.set_name(Some("m17n Input Method (*.mim)"));
        filter.add_pattern("*.mim");
        let filters = gtk4::gio::ListStore::new::<gtk4::FileFilter>();
        filters.append(&filter);
        dialog.set_filters(Some(&filters));

        let root_win = btn.root().and_downcast::<gtk4::Window>();
        let (cd, ddc, mc, cp, lp) = (cdir_c.clone(), dd_imp.clone(), mims_imp.clone(), cp_imp.clone(), lp_imp.clone());
        dialog.open(root_win.as_ref(), gtk4::gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res {
                if let Some(src_path) = file.path() {
                    if let Some(fname) = src_path.file_name() {
                        let dst = std::path::Path::new(&cd).join(fname);
                        if fs::copy(&src_path, &dst).is_ok() {
                            if let Some(stem) = dst.file_stem().and_then(|s| s.to_str()) {
                                let stem_s = stem.to_string();
                                {
                                    let mut list = mc.borrow_mut();
                                    if !list.contains(&stem_s) { list.push(stem_s.clone()); list.sort(); }
                                    let refs: Vec<&str> = list.iter().map(|s| s.as_str()).collect();
                                    ddc.set_model(Some(&gtk4::StringList::new(&refs)));
                                    if let Some(pos) = list.iter().position(|x| x == &stem_s) { ddc.set_selected(pos as u32); }
                                }
                                let _ = fs::write(&cp, format!("active=true\nlayout={}\n", stem_s));
                                let mut favs: Vec<String> = fs::read_to_string(&lp).unwrap_or_default().lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                                if !favs.contains(&stem_s) { favs.push(stem_s); let _ = fs::write(&lp, favs.join("\n") + "\n"); }
                                spawn_sh("pkill -9 -f niri-ime || true; nohup \"$HOME/.local/bin/niri-ime\" >/dev/null 2>&1 &");
                            }
                        }
                    }
                }
            }
        });
    });
    status_card.append(&btn_import);

    root.append(&status_card);
    root
}

pub fn build_widgets_section() -> GtkBox {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(10);

    let hdr = Label::new(Some("Desktop & Widgets"));
    hdr.add_css_class("ms-sec"); hdr.set_xalign(0.0); root.append(&hdr);

    let sub = Label::new(Some("Toggle individual widgets, switch greeting animations, or press Mod+D anytime to bring widgets above open windows."));
    sub.add_css_class("ms-sub"); sub.set_xalign(0.0); sub.set_wrap(true); root.append(&sub);

    let home = std::env::var("HOME").unwrap_or_default();
    let cfg_path = format!("{}/.config/niri/widgets.conf", home);

    let get_kv = |key: &str, def: &str| -> String {
        if let Ok(raw) = fs::read_to_string(&cfg_path) {
            for l in raw.lines() {
                if let Some((k, v)) = l.split_once('=') {
                    if k.trim() == key { return v.trim().to_string(); }
                }
            }
        }
        def.to_string()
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

    let running = Command::new("pgrep").args(["-x", "niri-widgets"]).output().map(|o| o.status.success()).unwrap_or(false);
    let sw_srv = Switch::new();
    sw_srv.set_active(running); sw_srv.set_valign(Align::Center); sw_srv.set_can_focus(false);
    sw_srv.connect_state_set(move |_, on| {
        if on {
            spawn_sh(r#"pgrep -x niri-widgets >/dev/null || nohup "$HOME/.local/bin/niri-widgets" >/dev/null 2>&1 &"#);
            spawn_sh(r#"grep -q 'spawn-at-startup "niri-widgets"' "$HOME/.config/niri/config.kdl" || sed -i '/spawn-at-startup "niri-bar"/a spawn-at-startup "niri-widgets"' "$HOME/.config/niri/config.kdl""#);
        } else {
            spawn_sh(r#"pkill -x niri-widgets || true; sed -i '/spawn-at-startup "niri-widgets"/d' "$HOME/.config/niri/config.kdl""#);
        }
        glib::Propagation::Proceed
    });
    srv_card.append(&make_action_row("preferences-desktop-display-symbolic", "Enable Desktop Widgets Service", "Run niri-widgets layer-shell suite at login", &sw_srv));

    let dd_anim = DropDown::from_strings(&["Matrix Rain", "Dots Flow", "Pulse Wave"]);
    dd_anim.set_selected(get_kv("anim", "0").parse::<u32>().unwrap_or(0).min(2));
    dd_anim.set_valign(Align::Center);
    {
        let cp_a = cfg_path.clone();
        dd_anim.connect_selected_notify(move |dd| {
            set_kv(&cp_a, "anim", &dd.selected().to_string());
            spawn_sh(r#"pkill -x niri-widgets || true; nohup "$HOME/.local/bin/niri-widgets" >/dev/null 2>&1 &"#);
        });
    }
    srv_card.append(&make_action_row("applications-graphics-symbolic", "Greeting Animation Preset", "Visual effect behind the desktop greeting card", &dd_anim));

    let sw_snap = Switch::new();
    sw_snap.set_active(get_kv("snap", "1") != "0"); sw_snap.set_valign(Align::Center); sw_snap.set_can_focus(false);
    {
        let cp_s = cfg_path.clone();
        sw_snap.connect_state_set(move |_, on| {
            set_kv(&cp_s, "snap", if on { "1" } else { "0" });
            spawn_sh(r#"pkill -x niri-widgets || true; nohup "$HOME/.local/bin/niri-widgets" >/dev/null 2>&1 &"#);
            glib::Propagation::Proceed
        });
    }
    srv_card.append(&make_action_row("view-grid-symbolic", "Snap to Grid (20px)", "Magnetic alignment to 20px grid and screen edges while dragging", &sw_snap));

    let wx_row = GtkBox::new(Orientation::Horizontal, 6);
    let ent_city = Entry::new(); ent_city.set_text(&get_kv("wx_city", "Udagama, Gampola")); ent_city.set_hexpand(true);
    let ent_lat = Entry::new(); ent_lat.set_text(&get_kv("wx_lat", "7.1643")); ent_lat.set_width_chars(8);
    let ent_lon = Entry::new(); ent_lon.set_text(&get_kv("wx_lon", "80.5696")); ent_lon.set_width_chars(8);
    let btn_wx = Button::with_label("Save"); btn_wx.add_css_class("ms-btn");
    {
        let cp_w = cfg_path.clone();
        let (ec, ela, elo) = (ent_city.clone(), ent_lat.clone(), ent_lon.clone());
        btn_wx.connect_clicked(move |_| {
            set_kv(&cp_w, "wx_city", ec.text().trim());
            set_kv(&cp_w, "wx_lat", ela.text().trim());
            set_kv(&cp_w, "wx_lon", elo.text().trim());
            spawn_sh(r#"pkill -x niri-widgets || true; nohup "$HOME/.local/bin/niri-widgets" >/dev/null 2>&1 &"#);
        });
    }
    wx_row.append(&ent_city); wx_row.append(&ent_lat); wx_row.append(&ent_lon); wx_row.append(&btn_wx);
    srv_card.append(&make_action_row("weather-clear-symbolic", "Weather Location (City, Lat, Lon)", "Default: Udagama, Gampola (7.1643, 80.5696)", &wx_row));

    for (key, title, desc, min_v, max_v, step_v, def_v) in [
        ("radius", "Widget Corner Radius", "Adjust roundness of all desktop widget cards (0 - 32 px)", 0.0, 32.0, 1.0, "18"),
        ("border_w", "Widget Border Thickness", "Set border stroke width around widget cards (0 - 4 px)", 0.0, 4.0, 0.2, "1.1"),
        ("border_a", "Widget Border Opacity", "Adjust accent border visibility around widget cards", 0.0, 1.0, 0.05, "0.30"),
        ("opacity", "Widget Card Opacity", "Adjust glass background transparency of widget cards", 0.15, 1.0, 0.05, "0.86"),
    ] {
        let sc = Scale::with_range(Orientation::Horizontal, min_v, max_v, step_v);
        sc.set_width_request(150);
        sc.set_valign(Align::Center);
        sc.set_draw_value(true);
        sc.set_value(get_kv(key, def_v).parse::<f64>().unwrap_or(18.0));
        let cp_sl = cfg_path.clone();
        let ks = key.to_string();
        sc.connect_value_changed(move |s| {
            set_kv(&cp_sl, &ks, &format!("{:.2}", s.value()));
            spawn_sh(r#"pkill -x niri-widgets || true; nohup "$HOME/.local/bin/niri-widgets" >/dev/null 2>&1 &"#);
        });
        srv_card.append(&make_action_row("preferences-desktop-appearance-symbolic", title, desc, &sc));
    }

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    let btn_front = Button::with_label("Toggle Overlay Mode (Mod+D)");
    btn_front.add_css_class("ms-btn");
    btn_front.connect_clicked(|_| { spawn_sh("pkill -USR1 -x niri-widgets || true"); });

    let btn_reset = Button::with_label("Reset All Positions");
    btn_reset.add_css_class("ms-btn");
    {
        let cp_rst = cfg_path.clone();
        btn_reset.connect_clicked(move |_| {
            let kept: Vec<String> = fs::read_to_string(&cp_rst).unwrap_or_default().lines()
                .filter(|l| !l.contains("_pos=")).map(|s| s.to_string()).collect();
            let _ = fs::write(&cp_rst, kept.join("\n") + "\n");
            spawn_sh(r#"pkill -x niri-widgets || true; nohup "$HOME/.local/bin/niri-widgets" >/dev/null 2>&1 &"#);
        });
    }
    btn_row.append(&btn_front);
    btn_row.append(&btn_reset);
    srv_card.append(&btn_row);
    root.append(&srv_card);

    let list_hdr = Label::new(Some("Enabled Widgets (12 Modules)"));
    list_hdr.add_css_class("ms-sec"); list_hdr.set_xalign(0.0); root.append(&list_hdr);

    let w_card = GtkBox::new(Orientation::Vertical, 6);
    w_card.add_css_class("ms-card");

    for (key, title, desc) in [
        ("mond", "Mond Clock & Weather", "Anurati weekday header, date, clock & live local weather"),
        ("media", "Now Playing & 32-Band Visualizer", "Live Bluetooth/PipeWire audio spectrum + active track"),
        ("sys", "System Telemetry Rings", "Circular CPU, RAM, Disk & Battery gauges"),
        ("net", "Network & Uptime", "Live download/upload speeds & session uptime"),
        ("cal", "Calendar & Events / Birthdays", "Month grid with saved birthdays & reminders"),
        ("greet", "Animated Greeting Card", "Personalized greeting with Matrix / Dots / Pulse animations"),
        ("comp", "Compass Widget", "Animated directional compass rose"),
        ("trash", "Recycle Bin", "Live Trash item count with 1-click open"),
        ("note", "Scratchpad + Note History", "Auto-saving desktop note with timestamped snapshots"),
        ("apps", "Android App Folder", "1:1 rounded-square app launcher grid with icons"),
        ("contacts", "Contacts & Mail Lister", "Quick phone/email list with 1-click clipboard copy"),
        ("calc", "Desktop Calculator", "Interactive keypad & expression evaluator"),
    ] {
        let sw = Switch::new();
        sw.set_active(get_kv(key, "1") != "0"); sw.set_valign(Align::Center); sw.set_can_focus(false);
        let cp = cfg_path.clone(); let ks = key.to_string();
        sw.connect_state_set(move |_, on| {
            set_kv(&cp, &ks, if on { "1" } else { "0" });
            spawn_sh(r#"pkill -x niri-widgets || true; nohup "$HOME/.local/bin/niri-widgets" >/dev/null 2>&1 &"#);
            glib::Propagation::Proceed
        });
        w_card.append(&make_action_row("application-x-addon-symbolic", title, desc, &sw));
    }

    root.append(&w_card);
    root
}
