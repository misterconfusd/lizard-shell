use crate::theme::{get_kv, read_matugen};
use gtk4::{cairo::{FontSlant, FontWeight}, glib, prelude::*, Box as GtkBox, Button, DrawingArea, Entry, FlowBox, Image, Label, Orientation, ScrolledWindow, SelectionMode, TextView};
use std::{cell::{Cell, RefCell}, env, f64::consts::PI, fs, process::Command, rc::Rc};

pub fn build_cal_and_greet(cal_box: &GtkBox, gr_box: &GtkBox) -> Rc<dyn Fn()> {
    let nav_row = GtkBox::new(Orientation::Horizontal, 4);
    let btn_prev = Button::with_label("‹"); btn_prev.add_css_class("nw-pill-btn");
    let mo_lbl = Label::new(Some("DECEMBER 2026")); mo_lbl.add_css_class("nw-hdr"); mo_lbl.set_hexpand(true);
    let btn_today = Button::with_label("•"); btn_today.add_css_class("nw-pill-btn");
    let btn_next = Button::with_label("›"); btn_next.add_css_class("nw-pill-btn");
    nav_row.append(&btn_prev); nav_row.append(&mo_lbl); nav_row.append(&btn_today); nav_row.append(&btn_next);
    cal_box.append(&nav_row);

    let month_offset = Rc::new(Cell::new(0i32));
    let ev_path = format!("{}/.config/niri/calendar_events.txt", env::var("HOME").unwrap_or_default());

    let area = DrawingArea::new();
    area.set_content_width(244);
    area.set_content_height(152);
    {
        let (mo_off, ep) = (month_offset.clone(), ev_path.clone());
        area.set_draw_func(move |_, cr, w, _| {
            let pal = read_matugen();
            let (fg, acc, sec, bg) = (pal.fg_rgb, pal.acc_rgb, pal.sec_rgb, pal.bg_rgb);
            let now = glib::DateTime::now_local().ok();
            let (cur_y, cur_m, today) = now.as_ref()
                .map(|d| (d.year(), d.month(), d.day_of_month()))
                .unwrap_or((2026, 12, 19));

            let total_m = (cur_y * 12 + (cur_m - 1)) + mo_off.get();
            let y = total_m.div_euclid(12);
            let m = total_m.rem_euclid(12) + 1;
            let days_mo = match m {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                4 | 6 | 9 | 11 => 30,
                _ => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 },
            };
            let first_dow = glib::DateTime::from_local(y, m, 1, 12, 0, 0.0)
                .map(|d| d.day_of_week() - 1).unwrap_or(0);

            let col_w = w as f64 / 7.0;
            cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Bold);
            cr.set_font_size(9.5);
            for (ci, d) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
                if ci >= 5 { cr.set_source_rgba(acc.0, acc.1, acc.2, 0.90); }
                else { cr.set_source_rgba(sec.0, sec.1, sec.2, 0.85); }
                cr.move_to(ci as f64 * col_w + col_w * 0.34, 14.0);
                let _ = cr.show_text(d);
            }

            let ev_raw = fs::read_to_string(&ep).unwrap_or_default();
            cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Normal);
            for day in 1..=days_mo {
                let slot = first_dow + day - 1;
                let col = slot % 7;
                let row = slot / 7;
                let cx = col as f64 * col_w + col_w * 0.5;
                let cy = 35.0 + row as f64 * 22.0;
                let is_today = mo_off.get() == 0 && day == today;
                let has_ev = ev_raw.lines().any(|l| l.starts_with(&format!("{:02}|", day)));

                if is_today {
                    cr.set_source_rgba(acc.0, acc.1, acc.2, 0.95);
                    cr.new_sub_path();
                    cr.arc(cx, cy - 3.5, 10.0, 0.0, 2.0 * PI);
                    let _ = cr.fill();
                    cr.set_source_rgba(bg.0, bg.1, bg.2, 1.0);
                    cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Bold);
                } else {
                    if col >= 5 { cr.set_source_rgba(sec.0, sec.1, sec.2, 0.92); }
                    else { cr.set_source_rgba(fg.0, fg.1, fg.2, 0.92); }
                    cr.select_font_face("JetBrainsMono Nerd Font", FontSlant::Normal, FontWeight::Normal);
                }
                cr.set_font_size(9.8);
                let dx = if day < 10 { -3.2 } else { -6.4 };
                cr.move_to(cx + dx, cy);
                let _ = cr.show_text(&day.to_string());

                if has_ev && !is_today {
                    cr.set_source_rgba(acc.0, acc.1, acc.2, 0.95);
                    cr.new_sub_path();
                    cr.arc(cx, cy + 5.0, 1.8, 0.0, 2.0 * PI);
                    let _ = cr.fill();
                }
            }
        });
    }
    cal_box.append(&area);

    let ev_lbl = Label::new(None);
    ev_lbl.add_css_class("nw-app-lbl"); ev_lbl.set_xalign(0.0);
    cal_box.append(&ev_lbl);

    let sync_cal_hdr = {
        let (mo_off, ml, ac) = (month_offset.clone(), mo_lbl.clone(), area.clone());
        Rc::new(move || {
            let now = glib::DateTime::now_local().ok();
            let (cur_y, cur_m) = now.as_ref().map(|d| (d.year(), d.month())).unwrap_or((2026, 12));
            let total_m = (cur_y * 12 + (cur_m - 1)) + mo_off.get();
            let y = total_m.div_euclid(12);
            let m = total_m.rem_euclid(12) + 1;
            let m_name = ["JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE", "JULY", "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER"][(m - 1) as usize];
            ml.set_text(&format!("{} {}", m_name, y));
            ac.queue_draw();
        })
    };
    sync_cal_hdr();
    { let (mo, sc) = (month_offset.clone(), sync_cal_hdr.clone()); btn_prev.connect_clicked(move |_| { mo.set(mo.get() - 1); sc(); }); }
    { let (mo, sc) = (month_offset.clone(), sync_cal_hdr.clone()); btn_next.connect_clicked(move |_| { mo.set(mo.get() + 1); sc(); }); }
    { let (mo, sc) = (month_offset.clone(), sync_cal_hdr.clone()); btn_today.connect_clicked(move |_| { mo.set(0); sc(); }); }

    let gr_lbl = Label::new(Some("GOOD MORNING!"));
    gr_lbl.add_css_class("nw-hdr"); gr_lbl.set_xalign(0.0);
    let tag_lbl = Label::new(Some("COLOMBO • SRI LANKA"));
    tag_lbl.add_css_class("nw-app-lbl"); tag_lbl.set_xalign(0.0);
    gr_box.append(&gr_lbl); gr_box.append(&tag_lbl);

    Rc::new(move || {
        sync_cal_hdr();
        ev_lbl.set_visible(get_kv("cal_show_events", "1") != "0");
        if let Some(first) = fs::read_to_string(&ev_path).unwrap_or_default().lines().find(|l| !l.trim().is_empty()) {
            ev_lbl.set_text(&format!("★ {}", first.chars().take(28).collect::<String>()));
        } else {
            ev_lbl.set_visible(false);
        }
        let cg = get_kv("greet_text", "");
        if !cg.trim().is_empty() { gr_lbl.set_text(&cg); }
        else {
            let h = glib::DateTime::now_local().map(|d| d.hour()).unwrap_or(12);
            gr_lbl.set_text(if h < 12 { "GOOD MORNING!" } else if h < 18 { "GOOD AFTERNOON!" } else { "GOOD EVENING!" });
        }
        tag_lbl.set_text(&get_kv("clock_tag", "COLOMBO • SRI LANKA"));
    })
}

