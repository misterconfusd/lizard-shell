use std::{collections::HashMap, env, fs, path::Path, process::Command};

fn kv(m: &HashMap<String, String>, k: &str, d: i32) -> i32 {
    m.get(k).and_then(|v| v.trim().parse().ok()).unwrap_or(d)
}
fn col<'a>(c: &'a HashMap<String, String>, k: &str, d: &'a str) -> &'a str {
    c.get(k).map(|s| s.as_str()).unwrap_or(d)
}
fn read_kv_file(path: &str, define_mode: bool) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Ok(txt) = fs::read_to_string(path) {
        for l in txt.lines() {
            if define_mode {
                let p: Vec<&str> = l.split_whitespace().collect();
                if p.len() >= 3 && p[0] == "@define-color" {
                    map.insert(p[1].into(), p[2].trim_end_matches(';').into());
                }
            } else if let Some((k, v)) = l.split_once('=') {
                map.insert(k.trim().into(), v.trim().into());
            }
        }
    }
    map
}

fn build_gtk_css(c: &HashMap<String, String>, cfg: &HashMap<String, String>) -> String {
    let (pri, on_pri) = (col(c, "primary", "#cba6f7"), col(c, "on_primary", "#11111b"));
    let (sec, err) = (col(c, "secondary", "#f5c2e7"), col(c, "error", "#f38ba8"));
    let (t0, t1) = (col(c, "surface_container_lowest", "#11111b"), col(c, "surface_container_low", "#181825"));
    let (t2, t3) = (col(c, "surface_container", "#1e1e2e"), col(c, "surface_container_high", "#313244"));
    let (t4, brd) = (col(c, "surface_container_highest", "#45475a"), col(c, "outline_variant", "#585b70"));
    let (fg, dim) = (col(c, "on_surface", "#cdd6f4"), col(c, "on_surface_variant", "#bac2de"));
    let (win_r, card_r, btn_r) = (kv(cfg, "app_win_r", 12), kv(cfg, "app_card_r", 10), kv(cfg, "app_btn_r", 8));
    let (pad, sb_w, sb_r) = (kv(cfg, "app_pad", 8), kv(cfg, "app_sb", 6), kv(cfg, "app_sb_r", 99));
    let (pop_r, pv) = (kv(cfg, "pop_r", 12), (pad / 2).max(4));

    format!(
"@define-color accent_color {pri}; @define-color accent_bg_color {pri}; @define-color accent_fg_color {on_pri};
@define-color destructive_color {err}; @define-color destructive_bg_color {err}; @define-color destructive_fg_color {on_pri};
@define-color window_bg_color {t0}; @define-color window_fg_color {fg};
@define-color view_bg_color {t1}; @define-color view_fg_color {fg};
@define-color headerbar_bg_color {t0}; @define-color headerbar_fg_color {fg};
@define-color card_bg_color {t2}; @define-color card_fg_color {fg};
@define-color popover_bg_color {t2}; @define-color popover_fg_color {fg};
@define-color sidebar_bg_color {t0}; @define-color sidebar_fg_color {fg};
@define-color theme_bg_color {t0}; @define-color theme_fg_color {fg};
@define-color theme_base_color {t1}; @define-color theme_text_color {fg};
@define-color theme_selected_bg_color {pri}; @define-color theme_selected_fg_color {on_pri};
@define-color borders alpha({brd}, 0.38);

window, .background {{ background-color: {t0}; color: {fg}; }}
decoration, window.csd {{ border-radius: {win_r}px; border: 1px solid alpha({brd}, 0.45); background-clip: padding-box; box-shadow: 0 12px 32px rgba(0,0,0,0.50); }}
paned > separator {{ min-width: 1px; min-height: 1px; background-color: alpha({brd}, 0.25); }}
headerbar, .titlebar, toolbar, .primary-toolbar {{ background-color: {t0}; background-image: none; color: {fg}; border-bottom: 1px solid alpha({brd}, 0.28); box-shadow: none; min-height: 40px; padding: 6px 12px; }}
headerbar button.titlebutton {{ min-width: 22px; min-height: 22px; padding: 0; margin: 0 3px; border-radius: 999px; background: alpha({fg}, 0.07); border: none; }}
headerbar button.titlebutton:hover {{ background: {pri}; color: {on_pri}; }}
.view, textview, iconview, treeview {{ background-color: {t1}; color: {fg}; }}
iconview, .view {{ padding: 10px; }}
.view:selected, treeview:selected, iconview:selected, flowboxchild:selected, row:selected {{ background-color: alpha({pri}, 0.12); color: {pri}; font-weight: 700; border-radius: {btn_r}px; background-clip: padding-box; }}
.sidebar, placessidebar, stacksidebar {{ background-color: {t0}; color: {fg}; border: none; }}
placessidebar scrolledwindow, placessidebar viewport, placessidebar .frame, scrolledwindow.frame {{ border: none; box-shadow: none; background: transparent; }}
placessidebar list, stacksidebar list, list.sidebar {{ background: transparent; padding: 8px 10px; }}
placessidebar row, placessidebar row.sidebar-row, stacksidebar row, .sidebar row {{ min-height: 32px; padding: 5px 10px; margin: 2px 4px; border-radius: {btn_r}px; border-left: 3px solid transparent; transition: all 140ms ease; }}
placessidebar row image, .sidebar row image {{ margin-right: 10px; opacity: 0.85; }}
placessidebar row:hover, stacksidebar row:hover, .sidebar row:hover {{ background-color: alpha({fg}, 0.06); }}
placessidebar row:selected, stacksidebar row:selected, .sidebar row:selected {{ background-color: alpha({pri}, 0.10); color: {pri}; border-left: 3px solid {pri}; font-weight: 700; background-clip: padding-box; }}
frame > border, .frame, .card {{ background-color: {t2}; border-radius: {card_r}px; border: 1px solid alpha({brd}, 0.35); }}
button {{ background-color: {t2}; background-image: none; color: {fg}; border: 1px solid alpha({brd}, 0.42); border-radius: {btn_r}px; background-clip: padding-box; padding: {pv}px {pad}px; margin: 2px; min-height: 28px; box-shadow: none; transition: all 140ms ease; }}
button.image-button, button.flat, headerbar button:not(.suggested-action):not(.destructive-action), toolbar button, spinbutton button {{ padding: 4px 8px; min-height: 28px; min-width: 28px; margin: 0 2px; }}
button.flat {{ background-color: transparent; border-color: transparent; }}
button:hover, button.flat:hover {{ background-color: {t3}; border-color: alpha({pri}, 0.65); }}
button:checked, button.suggested-action {{ background-color: alpha({pri}, 0.16); color: {pri}; border-color: {pri}; font-weight: 700; }}
.path-bar {{ margin-left: 10px; background-color: {t2}; border-radius: {btn_r}px; padding: 2px; border: 1px solid alpha({brd}, 0.30); }}
.path-bar button {{ padding: 3px 10px; margin: 0 1px; border-radius: {btn_r}px; background-color: transparent; border: none; min-height: 24px; }}
.path-bar button:hover {{ background-color: alpha({fg}, 0.08); }}
.path-bar button:checked, .path-bar button.current-dir {{ background-color: alpha({pri}, 0.12); color: {pri}; font-weight: 700; }}
entry, spinbutton, searchbar > revealer > box {{ background-color: {t2}; color: {fg}; border: 1px solid alpha({brd}, 0.45); border-radius: {btn_r}px; padding: {pv}px {pad}px; min-height: 28px; box-shadow: none; }}
entry:focus {{ border-color: {pri}; box-shadow: 0 0 0 2px alpha({pri}, 0.22); }}
combobox button.combo, dropdown > button {{ background-color: {t2}; color: {fg}; border: 1px solid alpha({brd}, 0.42); border-radius: {btn_r}px; padding: {pv}px {pad}px; min-height: 28px; }}
combobox button.combo:hover, dropdown > button:hover {{ border-color: {pri}; background-color: {t3}; }}
switch {{ background-color: {t3}; border: 1px solid alpha({brd}, 0.45); border-radius: 999px; min-width: 42px; min-height: 22px; }}
switch:checked {{ background-color: {pri}; border-color: {pri}; }}
switch slider {{ background-color: {fg}; border-radius: 999px; min-width: 16px; min-height: 16px; margin: 2px; }}
switch:checked slider {{ background-color: {on_pri}; }}
check, radio {{ background-color: {t2}; border: 1.5px solid alpha({brd}, 0.65); min-width: 16px; min-height: 16px; }}
check {{ border-radius: 5px; }} radio {{ border-radius: 999px; }}
check:checked, radio:checked {{ background-color: {pri}; border-color: {pri}; color: {on_pri}; }}
check:checked {{ -gtk-icon-source: -gtk-icontheme(\"object-select-symbolic\"); }}
radio:checked {{ -gtk-icon-source: -gtk-icontheme(\"bullet-symbolic\"); }}
dialog > box, messagedialog > box {{ padding: 14px 16px; }}
dialog .dialog-action-area, dialog actionbar, actionbar {{ padding: 10px 14px; }}
dialog .dialog-action-area button, actionbar button {{ margin: 0 4px; }}
flowboxchild {{ padding: 6px; margin: 4px; border-radius: {btn_r}px; }}
notebook > header {{ background-color: {t0}; border-bottom: 1px solid alpha({brd}, 0.28); padding: 8px 14px; }}
notebook > header tabs {{ margin: 0 4px; }}
notebook > header tab {{ padding: 6px 14px; border-radius: {btn_r}px; margin: 2px 5px; color: {dim}; background: transparent; }}
notebook > header tab:hover {{ background-color: alpha({fg}, 0.06); color: {fg}; }}
notebook > header tab:checked {{ background-color: alpha({pri}, 0.12); color: {pri}; font-weight: 700; background-clip: padding-box; }}
notebook > stack {{ padding: 12px; background-color: {t1}; }}
menu, .menu, .context-menu, popover, popover.background, tooltip, tooltip.background {{ background-color: {t2}; background-image: none; color: {fg}; border: 1px solid alpha({pri}, 0.35); border-radius: {pop_r}px; background-clip: padding-box; padding: 6px; box-shadow: 0 10px 28px rgba(0,0,0,0.52); }}
popover listview, popover list {{ background: transparent; min-width: 160px; }}
menuitem, modelbutton, popover listview > row, popover list > row {{ border-radius: {btn_r}px; padding: 5px 12px; margin: 2px 4px; min-height: 24px; }}
menuitem:hover, modelbutton:hover, popover listview > row:hover, popover list > row:hover, popover listview > row:selected {{ background-color: alpha({pri}, 0.12); color: {pri}; font-weight: 700; background-clip: padding-box; }}
statusbar {{ background-color: {t0}; border-top: 1px solid alpha({brd}, 0.25); padding: 6px 14px; min-height: 28px; color: {dim}; }}
statusbar frame, statusbar frame > border {{ border: none; box-shadow: none; background: transparent; padding: 0; }}
statusbar separator {{ margin: 2px 10px; background-color: alpha({brd}, 0.35); min-width: 1px; }}
scrollbar slider {{ background-color: alpha({sec}, 0.30); border-radius: {sb_r}px; min-width: {sb_w}px; min-height: {sb_w}px; }}
scrollbar slider:hover {{ background-color: {pri}; }}
XfdesktopWindow, XfdesktopWindow > *, .xfdesktop-icon-view, NemoDesktopWindow, .nemo-desktop .view {{ background-color: transparent; background-image: none; }}"
    )
}

fn build_qt_qss(c: &HashMap<String, String>, cfg: &HashMap<String, String>) -> String {
    let (pri, on_pri) = (col(c, "primary", "#cba6f7"), col(c, "on_primary", "#11111b"));
    let (t0, t1) = (col(c, "surface_container_lowest", "#11111b"), col(c, "surface_container_low", "#181825"));
    let (t2, t3) = (col(c, "surface_container", "#1e1e2e"), col(c, "surface_container_high", "#313244"));
    let (brd, fg, dim) = (col(c, "outline_variant", "#585b70"), col(c, "on_surface", "#cdd6f4"), col(c, "on_surface_variant", "#bac2de"));
    let (card_r, btn_r) = (kv(cfg, "app_card_r", 10), kv(cfg, "app_btn_r", 8));
    let (pad, sb_w, sb_r, pop_r) = (kv(cfg, "app_pad", 8), kv(cfg, "app_sb", 6), kv(cfg, "app_sb_r", 3), kv(cfg, "pop_r", 12));
    let pv = (pad / 2).max(4);

    format!(
"QWidget {{ background-color: {t0}; color: {fg}; selection-background-color: {t3}; selection-color: {pri}; }}
QMainWindow, QDialog {{ background-color: {t0}; }}
QAbstractItemView, QTextEdit, QPlainTextEdit, QScrollArea {{ background-color: {t1}; border: none; border-radius: {card_r}px; }}
QFrame, QGroupBox {{ background-color: {t2}; border: 1px solid {brd}; border-radius: {card_r}px; padding: {pad}px; }}
QPushButton, QToolButton {{ background-color: {t2}; color: {fg}; border: 1px solid {brd}; border-radius: {btn_r}px; padding: {pv}px {pad}px; }}
QPushButton:hover, QToolButton:hover {{ background-color: {t3}; border-color: {pri}; }}
QPushButton:checked, QPushButton:default {{ background-color: {t3}; color: {pri}; border-color: {pri}; font-weight: bold; }}
QLineEdit, QComboBox, QSpinBox {{ background-color: {t2}; color: {fg}; border: 1px solid {brd}; border-radius: {btn_r}px; padding: {pv}px {pad}px; }}
QLineEdit:focus, QComboBox:focus, QSpinBox:focus {{ border-color: {pri}; }}
QTabBar::tab {{ background: transparent; color: {dim}; padding: 6px 14px; margin: 2px; border-radius: {btn_r}px; }}
QTabBar::tab:selected {{ background-color: {t3}; color: {pri}; font-weight: bold; }}
QMenu {{ background-color: {t2}; border: 1px solid {pri}; border-radius: {pop_r}px; padding: 6px; }}
QMenu::item {{ padding: 5px 14px; border-radius: {btn_r}px; }}
QMenu::item:selected {{ background-color: {t3}; color: {pri}; }}
QScrollBar:vertical {{ background: transparent; width: {sb_w}px; }}
QScrollBar:horizontal {{ background: transparent; height: {sb_w}px; }}
QScrollBar::handle {{ background: {t3}; border-radius: {sb_r}px; min-height: 24px; }}
QScrollBar::handle:hover {{ background: {pri}; }}
QScrollBar::add-line, QScrollBar::sub-line {{ width: 0; height: 0; }}"
    )
}

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let colors = read_kv_file(&format!("{}/.config/waybar/colors.css", home), true);
    let cfg = read_kv_file(&format!("{}/.config/mocha-settings.conf", home), false);
    let gtk_css = build_gtk_css(&colors, &cfg);
    let qt_qss = build_qt_qss(&colors, &cfg);

    let cur = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "gtk-theme"]).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().trim_matches('\'').to_string()).unwrap_or_default();
    let (next, old) = if cur == "GTK-Lizardwaita-A" { ("GTK-Lizardwaita-B", "GTK-Lizardwaita-A") } else { ("GTK-Lizardwaita-A", "GTK-Lizardwaita-B") };

    let dst = format!("{}/.themes/{}", home, next);
    let _ = fs::remove_dir_all(&dst);
    for sub in ["gtk-2.0", "gtk-3.0", "gtk-4.0"] { let _ = fs::create_dir_all(format!("{}/{}", dst, sub)); }

    let idx = format!("[Desktop Entry]\nType=X-GNOME-Metatheme\nName={n}\nComment=GTK-Lizardwaita 4-Tier Tonal Theme\nEncoding=UTF-8\n[X-GNOME-Metatheme]\nGtkTheme={n}\nMetacityTheme={n}\nIconTheme=Papirus-Dark\nCursorTheme=Vimix-cursors\n", n = next);
    let _ = fs::write(format!("{}/index.theme", dst), idx);
    let rc2 = format!("gtk-color-scheme = \"bg_color:{}\\nfg_color:{}\\nbase_color:{}\\ntext_color:{}\\nselected_bg_color:{}\\nselected_fg_color:{}\"\n",
        col(&colors, "surface_container_lowest", "#11111b"), col(&colors, "on_surface", "#cdd6f4"),
        col(&colors, "surface_container_low", "#181825"), col(&colors, "on_surface", "#cdd6f4"),
        col(&colors, "primary", "#cba6f7"), col(&colors, "on_primary", "#11111b"));
    let _ = fs::write(format!("{}/gtk-2.0/gtkrc", dst), rc2);

    for p in [
        format!("{}/gtk-3.0/gtk.css", dst), format!("{}/gtk-4.0/gtk.css", dst), format!("{}/gtk-4.0/gtk-dark.css", dst),
        format!("{}/.config/gtk-3.0/gtk.css", home), format!("{}/.config/gtk-4.0/gtk.css", home), format!("{}/.config/gtk-4.0/gtk-dark.css", home),
    ] { let _ = fs::write(p, &gtk_css); }
    for qp in [format!("{}/.config/qt5ct/qss/graphite-dynamic.qss", home), format!("{}/.config/qt6ct/qss/graphite-dynamic.qss", home)] {
        let _ = fs::write(qp, &qt_qss);
    }

    let link = format!("{}/.themes/GTK-Lizardwaita", home);
    let _ = fs::remove_file(&link); let _ = fs::remove_dir_all(&link);
    #[cfg(unix)] let _ = std::os::unix::fs::symlink(&dst, &link);

    for ini in [format!("{}/.config/gtk-3.0/settings.ini", home), format!("{}/.config/gtk-4.0/settings.ini", home)] {
        if let Ok(t) = fs::read_to_string(&ini) {
            let out: Vec<String> = t.lines().map(|l| if l.starts_with("gtk-theme-name=") { format!("gtk-theme-name={}", next) } else { l.into() }).collect();
            let _ = fs::write(ini, out.join("\n") + "\n");
        }
    }
    let _ = Command::new("gsettings").args(["set", "org.gnome.desktop.interface", "gtk-theme", next]).status();
    let _ = Command::new("gsettings").args(["set", "org.gnome.desktop.interface", "color-scheme", "prefer-dark"]).status();
    let xs = format!("{}/.config/xsettingsd/xsettingsd.conf", home);
    if Path::new(&xs).exists() {
        if let Ok(t) = fs::read_to_string(&xs) {
            let out: Vec<String> = t.lines().map(|l| if l.starts_with("Net/ThemeName ") { format!("Net/ThemeName \"{}\"", next) } else { l.into() }).collect();
            let _ = fs::write(&xs, out.join("\n") + "\n");
            let _ = Command::new("pkill").args(["-HUP", "xsettingsd"]).status();
        }
    }
    let _ = fs::remove_dir_all(format!("{}/.themes/{}", home, old));
}
