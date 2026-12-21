use adw::prelude::*;
use adw::{
    ActionRow, Application, ApplicationWindow, Clamp, ComboRow, HeaderBar, PreferencesGroup,
    PreferencesPage, Toast, ToastOverlay,
};
use gtk::glib::{idle_add_local, ControlFlow};
use gtk::{
    Align, Box as GtkBox, Button, CssProvider, Label, Orientation, PasswordEntry,
    ProgressBar, ScrolledWindow, StringList, Switch, TextView, STYLE_PROVIDER_PRIORITY_USER,
};
use std::cell::RefCell;
use std::env;
use std::fs::{self, Permissions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;

#[derive(Clone)]
struct InstallFlags {
    prebuilt_bins: bool,
    force_build: bool,
    skip_rust_apps: bool,
    skip_icons: bool,
    skip_qt_themes: bool,
    skip_gtk_themes: bool,
    install_niri_config: bool,
    install_shell_config: bool,
    enable_user_services: bool,
    setup_init_session: bool,
    init_sys: String,
}

enum ProgressMsg {
    Status { fraction: f64, label: String },
    LogLine(String),
    Finished { success: bool, summary: String },
}

fn load_material_you_css() {
    let css = r#"
        window, window.background, .background, preferencespage, viewport {
            background-color: #141218;
            background-image: none;
            color: #e6e0e9;
            overflow: hidden;
        }
        headerbar, headerbar.titlebar {
            background-color: #1d1b20;
            background-image: none;
            color: #e6e0e9;
            border-bottom: 1px solid #2b2930;
            min-height: 44px;
            overflow: hidden;
        }
        scrollbar, scrollbar trough, scrollbar slider {
            border-radius: 999px;
            overflow: hidden;
        }
        scrollbar slider {
            background-color: #49454f;
            min-width: 6px;
            min-height: 24px;
        }
        scrollbar slider:hover {
            background-color: #938f99;
        }
        .m3-title {
            font-size: 20px;
            font-weight: 700;
            color: #e6e0e9;
        }
        .m3-sub {
            font-size: 12px;
            color: #cac4d0;
        }
        preferencesgroup > box > box.boxed-list,
        list.boxed-list,
        .card {
            background-color: #1d1b20;
            background-image: none;
            color: #e6e0e9;
            border-radius: 18px;
            border: 1px solid #322f37;
            overflow: hidden;
        }
        row, row.activatable {
            background-color: #1d1b20;
            background-image: none;
            color: #e6e0e9;
            padding: 9px 14px;
            border-bottom: 1px solid #2b2930;
            border-radius: 0;
            overflow: hidden;
        }
        row:first-child {
            border-top-left-radius: 18px;
            border-top-right-radius: 18px;
        }
        row:last-child {
            border-bottom: none;
            border-bottom-left-radius: 18px;
            border-bottom-right-radius: 18px;
        }
        row:only-child {
            border-radius: 18px;
        }
        row:hover {
            background-color: #25232a;
        }
        switch {
            background-color: #2b2930;
            border: 1px solid #938f99;
            border-radius: 999px;
            min-width: 46px;
            min-height: 26px;
            overflow: hidden;
        }
        switch:checked {
            background-color: #d0bcff;
            border-color: #d0bcff;
        }
        switch > slider {
            background-color: #938f99;
            border-radius: 999px;
            min-width: 16px;
            min-height: 16px;
            margin: 4px;
        }
        switch:checked > slider {
            background-color: #381e72;
            border-radius: 999px;
            min-width: 20px;
            min-height: 20px;
            margin: 2px;
        }
        passwordentry {
            background-color: #141218;
            color: #e6e0e9;
            border: 1px solid #49454f;
            border-radius: 12px;
            padding: 4px 10px;
            min-width: 220px;
            overflow: hidden;
        }
        passwordentry:focus-within {
            border-color: #d0bcff;
        }
        progressbar, progressbar trough, progressbar progress {
            min-height: 10px;
            border-radius: 999px;
            overflow: hidden;
        }
        progressbar trough {
            background-color: #2b2930;
        }
        progressbar progress {
            background-color: #d0bcff;
        }
        .m3-log {
            background-color: #1d1b20;
            border: 1px solid #322f37;
            border-radius: 16px;
            overflow: hidden;
        }
        textview, textview text {
            background-color: #1d1b20;
            color: #e6e0e9;
            font-family: monospace;
            font-size: 11px;
            border-radius: 16px;
        }
        button.suggested-action {
            background-color: #d0bcff;
            background-image: none;
            color: #381e72;
            font-weight: 700;
            border-radius: 999px;
            padding: 9px 22px;
            border: none;
            overflow: hidden;
        }
        button.suggested-action:hover {
            background-color: #e8def8;
        }
        button.flat {
            background-color: #2b2930;
            background-image: none;
            color: #e6e0e9;
            border-radius: 999px;
            padding: 9px 18px;
            border: none;
            overflow: hidden;
        }
        button.flat:hover {
            background-color: #36343b;
        }
    "#;

    let provider = CssProvider::new();
    provider.load_from_data(css);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&display, &provider, STYLE_PROVIDER_PRIORITY_USER);
    }
}