pub fn build_apps_widget(box_in: &GtkBox) {
    let flow = FlowBox::new();
    flow.set_max_children_per_line(3); flow.set_min_children_per_line(3);
    flow.set_selection_mode(SelectionMode::None);
    flow.set_row_spacing(6); flow.set_column_spacing(6);

    let cfg = format!("{}/.config/niri/widget_apps.txt", env::var("HOME").unwrap_or_default());
    if !std::path::Path::new(&cfg).exists() {
        let _ = fs::write(&cfg, "Term|utilities-terminal|foot\nBrave|brave-browser|brave\nFiles|system-file-manager|thunar\nSettings|preferences-system|mocha-settings\nBtop|utilities-system-monitor|foot -e btop\nCode|visual-studio-code|code\nAudio|multimedia-volume-control|pavucontrol\nWi-Fi|network-wireless|control-center\nShots|applets-screenshooter|niri-shot\n");
    }
    for line in fs::read_to_string(&cfg).unwrap_or_default().lines().take(9) {
        let p: Vec<&str> = line.split('|').collect();
        if p.len() < 3 { continue; }
        let (name, icon_n, cmd) = (p[0].trim(), p[1].trim(), p[2].trim().to_string());
        let btn = Button::new(); btn.add_css_class("nw-app-tile"); btn.set_size_request(54, 54);
        let bx = GtkBox::new(Orientation::Vertical, 2);
        bx.set_halign(gtk4::Align::Center); bx.set_valign(gtk4::Align::Center);
        let img = Image::from_icon_name(icon_n); img.set_pixel_size(22);
        let lbl = Label::new(Some(name)); lbl.add_css_class("nw-app-lbl");
        bx.append(&img); bx.append(&lbl); btn.set_child(Some(&bx));
        btn.connect_clicked(move |_| { let _ = Command::new("sh").args(["-c", &format!("setsid -f {} >/dev/null 2>&1", cmd)]).spawn(); });
        flow.insert(&btn, -1);
    }
    box_in.append(&flow);
}

