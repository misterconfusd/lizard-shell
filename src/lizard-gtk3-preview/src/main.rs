use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, ComboBoxText, Entry,
    HeaderBar, Label, ListBox, ListBoxRow, MenuButton, Notebook, Orientation, Paned, Popover,
    ProgressBar, RadioButton, Scale, ScrolledWindow, SearchEntry, Separator, SpinButton, Switch,
    ToggleButton,
};
use std::process::Command;

fn build_ui(app: &Application) {
    let win = ApplicationWindow::new(app);
    win.set_title("GTK3 Lizardwaita Preview");
    win.set_default_size(920, 620);

    let hb = HeaderBar::new();
    hb.set_show_close_button(true);
    hb.set_title(Some("GTK-Lizardwaita • GTK3 Showcase"));
    hb.set_subtitle(Some("Live Theme & Widget Inspector"));

    let reload_btn = Button::with_label("↻ Rebuild & Reload GTK3");
    reload_btn.style_context().add_class("suggested-action");
    reload_btn.connect_clicked(|_| {
        let home = std::env::var("HOME").unwrap_or_default();
        let _ = Command::new(format!("{}/.local/bin/gtk-lizardwaita", home)).status();
    });
    hb.pack_start(&reload_btn);

    let menu_btn = MenuButton::new();
    menu_btn.set_label("Popover Menu ▾");
    let pop = Popover::new(Some(&menu_btn));
    let pop_box = GtkBox::new(Orientation::Vertical, 4);
    pop_box.set_margin(8);
    for item in ["New Window", "Preferences", "Inspect Theme", "Close"] {
        let b = Button::with_label(item);
        b.style_context().add_class("flat");
        pop_box.append(&b);
    }
    pop_box.show_all();
    pop.add(&pop_box);
    menu_btn.set_popover(Some(&pop));
    hb.pack_end(&menu_btn);
    win.set_titlebar(Some(&hb));

    let paned = Paned::new(Orientation::Horizontal);
    paned.set_position(210);

    let sb_scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    let sidebar = ListBox::new();
    sidebar.style_context().add_class("sidebar");
    for (idx, name) in ["Overview", "Buttons & Actions", "Inputs & Dropdowns", "Toggles & Sliders", "Lists & Popovers"].iter().enumerate() {
        let row = ListBoxRow::new();
        let lbl = Label::new(Some(name));
        lbl.set_xalign(0.0); lbl.set_margin_start(8); lbl.set_margin_top(6); lbl.set_margin_bottom(6);
        row.add(&lbl);
        sidebar.add(&row);
        if idx == 1 { sidebar.select_row(Some(&row)); }
    }
    sb_scroll.add(&sidebar);
    paned.pack1(&sb_scroll, false, false);

    let nb = Notebook::new();
    let p1 = GtkBox::new(Orientation::Vertical, 12);
    p1.set_margin(16);

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    let b_norm = Button::with_label("Default Button");
    let b_flat = Button::with_label("Flat Button"); b_flat.style_context().add_class("flat");
    let b_sug = Button::with_label("Suggested"); b_sug.style_context().add_class("suggested-action");
    let b_des = Button::with_label("Destructive"); b_des.style_context().add_class("destructive-action");
    let b_tog = ToggleButton::with_label("Toggled Active"); b_tog.set_active(true);
    let b_dis = Button::with_label("Disabled"); b_dis.set_sensitive(false);
    for b in [&b_norm, &b_flat, &b_sug, &b_des] { btn_row.pack_start(b, false, false, 0); }
    btn_row.pack_start(&b_tog, false, false, 0);
    btn_row.pack_start(&b_dis, false, false, 0);
    p1.pack_start(&btn_row, false, false, 0);

    let in_row = GtkBox::new(Orientation::Horizontal, 10);
    let ent = Entry::new(); ent.set_placeholder_text(Some("Standard text entry..."));
    let srch = SearchEntry::new(); srch.set_placeholder_text(Some("Search entry..."));
    let spin = SpinButton::with_range(0.0, 100.0, 1.0); spin.set_value(42.0);
    let combo = ComboBoxText::new();
    for opt in ["Option One", "Option Two (Selected)", "Option Three"] { combo.append_text(opt); }
    combo.set_active(1);
    in_row.pack_start(&ent, true, true, 0);
    in_row.pack_start(&srch, true, true, 0);
    in_row.pack_start(&spin, false, false, 0);
    in_row.pack_start(&combo, false, false, 0);
    p1.pack_start(&in_row, false, false, 0);

    let tg_row = GtkBox::new(Orientation::Horizontal, 14);
    let sw = Switch::new(); sw.set_active(true); sw.set_valign(gtk::Align::Center);
    let chk = CheckButton::with_label("Checked Option"); chk.set_active(true);
    let r1 = RadioButton::with_label("Radio A");
    let r2 = RadioButton::with_label_from_widget(&r1, "Radio B");
    let sc = Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 1.0); sc.set_value(65.0); sc.set_size_request(160, -1);
    let pb = ProgressBar::new(); pb.set_fraction(0.65); pb.set_valign(gtk::Align::Center); pb.set_size_request(140, -1);
    tg_row.pack_start(&sw, false, false, 0); tg_row.pack_start(&chk, false, false, 0);
    tg_row.pack_start(&r1, false, false, 0); tg_row.pack_start(&r2, false, false, 0);
    tg_row.pack_start(&sc, true, true, 0); tg_row.pack_start(&pb, false, false, 0);
    p1.pack_start(&tg_row, false, false, 0);

    p1.pack_start(&Separator::new(Orientation::Horizontal), false, false, 4);
    let list_scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    list_scroll.set_vexpand(true);
    let list = ListBox::new();
    for (i, item) in ["Documents  •  Folder", "Pictures  •  Folder (Selected Item)", "Downloads  •  Folder", "niri-mocha-dotfiles  •  Git Repository", "gtk-lizardwaita.css  •  Stylesheet"].iter().enumerate() {
        let row = ListBoxRow::new();
        let lbl = Label::new(Some(item));
        lbl.set_xalign(0.0); lbl.set_margin_start(10); lbl.set_margin_top(7); lbl.set_margin_bottom(7);
        row.add(&lbl);
        list.add(&row);
        if i == 1 { list.select_row(Some(&row)); }
    }
    list_scroll.add(&list);
    p1.pack_start(&list_scroll, true, true, 0);

    nb.append_page(&p1, Some(&Label::new(Some("Widgets & Lists"))));
    let p2 = Label::new(Some("Tab 2 — Inspecting Notebook Tab Spacing & Hover States"));
    nb.append_page(&p2, Some(&Label::new(Some("Tab Spacing"))));
    let p3 = Label::new(Some("Tab 3 — Active / Inactive Tab Contrast Check"));
    nb.append_page(&p3, Some(&Label::new(Some("Theme Tokens"))));

    paned.pack2(&nb, true, false);
    win.add(&paned);
    win.show_all();
}

fn main() {
    let app = Application::builder().application_id("local.niri.gtk3preview").build();
    app.connect_activate(build_ui);
    app.run();
}
