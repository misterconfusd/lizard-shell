use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Button, DropDown, Entry, Grid, Label, Orientation, ScrolledWindow, TextView, Window,
};
use std::{env, fs, process::Command};

pub fn build_scratchpad(win: &Window) {
    let card = GtkBox::new(Orientation::Vertical, 6);
    card.add_css_class("nw-card"); card.set_margin_top(24); card.set_margin_bottom(24); card.set_margin_start(24); card.set_margin_end(24);
    card.set_size_request(280, 175);

    let home = env::var("HOME").unwrap_or_default();
    let note_path = format!("{}/.cache/niri-note.txt", home);
    let hist_dir = format!("{}/.cache/niri-note-history", home);
    let _ = fs::create_dir_all(&hist_dir);

    let top = GtkBox::new(Orientation::Horizontal, 6);
    let hdr = Label::new(Some("SCRATCHPAD"));
    hdr.add_css_class("nw-hdr");
    hdr.set_xalign(0.0);
    hdr.set_hexpand(true);

    let btn_save = Button::with_label("Save");
    btn_save.add_css_class("nw-pill-btn");
    let dd_hist = DropDown::from_strings(&["History"]);
    dd_hist.set_size_request(95, -1);

    top.append(&hdr);
    top.append(&btn_save);
    top.append(&dd_hist);
    card.append(&top);

    let tv = TextView::new();
    tv.add_css_class("nw-note");
    tv.set_wrap_mode(gtk4::WrapMode::WordChar);
    tv.set_editable(true);
    tv.set_cursor_visible(true);
    if let Ok(s) = fs::read_to_string(&note_path) { tv.buffer().set_text(&s); }

    {
        let np = note_path.clone();
        tv.buffer().connect_changed(move |b| {
            let txt = b.text(&b.start_iter(), &b.end_iter(), false);
            let _ = fs::write(&np, txt.as_str());
        });
    }

    let refresh_hist = {
        let hd = hist_dir.clone();
        let dd = dd_hist.clone();
        move || {
            let mut items = vec!["History".to_string()];
            if let Ok(rd) = fs::read_dir(&hd) {
                let mut files: Vec<String> = rd.flatten()
                    .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                    .collect();
                files.sort();
                files.reverse();
                items.extend(files.into_iter().take(15));
            }
            let refs: Vec<&str> = items.iter().map(|s| s.as_str()).collect();
            dd.set_model(Some(&gtk4::StringList::new(&refs)));
        }
    };
    refresh_hist();

    {
        let tv_c = tv.clone();
        let hd = hist_dir.clone();
        let ref_c = refresh_hist.clone();
        btn_save.connect_clicked(move |_| {
            let txt = tv_c.buffer().text(&tv_c.buffer().start_iter(), &tv_c.buffer().end_iter(), false);
            if !txt.trim().is_empty() {
                let ts = glib::DateTime::now_local().ok().and_then(|d| d.format("%m-%d_%H%M%S").ok()).map(|g| g.to_string()).unwrap_or_else(|| "snap".into());
                let _ = fs::write(format!("{}/{}.txt", hd, ts), txt.as_str());
                ref_c();
            }
        });
    }

    {
        let tv_c = tv.clone();
        let hd = hist_dir.clone();
        dd_hist.connect_selected_notify(move |dd| {
            if dd.selected() == 0 { return; }
            if let Some(item) = dd.selected_item().and_downcast::<gtk4::StringObject>() {
                if let Ok(content) = fs::read_to_string(format!("{}/{}", hd, item.string())) {
                    tv_c.buffer().set_text(&content);
                }
            }
        });
    }

    let sc = ScrolledWindow::builder().vexpand(true).hexpand(true).build();
    sc.set_child(Some(&tv)); sc.add_css_class("nw-inner"); card.append(&sc);
    win.set_child(Some(&card));
}

