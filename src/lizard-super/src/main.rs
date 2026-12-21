use std::{
    fs::{self, File},
    io::{Read, Write},
    os::unix::net::UnixStream,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[repr(C)]
#[derive(Clone, Copy)]
struct InputEvent {
    tv_sec: libc::time_t,
    tv_usec: libc::suseconds_t,
    type_: u16,
    code: u16,
    value: i32,
}

const EV_KEY: u16 = 0x01;
const KEY_LEFTMETA: u16 = 125;
const KEY_RIGHTMETA: u16 = 126;

fn toggle_launcher() {
    let home = std::env::var("HOME").unwrap_or_default();
    let sock = format!("{}/.cache/lizard-menu.sock", home);
    if let Ok(mut s) = UnixStream::connect(sock) {
        let _ = s.write_all(b"t");
    } else if let Ok(mut c) = std::process::Command::new("setsid")
        .args(["-f", &format!("{}/.local/bin/lizard-menu", home)])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        let _ = c.wait();
    }
}

fn find_keyboards() -> Vec<String> {
    let mut devs = Vec::new();
    if let Ok(entries) = fs::read_dir("/dev/input") {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("event") {
                devs.push(format!("/dev/input/{}", name));
            }
        }
    }
    devs
}

fn main() {
    let meta_down = Arc::new(AtomicBool::new(false));
    let other_pressed = Arc::new(AtomicBool::new(false));
    let down_time = Arc::new(std::sync::Mutex::new(Instant::now()));

    let kbds = find_keyboards();
    if kbds.is_empty() {
        eprintln!("No readable /dev/input/event* keyboards found (add user to 'input' group).");
        return;
    }

    for dev_path in kbds {
        let md = meta_down.clone();
        let op = other_pressed.clone();
        let dt = down_time.clone();

        thread::spawn(move || {
            let Ok(mut file) = File::open(&dev_path) else { return; };
            let mut buf = [0u8; std::mem::size_of::<InputEvent>()];
            while file.read_exact(&mut buf).is_ok() {
                let ev: InputEvent = unsafe { std::ptr::read_unaligned(buf.as_ptr() as *const InputEvent) };
                if ev.type_ != EV_KEY {
                    continue;
                }
                if ev.code == KEY_LEFTMETA || ev.code == KEY_RIGHTMETA {
                    if ev.value == 1 {
                        md.store(true, Ordering::SeqCst);
                        op.store(false, Ordering::SeqCst);
                        if let Ok(mut t) = dt.lock() {
                            *t = Instant::now();
                        }
                    } else if ev.value == 0 {
                        let was_down = md.swap(false, Ordering::SeqCst);
                        let clean_tap = !op.load(Ordering::SeqCst);
                        let quick = dt.lock().map(|t| t.elapsed() < Duration::from_millis(340)).unwrap_or(false);
                        if was_down && clean_tap && quick {
                            toggle_launcher();
                        }
                    }
                } else if ev.value == 1 && md.load(Ordering::SeqCst) {
                    op.store(true, Ordering::SeqCst);
                }
            }
        });
    }

    loop {
        thread::sleep(Duration::from_secs(3600));
    }
}
