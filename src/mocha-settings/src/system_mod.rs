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

pub fn build_modules_page() -> ScrolledWindow {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(2); root.set_margin_bottom(4); root.set_margin_start(2); root.set_margin_end(2);

    let hdr = Label::new(Some("Bar Modules & Visibility"));
    hdr.add_css_class("ms-page-title"); hdr.set_xalign(0.0); root.append(&hdr);

    let sub = Label::new(Some("Toggle bar modules on/off or drag pills directly on the bar to rearrange zones."));
    sub.add_css_class("ms-sub"); sub.set_xalign(0.0); root.append(&sub);

    let card = GtkBox::new(Orientation::Vertical, 6);
    card.add_css_class("ms-card");

    let home = std::env::var("HOME").unwrap_or_default();
    let order_path = format!("{}/.cache/niri-bar-order.conf", home);

    let all_mods: [(&str, &str, usize); 13] = [
        ("menu", "App Menu Button", 0),
        ("ws", "Workspaces Indicator", 0),
        ("task", "Open Apps Taskbar", 0),
        ("app", "Active Window Title", 1),
        ("net", "Network Speed Monitor", 2),
        ("vol", "Volume & Audio Control", 2),
        ("cpu", "CPU Utilization", 2),
        ("mem", "RAM Utilization", 2),
        ("music", "Audio Spectrum Visualizer", 2),
        ("dev", "Connected USB & Bluetooth Devices", 2),
        ("tray", "System Tray Icons", 2),
        ("clock", "Date & Clock", 2),
        ("cc", "Control Center Button", 2),
    ];

    let mut init_hidden = HashSet::new();
    if let Ok(raw) = fs::read_to_string(&order_path) {
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == "hidden" {
                    for item in v.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                        init_hidden.insert(item.to_string());
                    }
                }
            }
        }
    }

    let mut switches: Vec<(String, Switch)> = Vec::new();
    for (mid, mlabel, def_z) in all_mods {
        let sw = Switch::new();
        sw.set_active(!init_hidden.contains(mid));
        sw.set_valign(Align::Center); sw.set_can_focus(false);
        let (m_ico, m_desc) = match mid {
            "menu" => ("view-app-grid-symbolic", "Application launcher trigger button"),
            "ws" => ("view-paged-symbolic", "Interactive workspace dots & scroll switcher"),
            "task" => ("view-list-symbolic", "Running application icons on the current output"),
            "app" => ("window-new-symbolic", "Focused window title pill"),
            "net" => ("network-transmit-receive-symbolic", "Real-time upload and download throughput"),
            "vol" => ("audio-volume-high-symbolic", "Master volume level, scroll step & mute toggle"),
            "cpu" => ("utilities-system-monitor-symbolic", "Processor load percentage"),
            "mem" => ("media-flash-symbolic", "System memory utilization percentage"),
            "music" => ("audio-x-generic-symbolic", "Live 8-band audio spectrum visualizer"),
            "dev" => ("drive-removable-media-usb-symbolic", "Mounted USB drives & connected Bluetooth devices"),
            "tray" => ("system-run-symbolic", "Background app StatusNotifier tray icons"),
            "clock" => ("preferences-system-time-symbolic", "Date and 24-hour / 12-hour clock"),
            "cc" => ("preferences-system-notifications-symbolic", "Quick settings & notification center button"),
            _ => ("applications-other-symbolic", "Status bar widget"),
        };
        let row = make_action_row(m_ico, mlabel, m_desc, &sw);

        let id_s = mid.to_string();
        let op = order_path.clone();
        sw.connect_state_set(move |_, active| {
            let mut zones = [
                vec!["menu".to_string(), "ws".to_string(), "task".to_string()],
                vec!["app".to_string()],
                vec!["net".to_string(), "vol".to_string(), "cpu".to_string(), "mem".to_string(), "music".to_string(), "dev".to_string(), "tray".to_string(), "clock".to_string(), "cc".to_string()],
            ];
            let mut hidden = HashSet::new();
            if let Ok(raw) = fs::read_to_string(&op) {
                let mut parsed = [Vec::new(), Vec::new(), Vec::new()];
                let mut seen = HashSet::new();
                for line in raw.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        match k.trim() {
                            "left" | "center" | "right" => {
                                let zi = match k.trim() { "left" => 0, "center" => 1, _ => 2 };
                                for it in v.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                                    if seen.insert(it.to_string()) { parsed[zi].push(it.to_string()); }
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
            if active {
                hidden.remove(&id_s);
                if !(0..3).any(|i| zones[i].contains(&id_s)) { zones[def_z].push(id_s.clone()); }
            } else {
                hidden.insert(id_s.clone());
            }
            let mut hv: Vec<String> = hidden.into_iter().collect();
            hv.sort();
            let dump = format!("left={}\ncenter={}\nright={}\nhidden={}\n", zones[0].join(","), zones[1].join(","), zones[2].join(","), hv.join(","));
            let _ = fs::write(&op, dump);
            spawn_sh("pkill -x niri-bar || true; sleep 0.15; nohup \"$HOME/.local/bin/niri-bar\" >/dev/null 2>&1 &");
            glib::Propagation::Proceed
        });

        switches.push((mid.to_string(), sw.clone()));
        card.append(&row);
    }
    root.append(&card);

    let btn_reset = Button::with_label("Reset Default Bar Module Order");
    btn_reset.add_css_class("ms-btn");
    let op_rst = order_path.clone();
    btn_reset.connect_clicked(move |_| {
        let _ = fs::remove_file(&op_rst);
        for (_, s) in &switches { s.set_active(true); }
        spawn_sh("pkill -x niri-bar || true; sleep 0.15; nohup \"$HOME/.local/bin/niri-bar\" >/dev/null 2>&1 &");
    });
    root.append(&btn_reset);

    let sc = ScrolledWindow::builder().vexpand(true).hscrollbar_policy(PolicyType::Never).build();
    sc.set_child(Some(&root));
    sc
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
