mod launcher;

use gtk4::prelude::*;
use gtk4::{gio::ApplicationFlags, Application};
use std::io::Write;
use std::os::unix::net::UnixStream;

fn main() {
    unsafe {
        if std::env::var_os("GSK_RENDERER").is_none() {
            std::env::set_var("GSK_RENDERER", "cairo");
        }
        libc::signal(libc::SIGCHLD, libc::SIG_IGN);
    }

    let home = std::env::var("HOME").unwrap_or_default();
    let sock_path = format!("{}/.cache/lizard-menu.sock", home);
    if let Ok(mut s) = UnixStream::connect(&sock_path) {
        let _ = s.write_all(b"t");
        return;
    }

    let lock_p = format!("{}/.cache/lizard-menu.lock", home);
    let _lock_f = std::fs::OpenOptions::new().create(true).write(true).open(&lock_p).ok();
    if let Some(ref f) = _lock_f {
        use std::os::unix::io::AsRawFd;
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            std::thread::sleep(std::time::Duration::from_millis(80));
            if let Ok(mut s) = UnixStream::connect(&sock_path) {
                use std::io::Write;
                let _ = s.write_all(b"t");
            }
            return;
        }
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