fn make_switch_row(title: &str, subtitle: &str, active: bool) -> (ActionRow, Switch) {
    let sw = Switch::builder()
        .active(active)
        .valign(Align::Center)
        .build();

    let row = ActionRow::builder()
        .title(title)
        .subtitle(subtitle)
        .activatable_widget(&sw)
        .build();
    row.add_suffix(&sw);

    (row, sw)
}

fn init_sys_from_index(idx: u32) -> &'static str {
    match idx {
        1 => "systemd",
        2 => "dinit",
        3 => "runit",
        4 => "openrc",
        5 => "s6",
        _ => "auto",
    }
}

fn estimate_progress(line: &str, current: f64) -> (f64, Option<String>) {
    let lower = line.to_lowercase();
    if lower.contains("skipping") {
        return (current.max(0.20), Some(line.trim().to_string()));
    }
    if lower.contains("rust") || lower.contains("cargo") || lower.contains("bin/") {
        return (
            0.40_f64.max(current),
            Some("Processing Rust utilities...".to_string()),
        );
    }
    if lower.contains("niri") || lower.contains("config") {
        return (
            0.60_f64.max(current),
            Some("Applying configuration files...".to_string()),
        );
    }
    if lower.contains("icon") || lower.contains("gtk") {
        return (
            0.75_f64.max(current),
            Some("Processing icon and GTK themes...".to_string()),
        );
    }
    if lower.contains("qt") || lower.contains("kvantum") {
        return (
            0.88_f64.max(current),
            Some("Processing Qt and Kvantum themes...".to_string()),
        );
    }
    if lower.contains("service") || lower.contains("init") || lower.contains("session") {
        return (
            0.95_f64.max(current),
            Some("Configuring services and session...".to_string()),
        );
    }
    (current, None)
}

fn create_askpass_helper(pass_file: &str) -> Result<String, String> {
    let helper_path = format!("{}.sh", pass_file);
    let script = format!(
        "#!/usr/bin/env bash\ncat '{}'\n",
        pass_file.replace('\'', "'\\''")
    );
    fs::write(&helper_path, script).map_err(|e| format!("Failed writing askpass helper: {}", e))?;
    fs::set_permissions(&helper_path, Permissions::from_mode(0o700))
        .map_err(|e| format!("Failed chmod askpass helper: {}", e))?;
    Ok(helper_path)
}

