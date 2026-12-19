mod css_widgets;
mod css_containers;

use std::{collections::HashMap, env, fs, path::Path, process::Command};

pub fn kv(m: &HashMap<String, String>, k: &str, d: i32) -> i32 {
    m.get(k).and_then(|v| v.trim().parse().ok()).unwrap_or(d)
}
pub fn col<'a>(c: &'a HashMap<String, String>, k: &str, d: &'a str) -> &'a str {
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
mod css_qt;

fn build_gtk_full(c: &HashMap<String, String>, cfg: &HashMap<String, String>, gtk4: bool) -> String {
    let (pri, on_pri) = (col(c, "primary", "#cba6f7"), col(c, "on_primary", "#11111b"));
    let (err, on_err) = (col(c, "error", "#f38ba8"), col(c, "on_error", "#11111b"));
    let (t0, t1, t2) = (col(c, "surface_container_lowest", "#11111b"), col(c, "surface_container_low", "#181825"), col(c, "surface_container", "#1e1e2e"));
    let (brd, fg) = (col(c, "outline_variant", "#585b70"), col(c, "on_surface", "#cdd6f4"));
    let imp = if gtk4 { "" } else { "@import url(\"resource:///org/gtk/libgtk/theme/Adwaita/gtk-contained-dark.css\");\n" };
    format!(
"{imp}@define-color accent_color {pri}; @define-color accent_bg_color {pri}; @define-color accent_fg_color {on_pri};
@define-color destructive_color {err}; @define-color destructive_bg_color {err}; @define-color destructive_fg_color {on_err};
@define-color window_bg_color {t0}; @define-color window_fg_color {fg}; @define-color view_bg_color {t1}; @define-color view_fg_color {fg};
@define-color headerbar_bg_color {t0}; @define-color headerbar_fg_color {fg}; @define-color card_bg_color {t2}; @define-color card_fg_color {fg};
@define-color popover_bg_color {t2}; @define-color popover_fg_color {fg}; @define-color dialog_bg_color {t2}; @define-color dialog_fg_color {fg};
@define-color sidebar_bg_color {t0}; @define-color sidebar_fg_color {fg}; @define-color borders alpha({brd}, 0.42);
@define-color theme_bg_color {t0}; @define-color theme_fg_color {fg}; @define-color theme_base_color {t1}; @define-color theme_text_color {fg};
@define-color theme_selected_bg_color alpha({pri}, 0.16); @define-color theme_selected_fg_color {pri};\n{}\n{}",
        css_containers::render(c, cfg), css_widgets::render(c, cfg)
    )
}

fn load_m3_palette(home: &str) -> HashMap<String, String> {
    let mut m = read_kv_file(&format!("{}/.cache/matugen/lizardwaita-m3.conf", home), false);
    if m.is_empty() {
        let w = read_kv_file(&format!("{}/.config/waybar/colors.css", home), true);
        let map = [("primary","mauve"),("secondary","pink"),("tertiary","teal"),("error","red"),
                   ("surface_container_lowest","base"),("surface_container_low","base"),
                   ("surface_container","surface"),("surface_container_high","surface-hi"),
                   ("surface_container_highest","surface-hi"),("on_surface","text"),
                   ("on_surface_variant","subtext"),("outline","dim"),("outline_variant","border")];
        for (dst_k, src_k) in map { if let Some(v) = w.get(src_k) { m.insert(dst_k.into(), v.clone()); } }
    }
    m
}

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let colors = load_m3_palette(&home);
    let cfg = read_kv_file(&format!("{}/.config/mocha-settings.conf", home), false);
    let (g3, g4, qss) = (build_gtk_full(&colors, &cfg, false), build_gtk_full(&colors, &cfg, true), css_qt::render(&colors, &cfg));

    let cur = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "gtk-theme"]).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().trim_matches('\'').to_string()).unwrap_or_default();
    let (next, old) = if cur == "GTK-Lizardwaita-A" { ("GTK-Lizardwaita-B", "GTK-Lizardwaita-A") } else { ("GTK-Lizardwaita-A", "GTK-Lizardwaita-B") };
    let dst = format!("{}/.themes/{}", home, next);
    let _ = fs::remove_dir_all(&dst);
    for sub in ["gtk-2.0", "gtk-3.0", "gtk-4.0"] { let _ = fs::create_dir_all(format!("{}/{}", dst, sub)); }
    let _ = fs::write(format!("{}/index.theme", dst), format!("[Desktop Entry]\nType=X-GNOME-Metatheme\nName={n}\nEncoding=UTF-8\n[X-GNOME-Metatheme]\nGtkTheme={n}\nMetacityTheme={n}\nIconTheme=Papirus-Dark\nCursorTheme=Vimix-cursors\n", n = next));
    let _ = fs::write(format!("{}/gtk-2.0/gtkrc", dst), format!("gtk-color-scheme = \"bg_color:{}\\nfg_color:{}\\nbase_color:{}\\ntext_color:{}\\nselected_bg_color:{}\\nselected_fg_color:{}\"\n", col(&colors, "surface_container_lowest", "#11111b"), col(&colors, "on_surface", "#cdd6f4"), col(&colors, "surface_container_low", "#181825"), col(&colors, "on_surface", "#cdd6f4"), col(&colors, "primary", "#cba6f7"), col(&colors, "on_primary", "#11111b")));

    for p in [format!("{}/gtk-3.0/gtk.css", dst), format!("{}/.config/gtk-3.0/gtk.css", home)] { let _ = fs::write(p, &g3); }
    for p in [format!("{}/gtk-4.0/gtk.css", dst), format!("{}/gtk-4.0/gtk-dark.css", dst), format!("{}/.config/gtk-4.0/gtk.css", home), format!("{}/.config/gtk-4.0/gtk-dark.css", home)] { let _ = fs::write(p, &g4); }
    for p in [format!("{}/.config/qt5ct/qss/graphite-dynamic.qss", home), format!("{}/.config/qt6ct/qss/graphite-dynamic.qss", home)] { let _ = fs::write(p, &qss); }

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