pub fn build_note_widget(box_in: &GtkBox) {
    let dir = format!("{}/.config/niri", env::var("HOME").unwrap_or_default());
    let _ = fs::create_dir_all(&dir);
    let note_p = format!("{}/scratchpad.txt", dir);
    let tv = TextView::new();
    tv.add_css_class("nw-note"); tv.set_wrap_mode(gtk4::WrapMode::WordChar);
    tv.buffer().set_text(&fs::read_to_string(&note_p).unwrap_or_default());
    let sc = ScrolledWindow::new(); sc.set_min_content_height(105); sc.set_min_content_width(240); sc.set_child(Some(&tv));
    box_in.append(&sc);

    let btn = Button::with_label("Save Snapshot"); btn.add_css_class("nw-pill-btn");
    let (tvc, np) = (tv.clone(), note_p);
    btn.connect_clicked(move |_| {
        let b = tvc.buffer();
        let txt = b.text(&b.start_iter(), &b.end_iter(), false).to_string();
        let _ = fs::write(&np, &txt);
    });
    box_in.append(&btn);
}

pub fn build_contacts_and_calc(ct_box: &GtkBox, calc_box: &GtkBox) {
    let cp = format!("{}/.config/niri/widget_contacts.txt", env::var("HOME").unwrap_or_default());
    let list_b = GtkBox::new(Orientation::Vertical, 4);
    let empty_lbl = Label::new(Some("No contacts saved yet"));
    empty_lbl.add_css_class("nw-app-lbl"); empty_lbl.set_xalign(0.0);

let render_contacts = {
let (lb, el, path) = (list_b.clone(), empty_lbl.clone(), cp.clone());
Rc::new(move || {
while let Some(c) = lb.first_child() { lb.remove(&c); }
let raw = fs::read_to_string(&path).unwrap_or_default();
let entries: Vec<(String, String)> = raw.lines()
.filter_map(|l| l.split_once('|').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())))
.filter(|(a, b)| !a.is_empty() && !b.is_empty())
.take(5).collect();
if entries.is_empty() {
lb.append(&el);
return;
}
for (n, v) in entries {
let r = GtkBox::new(Orientation::Horizontal, 4);
let b = Button::with_label(&format!("{}: {}", n, v));
b.add_css_class("nw-mitem"); b.set_hexpand(true);
let val = v.clone();
b.connect_clicked(move |_| { let _ = Command::new("wl-copy").arg(&val).spawn(); });
let del = Button::with_label("×");
del.add_css_class("nw-pill-btn");
let (p2, lbc, del_c, line_key) = (path.clone(), lb.clone(), del.clone(), format!("{}|{}", n, v));
del.connect_clicked(move |_| {
let kept: Vec<String> = fs::read_to_string(&p2).unwrap_or_default().lines()
.filter(|l| l.trim() != line_key).map(|s| s.to_string()).collect();
let _ = fs::write(&p2, if kept.is_empty() { String::new() } else { kept.join("\n") + "\n" });
if let Some(parent) = del_c.parent() { lbc.remove(&parent); }
});
r.append(&b); r.append(&del);
lb.append(&r);
}
})
};
render_contacts();
ct_box.append(&list_b);
let row = GtkBox::new(Orientation::Horizontal, 4);
let ent = Entry::new(); ent.set_placeholder_text(Some("Name | Phone or Email")); ent.set_hexpand(true);
let add_b = Button::with_label("+"); add_b.add_css_class("nw-pill-btn");
{
let (ec, rc, path) = (ent.clone(), render_contacts.clone(), cp);
add_b.connect_clicked(move |_| {
let t = ec.text().trim().to_string();
if let Some((n, v)) = t.split_once('|') {
if !n.trim().is_empty() && !v.trim().is_empty() {
let mut cur = fs::read_to_string(&path).unwrap_or_default();
cur.push_str(&format!("{}|{}\n", n.trim(), v.trim()));
let _ = fs::write(&path, cur);
ec.set_text("");
rc();
}
}
});
}
row.append(&ent); row.append(&add_b);
ct_box.append(&row);
let disp = Label::new(Some("0")); disp.add_css_class("nw-calc-disp"); disp.set_xalign(1.0);
calc_box.append(&disp);
let acc = Rc::new(Cell::new(0.0f64));
let cur = Rc::new(RefCell::new(String::new()));
let op = Rc::new(Cell::new('\0'));
for r in [["7", "8", "9", "/"], ["4", "5", "6", ""], ["1", "2", "3", "-"], ["C", "0", "=", "+"]] {
let hb = GtkBox::new(Orientation::Horizontal, 4);
for key in r {
let btn = Button::with_label(key); btn.add_css_class("nw-calc-btn"); btn.set_hexpand(true);
let (d, a, c, o) = (disp.clone(), acc.clone(), cur.clone(), op.clone());
let k = key.to_string();
btn.connect_clicked(move |_| {
match k.as_str() {
"C" => { a.set(0.0); c.borrow_mut().clear(); o.set('\0'); d.set_text("0"); }
"+" | "-" | "" | "/" => {
if let Ok(v) = c.borrow().parse::<f64>() { a.set(v); }
c.borrow_mut().clear(); o.set(k.chars().next().unwrap());
}
"=" => {
let rhs = c.borrow().parse::<f64>().unwrap_or(0.0);
let res = match o.get() { '+' => a.get() + rhs, '-' => a.get() - rhs, '*' => a.get() * rhs, '/' if rhs != 0.0 => a.get() / rhs, _ => rhs };
a.set(res); *c.borrow_mut() = format!("{}", (res * 10000.0).round() / 10000.0);
o.set('\0'); d.set_text(&c.borrow());
}
_ => { c.borrow_mut().push_str(&k); d.set_text(&c.borrow()); }
}
});
hb.append(&btn);
}
calc_box.append(&hb);
}
}
