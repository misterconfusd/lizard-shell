use crate::theme::get_kv;
use gtk4::{glib, prelude::*, Box as GtkBox, Button, Calendar, Entry, FlowBox, Image, Label, Orientation, ScrolledWindow, SelectionMode, TextView};
use std::{cell::{Cell, RefCell}, env, fs, process::Command, rc::Rc};

pub fn build_cal_and_greet(cal_box: &GtkBox, gr_box: &GtkBox) -> Rc<dyn Fn()> {
    let cal = Calendar::new();
    cal.set_show_heading(true);
    cal.set_show_day_names(true);
    cal_box.append(&cal);

    let ev_lbl = Label::new(Some("★ Add events in Settings"));
    ev_lbl.add_css_class("nw-app-lbl"); ev_lbl.set_xalign(0.0);
    cal_box.append(&ev_lbl);

    let gr_lbl = Label::new(Some("GOOD EVENING!"));
    gr_lbl.add_css_class("nw-hdr"); gr_lbl.set_xalign(0.0);
    let tag_lbl = Label::new(Some("COLOMBO • SRI LANKA"));
    tag_lbl.add_css_class("nw-app-lbl"); tag_lbl.set_xalign(0.0);
    gr_box.append(&gr_lbl); gr_box.append(&tag_lbl);

    let ev_path = format!("{}/.config/niri/calendar_events.txt", env::var("HOME").unwrap_or_default());
    Rc::new(move || {
        ev_lbl.set_visible(get_kv("cal_show_events", "1") != "0");
        let first = fs::read_to_string(&ev_path).unwrap_or_default().lines().find(|l| !l.trim().is_empty()).unwrap_or("Add DD|Event in Settings").to_string();
        ev_lbl.set_text(&format!("★ {}", first.chars().take(28).collect::<String>()));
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
    if !std::path::Path::new(&cp).exists() { let _ = fs::write(&cp, "Mom|+94 77 123 4567\nWork|dev@example.com\n"); }
    let list_b = GtkBox::new(Orientation::Vertical, 4);
    for l in fs::read_to_string(&cp).unwrap_or_default().lines().take(5) {
        if let Some((n, v)) = l.split_once('|') {
            let b = Button::with_label(&format!("{}: {}", n.trim(), v.trim()));
            b.add_css_class("nw-mitem");
            let val = v.trim().to_string();
            b.connect_clicked(move |_| { let _ = Command::new("wl-copy").arg(&val).spawn(); });
            list_b.append(&b);
        }
    }
    ct_box.append(&list_b);

    let row = GtkBox::new(Orientation::Horizontal, 4);
    let ent = Entry::new(); ent.set_placeholder_text(Some("Name|Info")); ent.set_hexpand(true);
    let add_b = Button::with_label("+"); add_b.add_css_class("nw-pill-btn");
    {
        let (ec, lb) = (ent.clone(), list_b);
        add_b.connect_clicked(move |_| {
            let t = ec.text().trim().to_string();
            if let Some((n, v)) = t.split_once('|') {
                let mut cur = fs::read_to_string(&cp).unwrap_or_default();
                cur.push_str(&format!("{}\n", t));
                let _ = fs::write(&cp, cur);
                let b = Button::with_label(&format!("{}: {}", n.trim(), v.trim()));
                b.add_css_class("nw-mitem");
                let val = v.trim().to_string();
                b.connect_clicked(move |_| { let _ = Command::new("wl-copy").arg(&val).spawn(); });
                lb.append(&b);
                ec.set_text("");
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
    for r in [["7", "8", "9", "/"], ["4", "5", "6", "*"], ["1", "2", "3", "-"], ["C", "0", "=", "+"]] {
        let hb = GtkBox::new(Orientation::Horizontal, 4);
        for key in r {
            let btn = Button::with_label(key); btn.add_css_class("nw-calc-btn"); btn.set_hexpand(true);
            let (d, a, c, o) = (disp.clone(), acc.clone(), cur.clone(), op.clone());
            let k = key.to_string();
            btn.connect_clicked(move |_| {
                match k.as_str() {
                    "C" => { a.set(0.0); c.borrow_mut().clear(); o.set('\0'); d.set_text("0"); }
                    "+" | "-" | "*" | "/" => {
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
