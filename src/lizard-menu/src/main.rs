mod launcher;

use gtk4::prelude::*;
use gtk4::{gio::ApplicationFlags, Application};
use std::io::Write;
use std::os::unix::net::UnixStream;

fn main() {
    let home = std::env::var("HOME").unwrap_or_default();
    let sock_path = format!("{}/.cache/lizard-menu.sock", home);
    if let Ok(mut s) = UnixStream::connect(&sock_path) {
        let _ = s.write_all(b"t");
        return;
    }

    let app = Application::builder()
        .application_id("local.niri.startmenu")
        .flags(ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(move |app| {
        launcher::mount(app);
    });

    app.run();
}
