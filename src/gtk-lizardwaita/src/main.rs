use std::{collections::HashMap, env, fs, path::Path, process::Command};

fn kv(map: &HashMap<String, String>, k: &str, d: i32) -> i32 {
    map.get(k).and_then(|v| v.trim().parse().ok()).unwrap_or(d)
}

fn read_colors(home: &str) -> HashMap<String, String> {
    let mut c = HashMap::new();
    if let Ok(txt) = fs::read_to_string(format!("{}/.config/waybar/colors.css", home)) {
        for l in txt.lines() {
            let p: Vec<&str> = l.split_whitespace().collect();
            if p.len() >= 3 && p[0] == "@define-color" {
                c.insert(p[1].to_string(), p[2].trim_end_matches(';').to_string());
            }
        }
    }
    c
}

fn col<'a>(c: &'a HashMap<String, String>, k: &str, d: &'a str) -> &'a str {
    c.get(k).map(|s| s.as_str()).unwrap_or(d)
}

fn read_cfg(home: &str) -> HashMap<String, String> {
    let mut m = HashMap::new();
    if let Ok(txt) = fs::read_to_string(format!("{}/.config/mocha-settings.conf", home)) {
        for l in txt.lines() {
            if let Some((k, v)) = l.split_once('=') { m.insert(k.trim().to_string(), v.trim().to_string()); }
        }
    }
    m
}