pub fn build_contacts_and_calc(win_c: &Window, win_calc: &Window) {
    // 1. Contacts & Mail Lister
    let c_card = GtkBox::new(Orientation::Vertical, 6);
    c_card.add_css_class("nw-card"); c_card.set_margin_top(20); c_card.set_margin_bottom(20); c_card.set_margin_start(20); c_card.set_margin_end(20);
    c_card.set_size_request(260, 175);
    let chdr = Label::new(Some("CONTACTS & MAIL"));
    chdr.add_css_class("nw-hdr"); chdr.set_xalign(0.0);
    c_card.append(&chdr);

    let c_path = format!("{}/.config/niri/contacts.txt", env::var("HOME").unwrap_or_default());
    if !std::path::Path::new(&c_path).exists() {
        let _ = fs::write(&c_path, "Mom|+94 77 123 4567\nWork Mail|dev@example.com\n");
    }

    let list_box = GtkBox::new(Orientation::Vertical, 4);
    let reload_contacts = {
        let lb = list_box.clone();
        let cp = c_path.clone();
        move || {
            while let Some(ch) = lb.first_child() { lb.remove(&ch); }
            for line in fs::read_to_string(&cp).unwrap_or_default().lines() {
                if let Some((name, val)) = line.split_once('|') {
                    let b = Button::with_label(&format!("{}: {}", name.trim(), val.trim()));
                    b.add_css_class("nw-mitem");
                    if let Some(l) = b.child().and_downcast::<Label>() { l.set_xalign(0.0); }
                    let v_copy = val.trim().to_string();
                    b.connect_clicked(move |_| { let _ = Command::new("wl-copy").arg(&v_copy).spawn(); });
                    lb.append(&b);
                }
            }
        }
    };
    reload_contacts();

    let sc = ScrolledWindow::builder().vexpand(true).hexpand(true).build();
    sc.set_child(Some(&list_box)); sc.add_css_class("nw-inner"); c_card.append(&sc);

    let add_row = GtkBox::new(Orientation::Horizontal, 4);
    let ent = Entry::new();
    ent.set_placeholder_text(Some("Name|Phone/Email"));
    ent.set_hexpand(true);
    let btn_add = Button::with_label("+");
    btn_add.add_css_class("nw-pill-btn");
    {
        let e_c = ent.clone(); let cp = c_path.clone(); let rel = reload_contacts.clone();
        btn_add.connect_clicked(move |_| {
            let t = e_c.text().trim().to_string();
            if t.contains('|') {
                let mut cur = fs::read_to_string(&cp).unwrap_or_default();
                cur.push_str(&format!("{}\n", t));
                let _ = fs::write(&cp, cur);
                e_c.set_text("");
                rel();
            }
        });
    }
    add_row.append(&ent); add_row.append(&btn_add);
    c_card.append(&add_row);
    win_c.set_child(Some(&c_card));

    // 2. Calculator Widget
    let k_card = GtkBox::new(Orientation::Vertical, 6);
    k_card.add_css_class("nw-card"); k_card.set_margin_top(20); k_card.set_margin_bottom(20); k_card.set_margin_start(20); k_card.set_margin_end(20);
    k_card.set_size_request(210, 215);
    let disp = Label::new(Some("0"));
    disp.add_css_class("nw-calc-disp");
    disp.set_xalign(1.0);
    k_card.append(&disp);

    let expr = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let grid = Grid::new();
    grid.set_row_spacing(4); grid.set_column_spacing(4);
    let keys = [
        ["7", "8", "9", "/"],
        ["4", "5", "6", "*"],
        ["1", "2", "3", "-"],
        ["C", "0", "=", "+"],
    ];
    for (r, row) in keys.iter().enumerate() {
        for (c, &k) in row.iter().enumerate() {
            let b = Button::with_label(k);
            b.add_css_class("nw-calc-btn");
            b.set_hexpand(true); b.set_vexpand(true);
            let ex = expr.clone(); let dp = disp.clone(); let ks = k.to_string();
            b.connect_clicked(move |_| {
                let mut s = ex.borrow_mut();
                match ks.as_str() {
                    "C" => { s.clear(); dp.set_text("0"); }
                    "=" => {
                        if let Ok(o) = Command::new("python3").args(["-c", &format!("print(round(eval('{}'), 6))", s.replace('\'', ""))]).output() {
                            if o.status.success() {
                                let res = String::from_utf8_lossy(&o.stdout).trim().to_string();
                                *s = res.clone();
                                dp.set_text(&res);
                            }
                        }
                    }
                    _ => { s.push_str(&ks); dp.set_text(&s); }
                }
            });
            grid.attach(&b, c as i32, r as i32, 1, 1);
        }
    }
    grid.add_css_class("nw-inner"); k_card.append(&grid);
    win_calc.set_child(Some(&k_card));
}
