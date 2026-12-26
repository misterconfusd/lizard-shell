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
        let _ = fs::write(&cfg, "Term|utilities-terminal|foot\nBrave|brave-browser|brave\nFiles|system-file-manager|thunar\nSettings|preferences-system|lizard-settings\nBtop|utilities-system-monitor|foot -e btop\nCode|visual-studio-code|code\nAudio|multimedia-volume-control|pavucontrol\nWi-Fi|network-wireless|lizard-cc\nShots|applets-screenshooter|lizard-shot\n");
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

    let note_frame = GtkBox::new(Orientation::Vertical, 4);
    note_frame.add_css_class("nw-note-box");
    note_frame.set_hexpand(true);
    note_frame.set_halign(gtk4::Align::Fill);

    let tv = TextView::new();
    tv.add_css_class("nw-note");
    tv.set_wrap_mode(gtk4::WrapMode::WordChar);
    tv.set_left_margin(8);
    tv.set_right_margin(8);
    tv.set_top_margin(6);
    tv.set_bottom_margin(6);
    tv.set_hexpand(true);
    tv.set_vexpand(true);

    // Override GtkTextView's internal Adwaita background directly on the widget
    let tv_prov = gtk4::CssProvider::new();
    tv_prov.load_from_data(
        "textview.nw-note, textview.nw-note:focus, textview.nw-note > text, textview.nw-note text, .nw-note-sc, .nw-note-sc > viewport { background: rgba(18, 22, 34, 0.35); background-color: rgba(18, 22, 34, 0.35); background-image: none; color: #f0f0f2; border: none; box-shadow: none; }"
    );
    #[allow(deprecated)]
    tv.style_context().add_provider(&tv_prov, gtk4::STYLE_PROVIDER_PRIORITY_USER + 100);

    let initial_txt = fs::read_to_string(&note_p).unwrap_or_default();
    tv.buffer().set_text(&initial_txt);

    let sc = ScrolledWindow::new();
    sc.add_css_class("nw-note-sc");
    sc.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
    sc.set_min_content_height(92);
    sc.set_hexpand(true);
    sc.set_child(Some(&tv));
    note_frame.append(&sc);
    box_in.append(&note_frame);

    let foot = GtkBox::new(Orientation::Horizontal, 6);
    foot.set_hexpand(true);
    foot.set_halign(gtk4::Align::Fill);

    let count_lbl = Label::new(Some(&format!("{} chars", initial_txt.chars().count())));
    count_lbl.add_css_class("nw-app-lbl");
    count_lbl.set_xalign(0.0);
    count_lbl.set_hexpand(true);

    let clr_btn = Button::with_label("Clear");
    clr_btn.add_css_class("nw-pill-btn");

    let save_btn = Button::with_label("Save");
    save_btn.add_css_class("nw-pomo-primary");

    let cl_buf = count_lbl.clone();
    tv.buffer().connect_changed(move |b| {
        cl_buf.set_text(&format!("{} chars", b.char_count()));
    });

    {
        let (tvc, np) = (tv.clone(), note_p.clone());
        clr_btn.connect_clicked(move |_| {
            tvc.buffer().set_text("");
            let _ = fs::write(&np, "");
        });
    }

    {
        let (tvc, np, sb) = (tv.clone(), note_p, save_btn.clone());
        save_btn.connect_clicked(move |_| {
            let b = tvc.buffer();
            let txt = b.text(&b.start_iter(), &b.end_iter(), false).to_string();
            let _ = fs::write(&np, &txt);
            sb.set_label("Saved ✓");
            let sb_r = sb.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(1400), move || {
                sb_r.set_label("Save");
            });
        });
    }

    foot.append(&count_lbl);
    foot.append(&clr_btn);
    foot.append(&save_btn);
    box_in.append(&foot);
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
    calc_box.set_spacing(4);
    let disp_card = GtkBox::new(Orientation::Vertical, 1);
    disp_card.add_css_class("nw-calc-disp");
    disp_card.set_hexpand(true);
    disp_card.set_halign(gtk4::Align::Fill);

    let expr_lbl = Label::new(Some(" "));
    expr_lbl.add_css_class("nw-calc-expr");
    expr_lbl.set_xalign(1.0);
    expr_lbl.set_hexpand(true);

        calc_box.set_spacing(4);
    let disp_card = GtkBox::new(Orientation::Vertical, 1);
    disp_card.add_css_class("nw-calc-disp");
    disp_card.set_hexpand(true);
    disp_card.set_halign(gtk4::Align::Fill);

    let expr_lbl = Label::new(Some(" "));
    expr_lbl.add_css_class("nw-calc-expr");
    expr_lbl.set_xalign(1.0);
    expr_lbl.set_hexpand(true);

    let disp = Label::new(Some("0"));
    disp.add_css_class("nw-calc-val");
    disp.set_xalign(1.0);
    disp.set_hexpand(true);
    disp.set_ellipsize(gtk4::pango::EllipsizeMode::Start);

    disp_card.append(&expr_lbl);
    disp_card.append(&disp);
    calc_box.append(&disp_card);

    let grid = gtk4::Grid::new();
    grid.set_row_spacing(4);
    grid.set_column_spacing(4);
    grid.set_column_homogeneous(true);
    grid.set_row_homogeneous(true);
    grid.set_hexpand(true);
    grid.set_halign(gtk4::Align::Fill);

    let acc = Rc::new(Cell::new(0.0f64));
    let cur = Rc::new(RefCell::new(String::new()));
    let op = Rc::new(Cell::new(' '));
    let just_eq = Rc::new(Cell::new(false));

    let fmt_num = |v: f64| -> String {
        if !v.is_finite() { return "Error".into(); }
        let r = (v * 1_000_000.0).round() / 1_000_000.0;
        if r.fract().abs() < 1e-9 && r.abs() < 1e14 {
            format!("{}", r as i64)
        } else {
            format!("{}", r)
        }
    };

    let keys: [(&str, i32, i32, i32, &str); 19] = [
        ("AC", 0, 0, 1, "nw-calc-fn"), ("⌫", 1, 0, 1, "nw-calc-fn"), ("%", 2, 0, 1, "nw-calc-fn"), ("÷", 3, 0, 1, "nw-calc-op"),
        ("7",  0, 1, 1, "nw-calc-num"), ("8", 1, 1, 1, "nw-calc-num"), ("9", 2, 1, 1, "nw-calc-num"), ("×", 3, 1, 1, "nw-calc-op"),
        ("4",  0, 2, 1, "nw-calc-num"), ("5", 1, 2, 1, "nw-calc-num"), ("6", 2, 2, 1, "nw-calc-num"), ("−", 3, 2, 1, "nw-calc-op"),
        ("1",  0, 3, 1, "nw-calc-num"), ("2", 1, 3, 1, "nw-calc-num"), ("3", 2, 3, 1, "nw-calc-num"), ("+", 3, 3, 1, "nw-calc-op"),
        ("0",  0, 4, 2, "nw-calc-num"), (".", 2, 4, 1, "nw-calc-num"), ("=", 3, 4, 1, "nw-calc-eq"),
    ];

    for (label, col, row_idx, span, cls) in keys {
        let btn = Button::with_label(label);
        btn.add_css_class("nw-calc-btn");
        btn.add_css_class(cls);
        btn.set_hexpand(true);
        let (d, ex, a, c, o, je) = (disp.clone(), expr_lbl.clone(), acc.clone(), cur.clone(), op.clone(), just_eq.clone());
        let k = label.to_string();
        btn.connect_clicked(move |_| {
            let eval_pair = |lhs: f64, rhs: f64, oper: char| -> f64 {
                match oper {
                    '+' => lhs + rhs,
                    '−' => lhs - rhs,
                    '×' => lhs * rhs,
                    '÷' => if rhs.abs() > 1e-12 { lhs / rhs } else { f64::NAN },
                    _ => rhs,
                }
            };
            match k.as_str() {
                "AC" => {
                    a.set(0.0); c.borrow_mut().clear(); o.set(' '); je.set(false);
                    d.set_text("0"); ex.set_text(" ");
                }
                "⌫" => {
                    if je.get() { je.set(false); }
                    let mut s = c.borrow_mut();
                    s.pop();
                    d.set_text(if s.is_empty() { "0" } else { s.as_str() });
                }
                "%" => {
                    let v = c.borrow().parse::<f64>().unwrap_or(a.get()) / 100.0;
                    let fs = fmt_num(v);
                    *c.borrow_mut() = fs.clone();
                    d.set_text(&fs);
                }
                "+" | "−" | "×" | "÷" => {
                    let oper = k.chars().next().unwrap();
                    if !c.borrow().is_empty() {
                        let rhs = c.borrow().parse::<f64>().unwrap_or(0.0);
                        let res = if o.get() != ' ' && !je.get() { eval_pair(a.get(), rhs, o.get()) } else { rhs };
                        a.set(res);
                        d.set_text(&fmt_num(res));
                    }
                    c.borrow_mut().clear();
                    o.set(oper);
                    je.set(false);
                    ex.set_text(&format!("{} {}", fmt_num(a.get()), oper));
                }
                "=" => {
                    if o.get() != ' ' {
                        let rhs = c.borrow().parse::<f64>().unwrap_or(a.get());
                        let res = eval_pair(a.get(), rhs, o.get());
                        ex.set_text(&format!("{} {} {} =", fmt_num(a.get()), o.get(), fmt_num(rhs)));
                        let fs = fmt_num(res);
                        a.set(res);
                        *c.borrow_mut() = fs.clone();
                        o.set(' ');
                        je.set(true);
                        d.set_text(&fs);
                    }
                }
                "." => {
                    if je.get() { c.borrow_mut().clear(); je.set(false); }
                    let mut s = c.borrow_mut();
                    if !s.contains('.') {
                        if s.is_empty() { s.push('0'); }
                        s.push('.');
                        d.set_text(&s);
                    }
                }
                _ => {
                    if je.get() { c.borrow_mut().clear(); je.set(false); ex.set_text(" "); }
                    let mut s = c.borrow_mut();
                    if s.as_str() == "0" { s.clear(); }
                    if s.len() < 12 { s.push_str(&k); }
                    d.set_text(&s);
                }
            }
        });
        grid.attach(&btn, col, row_idx, span, 1);
    }
    calc_box.append(&grid);
}