fn build_css(c: &HashMap<String, String>, cfg: &HashMap<String, String>) -> String {
    let (pri, on_pri) = (col(c, "primary", "#cba6f7"), col(c, "on_primary", "#11111b"));
    let (err, on_err) = (col(c, "error", "#f38ba8"), col(c, "on_error", "#11111b"));
    let (bg0, bg1) = (col(c, "surface_container_lowest", "#11111b"), col(c, "surface_container_low", "#181825"));
    let (bg2, bg3) = (col(c, "surface_container", "#1e1e2e"), col(c, "surface_container_high", "#313244"));
    let (bg4, brd) = (col(c, "surface_container_highest", "#45475a"), col(c, "outline_variant", "#585b70"));
    let (fg, fg_dim) = (col(c, "on_surface", "#cdd6f4"), col(c, "on_surface_variant", "#bac2de"));
    let (win_r, card_r, btn_r) = (kv(cfg, "app_win_r", 10), kv(cfg, "app_card_r", 10), kv(cfg, "app_btn_r", 8));
    let (bw, pad, sb_w, sb_r) = (kv(cfg, "app_bw", 1), kv(cfg, "app_pad", 8), kv(cfg, "app_sb", 6), kv(cfg, "app_sb_r", 3));
    let (pop_r, pop_bw, pv) = (kv(cfg, "pop_r", 12), kv(cfg, "pop_bw", 1), (kv(cfg, "app_pad", 8) / 2).max(3));

    format!(
"@define-color accent_color {pri}; @define-color accent_bg_color {pri}; @define-color accent_fg_color {on_pri};
@define-color destructive_color {err}; @define-color destructive_bg_color {err}; @define-color destructive_fg_color {on_err};
@define-color window_bg_color {bg0}; @define-color window_fg_color {fg};
@define-color view_bg_color {bg1}; @define-color view_fg_color {fg};
@define-color headerbar_bg_color {bg1}; @define-color headerbar_fg_color {fg};
@define-color card_bg_color {bg2}; @define-color card_fg_color {fg};
@define-color popover_bg_color {bg2}; @define-color popover_fg_color {fg};
@define-color sidebar_bg_color {bg0}; @define-color sidebar_fg_color {fg};
@define-color theme_bg_color {bg0}; @define-color theme_fg_color {fg};
@define-color theme_base_color {bg1}; @define-color theme_text_color {fg};
@define-color theme_selected_bg_color {pri}; @define-color theme_selected_fg_color {on_pri};
@define-color borders {brd};

window, .background {{ background-color: {bg0}; color: {fg}; }}
decoration, window.csd {{ border-radius: {win_r}px; border: {bw}px solid {brd}; }}
paned > separator {{ min-width: 1px; min-height: 1px; background-color: {brd}; margin: 0; padding: 0; }}
headerbar, .titlebar, toolbar, .primary-toolbar {{ background-color: {bg1}; background-image: none; color: {fg}; border-bottom: {bw}px solid {brd}; box-shadow: none; min-height: 36px; padding: 4px 8px; }}
headerbar button.titlebutton {{ min-width: 24px; min-height: 24px; padding: 0; margin: 0 2px; border-radius: 999px; background: alpha({fg}, 0.08); border: none; }}
headerbar button.titlebutton:hover {{ background: {pri}; color: {on_pri}; }}
.view, textview, iconview, treeview {{ background-color: {bg1}; color: {fg}; }}
iconview {{ padding: 8px; }}
.view:selected, treeview:selected, iconview:selected, flowboxchild:selected {{ background-color: {pri}; color: {on_pri}; border-radius: {btn_r}px; }}
.sidebar, placessidebar, stacksidebar {{ background-color: {bg0}; color: {fg}; border: none; }}
placessidebar scrolledwindow, placessidebar viewport, placessidebar .frame {{ border: none; box-shadow: none; background: transparent; padding: 0; margin: 0; }}
placessidebar list, stacksidebar list, list.sidebar {{ background: transparent; padding: 6px 4px; margin: 0; }}
placessidebar row, placessidebar row.sidebar-row, stacksidebar row, .sidebar row {{ min-height: 30px; padding: 4px 8px; margin: 2px 0; border-radius: {btn_r}px; }}
placessidebar row image, .sidebar row image {{ margin-right: 8px; }}
placessidebar row:hover, stacksidebar row:hover, .sidebar row:hover {{ background-color: alpha({fg}, 0.07); }}
placessidebar row:selected, stacksidebar row:selected, .sidebar row:selected {{ background-color: alpha({pri}, 0.22); color: {pri}; font-weight: 600; }}
frame > border, .frame, scrolledwindow.frame {{ border-radius: {card_r}px; border: {bw}px solid {brd}; }}
button {{ background-color: {bg3}; background-image: none; color: {fg}; border: {bw}px solid {brd}; border-radius: {btn_r}px; padding: {pv}px {pad}px; margin: 1px; min-height: 26px; box-shadow: none; }}
button.image-button, button.flat, headerbar button:not(.suggested-action):not(.destructive-action), toolbar button, spinbutton button, treeview header button {{ padding: 4px 7px; min-height: 26px; min-width: 26px; margin: 0 2px; }}
button.flat {{ background-color: transparent; border-color: transparent; }}
button:hover, button.flat:hover {{ background-color: {bg4}; border-color: {pri}; }}
button:checked, button.suggested-action {{ background-color: {pri}; color: {on_pri}; border-color: {pri}; font-weight: 600; }}
.path-bar {{ margin-left: 8px; }}
.path-bar button {{ padding: 4px 10px; margin: 0 2px; border-radius: {btn_r}px; background-color: alpha({fg}, 0.06); border: {bw}px solid transparent; }}
.path-bar button:checked, .path-bar button.current-dir {{ background-color: alpha({pri}, 0.22); color: {pri}; border-color: alpha({pri}, 0.45); font-weight: 600; }}
entry, spinbutton, searchbar > revealer > box {{ background-color: {bg2}; color: {fg}; border: {bw}px solid {brd}; border-radius: {btn_r}px; padding: {pv}px {pad}px; min-height: 28px; box-shadow: none; }}
entry:focus {{ border-color: {pri}; }}
combobox button.combo, dropdown > button {{ background-color: {bg3}; color: {fg}; border: {bw}px solid {brd}; border-radius: {btn_r}px; padding: {pv}px {pad}px; min-height: 28px; }}
combobox button.combo:hover, dropdown > button:hover {{ border-color: {pri}; background-color: {bg4}; }}
switch {{ background-color: {bg4}; border: {bw}px solid {brd}; border-radius: 999px; min-width: 40px; min-height: 22px; }}
switch:checked {{ background-color: {pri}; border-color: {pri}; }}
switch slider {{ background-color: {fg}; border-radius: 999px; min-width: 16px; min-height: 16px; margin: 2px; }}
switch:checked slider {{ background-color: {on_pri}; }}
check, radio {{ background-color: {bg2}; border: 1.5px solid {brd}; min-width: 16px; min-height: 16px; }}
check {{ border-radius: 4px; }} radio {{ border-radius: 999px; }}
check:checked, radio:checked {{ background-color: {pri}; border-color: {pri}; color: {on_pri}; }}
check:checked {{ -gtk-icon-source: -gtk-icontheme(\"object-select-symbolic\"); }}
radio:checked {{ -gtk-icon-source: -gtk-icontheme(\"bullet-symbolic\"); }}
dialog > box, messagedialog > box {{ padding: 12px; }}
flowboxchild {{ padding: 6px; margin: 3px; border-radius: {btn_r}px; }}
notebook > header {{ background-color: {bg1}; border-bottom: {bw}px solid {brd}; padding: 6px 10px; }}
notebook > header tab {{ padding: 6px 14px; border-radius: {btn_r}px; margin: 0 4px; color: {fg_dim}; }}
notebook > header tab:checked {{ background-color: {pri}; color: {on_pri}; font-weight: 600; }}
notebook > stack {{ padding: 10px; }}
menu, .menu, .context-menu, popover, popover.background, tooltip, tooltip.background {{ background-color: {bg2}; background-image: none; color: {fg}; border: {pop_bw}px solid {brd}; border-radius: {pop_r}px; padding: 4px; box-shadow: 0 8px 24px rgba(0,0,0,0.45); }}
popover listview, popover list {{ background: transparent; }}
menuitem, modelbutton, popover listview > row, popover list > row {{ border-radius: {btn_r}px; padding: 4px 12px; margin: 1px 0; min-height: 22px; }}
menuitem:hover, modelbutton:hover, popover listview > row:hover, popover list > row:hover, popover listview > row:selected {{ background-color: alpha({pri}, 0.22); color: {pri}; }}
statusbar {{ background-color: {bg1}; border-top: {bw}px solid {brd}; padding: 6px 14px; min-height: 28px; color: {fg_dim}; }}
statusbar frame, statusbar frame > border {{ border: none; box-shadow: none; padding: 0; margin: 0; }}
statusbar label {{ padding: 0 4px; }}
statusbar separator {{ margin: 2px 10px; background-color: {brd}; min-width: 1px; }}
scrollbar slider {{ background-color: alpha({fg}, 0.25); border-radius: {sb_r}px; min-width: {sb_w}px; min-height: {sb_w}px; }}
scrollbar slider:hover {{ background-color: {pri}; }}
XfdesktopWindow, XfdesktopWindow > *, .xfdesktop-icon-view, NemoDesktopWindow, .nemo-desktop .view {{ background-color: transparent; background-image: none; }}"
    )
}

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let colors = read_colors(&home);
    let cfg = read_cfg(&home);
    let css = build_css(&colors, &cfg);

    let cur = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "gtk-theme"]).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().trim_matches('\'').to_string()).unwrap_or_default();
    let (next, old) = if cur == "GTK-Lizardwaita-A" { ("GTK-Lizardwaita-B", "GTK-Lizardwaita-A") } else { ("GTK-Lizardwaita-A", "GTK-Lizardwaita-B") };

    let dst = format!("{}/.themes/{}", home, next);
    let _ = fs::remove_dir_all(&dst);
    let _ = fs::create_dir_all(format!("{}/gtk-2.0", dst));
    let _ = fs::create_dir_all(format!("{}/gtk-3.0", dst));
    let _ = fs::create_dir_all(format!("{}/gtk-4.0", dst));

    let idx = format!("[Desktop Entry]\nType=X-GNOME-Metatheme\nName={n}\nComment=GTK-Lizardwaita Native Rust Matugen Theme\nEncoding=UTF-8\n[X-GNOME-Metatheme]\nGtkTheme={n}\nMetacityTheme={n}\nIconTheme=Papirus-Dark\nCursorTheme=Vimix-cursors\n", n = next);
    let _ = fs::write(format!("{}/index.theme", dst), idx);
    let rc2 = format!("gtk-color-scheme = \"bg_color:{}\\nfg_color:{}\\nbase_color:{}\\ntext_color:{}\\nselected_bg_color:{}\\nselected_fg_color:{}\"\n",
        col(&colors, "surface_container_lowest", "#11111b"), col(&colors, "on_surface", "#cdd6f4"),
        col(&colors, "surface_container_low", "#181825"), col(&colors, "on_surface", "#cdd6f4"),
        col(&colors, "primary", "#cba6f7"), col(&colors, "on_primary", "#11111b"));
    let _ = fs::write(format!("{}/gtk-2.0/gtkrc", dst), rc2);

    for p in [
        format!("{}/gtk-3.0/gtk.css", dst), format!("{}/gtk-4.0/gtk.css", dst), format!("{}/gtk-4.0/gtk-dark.css", dst),
        format!("{}/.config/gtk-3.0/gtk.css", home), format!("{}/.config/gtk-4.0/gtk.css", home), format!("{}/.config/gtk-4.0/gtk-dark.css", home),
    ] { let _ = fs::write(p, &css); }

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