fn main() {
    let app = Application::builder()
        .application_id("org.lizard.shell.installer")
        .build();

    app.connect_startup(|_| load_material_you_css());

    app.connect_activate(|app| {
        let flags = Rc::new(RefCell::new(InstallFlags {
            prebuilt_bins: true,
            force_build: false,
            skip_rust_apps: false,
            skip_icons: false,
            skip_qt_themes: false,
            skip_gtk_themes: false,
            install_niri_config: true,
            install_shell_config: true,
            enable_user_services: true,
            setup_init_session: true,
            init_sys: "auto".to_string(),
        }));

        let toast_overlay = ToastOverlay::new();
        let outer_box = GtkBox::new(Orientation::Vertical, 0);

        let header = HeaderBar::new();
        outer_box.append(&header);

        let body_scroll = ScrolledWindow::builder()
            .vexpand(true)
            .hexpand(true)
            .build();

        let content_box = GtkBox::new(Orientation::Vertical, 12);
        content_box.set_margin_top(14);
        content_box.set_margin_bottom(12);
        content_box.set_margin_start(20);
        content_box.set_margin_end(20);

        let hero_box = GtkBox::new(Orientation::Vertical, 2);
        let hero_title = Label::new(Some("Niri Installer"));
        hero_title.add_css_class("m3-title");
        hero_title.set_halign(Align::Start);

        let hero_sub = Label::new(Some(
            "Toggle every component manually, monitor progress, and view logs in-app.",
        ));
        hero_sub.add_css_class("m3-sub");
        hero_sub.set_halign(Align::Start);

        hero_box.append(&hero_title);
        hero_box.append(&hero_sub);
        content_box.append(&hero_box);

        let page = PreferencesPage::new();

        let rust_group = PreferencesGroup::builder()
            .title("Rust Utilities")
            .build();

        let (prebuilt_row, prebuilt_sw) = make_switch_row(
            "Install Prebuilt Binaries",
            "Copy prebuilt tools from bin/ to ~/.local/bin",
            true,
        );
        let (force_build_row, force_build_sw) = make_switch_row(
            "Force Build From Source",
            "Compile Rust utilities via cargo",
            false,
        );
        let (skip_rust_row, skip_rust_sw) = make_switch_row(
            "Skip Rust Utilities",
            "Do not install or compile Rust utilities",
            false,
        );

        rust_group.add(&prebuilt_row);
        rust_group.add(&force_build_row);
        rust_group.add(&skip_rust_row);

        let env_group = PreferencesGroup::builder()
            .title("Dotfiles, Init and Services")
            .build();

        let init_model = StringList::new(&["Auto", "systemd", "dinit", "runit", "openrc", "s6"]);
        let init_row = ComboRow::builder()
            .title("Init System")
            .subtitle("Select target init or keep Auto")
            .model(&init_model)
            .selected(0)
            .build();

        let (niri_cfg_row, niri_cfg_sw) = make_switch_row(
            "Install Niri Configuration",
            "Deploy Niri compositor config files",
            true,
        );
        let (shell_cfg_row, shell_cfg_sw) = make_switch_row(
            "Install Shell and Bar Config",
            "Deploy terminal, shell, and status bar configs",
            true,
        );
        let (user_svc_row, user_svc_sw) = make_switch_row(
            "Enable User Services",
            "Enable user-level background services when available",
            true,
        );
        let (init_sess_row, init_sess_sw) = make_switch_row(
            "Setup Init and Session Integration",
            "Configure init/login/session integration steps",
            true,
        );

        env_group.add(&init_row);
        env_group.add(&niri_cfg_row);
        env_group.add(&shell_cfg_row);
        env_group.add(&user_svc_row);
        env_group.add(&init_sess_row);

        let theme_group = PreferencesGroup::builder()
            .title("Themes and Icons")
            .build();

        let (skip_icons_row, skip_icons_sw) = make_switch_row(
            "Skip Icon Themes",
            "Skip copying icon themes to /usr/share/icons",
            false,
        );
        let (skip_qt_row, skip_qt_sw) = make_switch_row(
            "Skip Qt and Kvantum Themes",
            "Skip copying Kvantum themes and qt6ct QSS",
            false,
        );
        let (skip_gtk_row, skip_gtk_sw) = make_switch_row(
            "Skip GTK Themes",
            "Skip copying GTK theme files",
            false,
        );

        theme_group.add(&skip_icons_row);
        theme_group.add(&skip_qt_row);
        theme_group.add(&skip_gtk_row);

        let auth_group = PreferencesGroup::builder()
            .title("Privileges")
            .build();

        let sudo_entry = PasswordEntry::builder()
            .placeholder_text("Sudo password (optional)")
            .show_peek_icon(true)
            .valign(Align::Center)
            .build();

        let sudo_row = ActionRow::builder()
            .title("Sudo Password")
            .subtitle("Cleared immediately after priming sudo")
            .build();
        sudo_row.add_suffix(&sudo_entry);
        auth_group.add(&sudo_row);

        page.add(&rust_group);
        page.add(&env_group);
        page.add(&theme_group);
        page.add(&auth_group);
        page.set_vexpand(false);

        content_box.append(&page);

        let progress_box = GtkBox::new(Orientation::Vertical, 6);

        let status_label = Label::new(Some("Ready"));
        status_label.add_css_class("m3-sub");
        status_label.set_halign(Align::Start);

        let progress_bar = ProgressBar::new();
        progress_bar.set_fraction(0.0);

        let log_buffer = gtk::TextBuffer::new(None);
        let log_view = TextView::builder()
            .buffer(&log_buffer)
            .editable(false)
            .cursor_visible(false)
            .monospace(true)
            .wrap_mode(gtk::WrapMode::WordChar)
            .left_margin(10)
            .right_margin(10)
            .top_margin(8)
            .bottom_margin(8)
            .build();

        let scroller = ScrolledWindow::builder()
            .child(&log_view)
            .min_content_height(90)
            .max_content_height(115)
            .vexpand(false)
            .build();
        scroller.add_css_class("m3-log");

        progress_box.append(&status_label);
        progress_box.append(&progress_bar);
        progress_box.append(&scroller);
        content_box.append(&progress_box);

        let clamp = Clamp::builder()
            .maximum_size(600)
            .tightening_threshold(500)
            .child(&content_box)
            .build();

        body_scroll.set_child(Some(&clamp));
        outer_box.append(&body_scroll);

        let action_bar = GtkBox::new(Orientation::Horizontal, 10);
        action_bar.set_margin_start(24);
        action_bar.set_margin_end(24);
        action_bar.set_margin_top(8);
        action_bar.set_margin_bottom(16);
        action_bar.set_halign(Align::End);

        let cancel_btn = Button::with_label("Close");
        cancel_btn.add_css_class("flat");

        let run_btn = Button::with_label("Run Installer");
        run_btn.add_css_class("suggested-action");

        action_bar.append(&cancel_btn);
        action_bar.append(&run_btn);
        outer_box.append(&action_bar);

        toast_overlay.set_child(Some(&outer_box));

        let win = ApplicationWindow::builder()
            .application(app)
            .title("Niri Installer")
            .default_width(640)
            .default_height(560)
            .resizable(false)
            .content(&toast_overlay)
            .build();

        {
            let flags = flags.clone();
            init_row.connect_selected_notify(move |row| {
                flags.borrow_mut().init_sys = init_sys_from_index(row.selected()).to_string();
            });
        }
        {
            let flags = flags.clone();
            prebuilt_sw.connect_active_notify(move |sw| {
                flags.borrow_mut().prebuilt_bins = sw.is_active();
            });
        }
        {
            let flags = flags.clone();
            force_build_sw.connect_active_notify(move |sw| {
                flags.borrow_mut().force_build = sw.is_active();
            });
        }
        {
            let flags = flags.clone();
            skip_rust_sw.connect_active_notify(move |sw| {
                flags.borrow_mut().skip_rust_apps = sw.is_active();
            });
        }
        {
            let flags = flags.clone();
            niri_cfg_sw.connect_active_notify(move |sw| {
                flags.borrow_mut().install_niri_config = sw.is_active();
            });
        }
        {
            let flags = flags.clone();
            shell_cfg_sw.connect_active_notify(move |sw| {
                flags.borrow_mut().install_shell_config = sw.is_active();
            });
        }
        {
            let flags = flags.clone();
            user_svc_sw.connect_active_notify(move |sw| {
                flags.borrow_mut().enable_user_services = sw.is_active();
            });
        }
        {
            let flags = flags.clone();
            init_sess_sw.connect_active_notify(move |sw| {
                flags.borrow_mut().setup_init_session = sw.is_active();
            });
        }
        {
            let flags = flags.clone();
            skip_icons_sw.connect_active_notify(move |sw| {
                flags.borrow_mut().skip_icons = sw.is_active();
            });
        }
        {
            let flags = flags.clone();
            skip_qt_sw.connect_active_notify(move |sw| {
                flags.borrow_mut().skip_qt_themes = sw.is_active();
            });
        }
        {
            let flags = flags.clone();
            skip_gtk_sw.connect_active_notify(move |sw| {
                flags.borrow_mut().skip_gtk_themes = sw.is_active();
            });
        }

        {
            let win = win.clone();
            cancel_btn.connect_clicked(move |_| win.close());
        }

        let run_btn_click = run_btn.clone();
        run_btn_click.connect_clicked(move |_| {
            let f = flags.borrow().clone();
            let init_sys = f.init_sys;
            let prebuilt = if f.prebuilt_bins { 1 } else { 0 };
            let force_build = if f.force_build { 1 } else { 0 };
            let skip_rust = if f.skip_rust_apps { 1 } else { 0 };
            let niri_cfg = if f.install_niri_config { 1 } else { 0 };
            let shell_cfg = if f.install_shell_config { 1 } else { 0 };
            let user_svc = if f.enable_user_services { 1 } else { 0 };
            let init_sess = if f.setup_init_session { 1 } else { 0 };
            let skip_icons = if f.skip_icons { 1 } else { 0 };
            let skip_qt = if f.skip_qt_themes { 1 } else { 0 };
            let skip_gtk = if f.skip_gtk_themes { 1 } else { 0 };

            let repo_dir = env::var("NIRI_REPO_DIR").unwrap_or_else(|_| {
                env::current_dir()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|_| ".".to_string())
            });

            let password = sudo_entry.text().to_string();
            sudo_entry.set_text("");

            log_buffer.set_text("");
            progress_bar.set_fraction(0.05);
            status_label.set_text("Starting installer...");
            run_btn.set_sensitive(false);

            if env::var("DRY_RUN_INSTALLER").as_deref() == Ok("1") {
                let preview = format!(
                    "DRY RUN:\ncd '{}'\nINIT_SYS={} INSTALL_PREBUILT_BINS={} FORCE_BUILD={} SKIP_RUST_APPS={} INSTALL_NIRI_CONFIG={} INSTALL_SHELL_CONFIG={} ENABLE_USER_SERVICES={} SETUP_INIT_SESSION={} SKIP_ICONS={} SKIP_QT_THEMES={} SKIP_GTK_THEMES={} ./install.sh\n",
                    repo_dir, init_sys, prebuilt, force_build, skip_rust, niri_cfg, shell_cfg, user_svc, init_sess, skip_icons, skip_qt, skip_gtk
                );
                log_buffer.set_text(&preview);
                progress_bar.set_fraction(1.0);
                status_label.set_text("Dry run complete");
                run_btn.set_sensitive(true);
                toast_overlay.add_toast(Toast::new("Dry run complete"));
                return;
            }

            let (tx, rx) = mpsc::channel::<ProgressMsg>();
            let repo_clone = repo_dir.clone();

            thread::spawn(move || {
                let mut secret_file: Option<String> = None;
                let mut helper_script: Option<String> = None;

                if !password.is_empty() {
                    let path = format!("/tmp/niri-sudo-{}", std::process::id());
                    match fs::File::create(&path).and_then(|mut file| {
                        fs::set_permissions(&path, Permissions::from_mode(0o600))?;
                        file.write_all(password.as_bytes())?;
                        Ok(())
                    }) {
                        Ok(()) => {
                            secret_file = Some(path.clone());
                            match create_askpass_helper(&path) {
                                Ok(helper) => {
                                    helper_script = Some(helper.clone());
                                    let _ = tx.send(ProgressMsg::Status {
                                        fraction: 0.12,
                                        label: "Authenticating sudo...".to_string(),
                                    });
                                    let auth_status = Command::new("sudo")
                                        .args(["-S", "-v"])
                                        .stdin(Stdio::piped())
                                        .stdout(Stdio::null())
                                        .stderr(Stdio::piped())
                                        .spawn()
                                        .and_then(|mut child| {
                                            if let Some(mut stdin) = child.stdin.take() {
                                                let _ = writeln!(stdin, "{}", password);
                                            }
                                            child.wait()
                                        });

                                    match auth_status {
                                        Ok(st) if st.success() => {
                                            let _ = tx.send(ProgressMsg::LogLine(
                                                "Sudo session authenticated.\n".to_string(),
                                            ));
                                        }
                                        Ok(st) => {
                                            let _ = tx.send(ProgressMsg::LogLine(format!(
                                                "Warning: sudo -S exited with {}\n",
                                                st
                                            )));
                                        }
                                        Err(e) => {
                                            let _ = tx.send(ProgressMsg::LogLine(format!(
                                                "Warning: sudo auth error: {}\n",
                                                e
                                            )));
                                        }
                                    }
                                }
                                Err(e) => {
                                    let _ = tx.send(ProgressMsg::LogLine(format!(
                                        "{}\n",
                                        e
                                    )));
                                }
                            }
                        }
                        Err(e) => {
                            let _ = tx.send(ProgressMsg::LogLine(format!(
                                "Failed preparing sudo helper: {}\n",
                                e
                            )));
                        }
                    }
                }

                let _ = tx.send(ProgressMsg::LogLine(format!(
                    "Running ./install.sh in {} (INIT_SYS={})\n",
                    repo_clone, init_sys
                )));

                let mut cmd = Command::new("bash");
                cmd.arg("-lc")
                    .arg(format!("cd '{}' && ./install.sh 2>&1", repo_clone))
                    .env("INIT_SYS", &init_sys)
                    .env("INSTALL_PREBUILT_BINS", prebuilt.to_string())
                    .env("FORCE_BUILD", force_build.to_string())
                    .env("SKIP_RUST_APPS", skip_rust.to_string())
                    .env("INSTALL_NIRI_CONFIG", niri_cfg.to_string())
                    .env("INSTALL_SHELL_CONFIG", shell_cfg.to_string())
                    .env("ENABLE_USER_SERVICES", user_svc.to_string())
                    .env("SETUP_INIT_SESSION", init_sess.to_string())
                    .env("SKIP_ICONS", skip_icons.to_string())
                    .env("SKIP_QT_THEMES", skip_qt.to_string())
                    .env("SKIP_GTK_THEMES", skip_gtk.to_string())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null());

                if let Some(ref helper) = helper_script {
                    cmd.env("SUDO_ASKPASS", helper);
                }

                match cmd.spawn() {
                    Ok(mut child) => {
                        let mut frac = 0.15_f64;
                        if let Some(stdout) = child.stdout.take() {
                            let reader = BufReader::new(stdout);
                            for line in reader.lines().map_while(Result::ok) {
                                let (next_frac, maybe_status) = estimate_progress(&line, frac);
                                frac = next_frac;
                                if let Some(st) = maybe_status {
                                    let _ = tx.send(ProgressMsg::Status {
                                        fraction: frac,
                                        label: st,
                                    });
                                }
                                let _ = tx.send(ProgressMsg::LogLine(format!("{}\n", line)));
                            }
                        }

                        match child.wait() {
                            Ok(status) if status.success() => {
                                let _ = tx.send(ProgressMsg::Finished {
                                    success: true,
                                    summary: "Installation completed successfully".to_string(),
                                });
                            }
                            Ok(status) => {
                                let _ = tx.send(ProgressMsg::Finished {
                                    success: false,
                                    summary: format!("Installer exited with status {}", status),
                                });
                            }
                            Err(e) => {
                                let _ = tx.send(ProgressMsg::Finished {
                                    success: false,
                                    summary: format!("Failed waiting for installer: {}", e),
                                });
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(ProgressMsg::Finished {
                            success: false,
                            summary: format!("Failed to start installer: {}", e),
                        });
                    }
                }

                if let Some(p) = secret_file {
                    let _ = fs::remove_file(p);
                }
                if let Some(h) = helper_script {
                    let _ = fs::remove_file(h);
                }
            });

            let progress_bar_ui = progress_bar.clone();
            let status_label_ui = status_label.clone();
            let log_buffer_ui = log_buffer.clone();
            let log_view_ui = log_view.clone();
            let run_btn_ui = run_btn.clone();
            let toast_ui = toast_overlay.clone();

            idle_add_local(move || {
                while let Ok(msg) = rx.try_recv() {
                    match msg {
                        ProgressMsg::Status { fraction, label } => {
                            progress_bar_ui.set_fraction(fraction.clamp(0.0, 1.0));
                            status_label_ui.set_text(&label);
                        }
                        ProgressMsg::LogLine(text) => {
                            let mut end_iter = log_buffer_ui.end_iter();
                            log_buffer_ui.insert(&mut end_iter, &text);
                            let mut scroll_iter = log_buffer_ui.end_iter();
                            log_view_ui.scroll_to_iter(&mut scroll_iter, 0.0, false, 0.0, 1.0);
                        }
                        ProgressMsg::Finished { success, summary } => {
                            progress_bar_ui.set_fraction(if success {
                                1.0
                            } else {
                                progress_bar_ui.fraction()
                            });
                            status_label_ui.set_text(&summary);
                            run_btn_ui.set_sensitive(true);
                            toast_ui.add_toast(Toast::new(&summary));
                            return ControlFlow::Break;
                        }
                    }
                }
                ControlFlow::Continue
            });
        });

        win.present();
    });

    app.run();
}
