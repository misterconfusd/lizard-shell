mod phonetic;

use phonetic::PhoneticEngine;
use std::{env, ffi::CString, fs, os::raw::{c_char, c_int, c_void}, path::PathBuf, ptr};
use wayland_client::{
    delegate_noop, globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_keyboard, wl_registry, wl_seat}, Connection, Dispatch, QueueHandle, WEnum,
};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_keyboard_grab_v2::{self, ZwpInputMethodKeyboardGrabV2},
    zwp_input_method_manager_v2::ZwpInputMethodManagerV2,
    zwp_input_method_v2::{self, ZwpInputMethodV2},
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

#[repr(C)] struct XkbContext { _p: [u8; 0] }
#[repr(C)] struct XkbKeymap { _p: [u8; 0] }
#[repr(C)] struct XkbState { _p: [u8; 0] }

struct XkbDyn {
    h: *mut c_void, ctx: *mut XkbContext, state: *mut XkbState,
    ctx_unref: unsafe extern "C" fn(*mut XkbContext),
    km_new_str: unsafe extern "C" fn(*mut XkbContext, *const c_char, u32, u32) -> *mut XkbKeymap,
    km_unref: unsafe extern "C" fn(*mut XkbKeymap),
    st_new: unsafe extern "C" fn(*mut XkbKeymap) -> *mut XkbState,
    st_unref: unsafe extern "C" fn(*mut XkbState),
    st_update_mask: unsafe extern "C" fn(*mut XkbState, u32, u32, u32, u32, u32, u32) -> u32,
    st_key_get_one_sym: unsafe extern "C" fn(*mut XkbState, u32) -> u32,
}

impl XkbDyn {
    unsafe fn open() -> Option<Self> {
        let h = libc::dlopen(b"libxkbcommon.so.0\0".as_ptr() as *const c_char, libc::RTLD_LAZY);
        if h.is_null() { return None; }
        macro_rules! sym { ($n:expr, $t:ty) => {{
            let p = libc::dlsym(h, concat!($n, "\0").as_ptr() as *const c_char);
            if p.is_null() { libc::dlclose(h); return None; }
            std::mem::transmute::<*mut c_void, $t>(p)
        }}; }
        let ctx_new = sym!("xkb_context_new", unsafe extern "C" fn(u32) -> *mut XkbContext);
        let km_new_names = sym!("xkb_keymap_new_from_names", unsafe extern "C" fn(*mut XkbContext, *const c_void, u32) -> *mut XkbKeymap);
        let km_unref = sym!("xkb_keymap_unref", unsafe extern "C" fn(*mut XkbKeymap));
        let st_new = sym!("xkb_state_new", unsafe extern "C" fn(*mut XkbKeymap) -> *mut XkbState);
        let ctx = ctx_new(0);
        if ctx.is_null() { libc::dlclose(h); return None; }
        let mut init_state = ptr::null_mut();
        let def_km = km_new_names(ctx, ptr::null(), 0);
        if !def_km.is_null() { init_state = st_new(def_km); km_unref(def_km); }
        Some(Self {
            h, ctx, state: init_state,
            ctx_unref: sym!("xkb_context_unref", unsafe extern "C" fn(*mut XkbContext)),
            km_new_str: sym!("xkb_keymap_new_from_string", unsafe extern "C" fn(*mut XkbContext, *const c_char, u32, u32) -> *mut XkbKeymap),
            km_unref, st_new,
            st_unref: sym!("xkb_state_unref", unsafe extern "C" fn(*mut XkbState)),
            st_update_mask: sym!("xkb_state_update_mask", unsafe extern "C" fn(*mut XkbState, u32, u32, u32, u32, u32, u32) -> u32),
            st_key_get_one_sym: sym!("xkb_state_key_get_one_sym", unsafe extern "C" fn(*mut XkbState, u32) -> u32),
        })
    }
    fn load_keymap(&mut self, km_str: &str) {
        if let Ok(cs) = CString::new(km_str) {
            unsafe {
                let km = (self.km_new_str)(self.ctx, cs.as_ptr(), 1, 0);
                if !km.is_null() {
                    if !self.state.is_null() { (self.st_unref)(self.state); }
                    self.state = (self.st_new)(km);
                    (self.km_unref)(km);
                }
            }
        }
    }
}
impl Drop for XkbDyn {
    fn drop(&mut self) {
        unsafe {
            if !self.state.is_null() { (self.st_unref)(self.state); }
            if !self.ctx.is_null() { (self.ctx_unref)(self.ctx); }
            libc::dlclose(self.h);
        }
    }
}

static RELOAD_FLAG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
extern "C" fn handle_usr1(_: c_int) { RELOAD_FLAG.store(true, std::sync::atomic::Ordering::Relaxed); }

fn state_file() -> PathBuf { PathBuf::from(format!("{}/.cache/lizard-ime.conf", env::var("HOME").unwrap_or_default())) }
fn read_ime_cfg() -> (bool, String) {
    let (mut active, mut layout) = (false, "sinhala-phonetic".to_string());
    if let Ok(raw) = fs::read_to_string(state_file()) {
        for l in raw.lines() {
            if let Some((k, v)) = l.split_once('=') {
                match k.trim() {
                    "active" => active = v.trim() == "true",
                    "layout" if !v.trim().is_empty() => layout = v.trim().to_string(),
                    _ => {}
                }
            }
        }
    }
    (active, layout)
}
fn write_ime_cfg(active: bool, layout: &str, notify: bool) {
    let _ = fs::write(state_file(), format!("active={}\nlayout={}\n", active, layout));
    let _ = std::process::Command::new("pkill").args(["-USR1", "-x", "lizard-ime"]).status();
    if notify {
        let msg = if active { format!("IME: {} (ON)", layout) } else { "IME: English (OFF)".into() };
        let _ = std::process::Command::new("notify-send").args(["-a", "lizard-ime", "-t", "1200", &msg]).spawn();
    }
}

struct ImeApp {
    im: Option<ZwpInputMethodV2>, vk: Option<ZwpVirtualKeyboardV1>, grab: Option<ZwpInputMethodKeyboardGrabV2>,
    xkb: Option<XkbDyn>, cached_keymap: Option<String>, vk_has_keymap: bool,
    mods_depressed: u32, mods_latched: u32, mods_locked: u32, mods_group: u32,
    serial: u32, im_active_surface: bool, active_pre_bytes: u32,
    intercepted_keys: std::collections::HashSet<u32>, held_keys: std::collections::HashSet<u32>,
    last_press: (u32, u32), engine: PhoneticEngine, enabled: bool, layout: String,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for ImeApp {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
delegate_noop!(ImeApp: ignore wl_seat::WlSeat);
delegate_noop!(ImeApp: ignore ZwpInputMethodManagerV2);
delegate_noop!(ImeApp: ignore ZwpVirtualKeyboardManagerV1);
delegate_noop!(ImeApp: ignore ZwpVirtualKeyboardV1);

impl Dispatch<ZwpInputMethodV2, ()> for ImeApp {
    fn event(s: &mut Self, im: &ZwpInputMethodV2, ev: zwp_input_method_v2::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        match ev {
            zwp_input_method_v2::Event::Activate => {
                s.im_active_surface = true; s.active_pre_bytes = 0; s.engine.reset();
                if s.enabled && s.grab.is_none() { s.grab = Some(im.grab_keyboard(qh, ())); }
            }
            zwp_input_method_v2::Event::Deactivate => {
                s.im_active_surface = false; s.active_pre_bytes = 0; s.engine.reset();
                if let Some(g) = s.grab.take() { g.release(); }
            }
            zwp_input_method_v2::Event::Done => { s.serial = s.serial.wrapping_add(1); }
            _ => {}
        }
    }
}

impl Dispatch<ZwpInputMethodKeyboardGrabV2, ()> for ImeApp {
    fn event(s: &mut Self, _: &ZwpInputMethodKeyboardGrabV2, ev: zwp_input_method_keyboard_grab_v2::Event, _: &(), conn: &Connection, _: &QueueHandle<Self>) {
        match ev {
            zwp_input_method_keyboard_grab_v2::Event::Keymap { format, fd, size } => {
                if let WEnum::Value(wl_keyboard::KeymapFormat::XkbV1) = format {
                    if let (Some(vk), Ok(fd_vk)) = (&s.vk, fd.try_clone()) {
                        use std::os::unix::io::AsFd;
                        vk.keymap(wl_keyboard::KeymapFormat::XkbV1 as u32, fd_vk.as_fd(), size);
                        s.vk_has_keymap = true;
                    }
                    use std::io::Read;
                    let mut f = std::fs::File::from(fd);
                    let mut buf = vec![0u8; size as usize];
                    if f.read_exact(&mut buf).is_ok() {
                        if let Some(end) = buf.iter().position(|&b| b == 0) { buf.truncate(end); }
                        if let Ok(km_str) = String::from_utf8(buf) {
                            if s.xkb.is_none() { s.xkb = unsafe { XkbDyn::open() }; }
                            if let Some(xd) = &mut s.xkb { xd.load_keymap(&km_str); }
                            s.cached_keymap = Some(km_str);
                        }
                    }
                }
            }
            zwp_input_method_keyboard_grab_v2::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                s.mods_depressed = mods_depressed; s.mods_latched = mods_latched; s.mods_locked = mods_locked; s.mods_group = group;
                if let Some(xd) = &mut s.xkb { if !xd.state.is_null() { unsafe { (xd.st_update_mask)(xd.state, mods_depressed, mods_latched, mods_locked, 0, 0, group); } } }
                if s.vk_has_keymap { if let Some(vk) = &s.vk { vk.modifiers(mods_depressed, mods_latched, mods_locked, group); } }
            }
            zwp_input_method_keyboard_grab_v2::Event::Key { time, key, state: key_state, .. } => {
                let is_pressed = matches!(key_state, WEnum::Value(wl_keyboard::KeyState::Pressed));
                let is_released = matches!(key_state, WEnum::Value(wl_keyboard::KeyState::Released));
                if !is_pressed && !is_released { return; }
                if is_pressed {
                    if s.last_press == (key, time) || !s.held_keys.insert(key) { return; }
                    s.last_press = (key, time);
                } else { s.held_keys.remove(&key); }
                if is_released && s.intercepted_keys.remove(&key) { return; }
                if s.enabled && s.im_active_surface && is_pressed {
                    if s.xkb.is_none() {
                        if let Some(mut xd) = unsafe { XkbDyn::open() } {
                            if let Some(km) = &s.cached_keymap { xd.load_keymap(km); }
                            unsafe { if !xd.state.is_null() { (xd.st_update_mask)(xd.state, s.mods_depressed, s.mods_latched, s.mods_locked, 0, 0, s.mods_group); } }
                            s.xkb = Some(xd);
                        }
                    }
                    if let Some(xd) = &s.xkb {
                        let sym = if !xd.state.is_null() { unsafe { (xd.st_key_get_one_sym)(xd.state, key + 8) } } else { 0 };
                        let is_mod = matches!(sym, 0xffe1..=0xffee | 0xfe03 | 0xfe0a | 0xff7f);
                        if is_mod {
                            if s.vk_has_keymap { if let Some(vk) = &s.vk { vk.key(time, key, 1); let _ = conn.flush(); } }
                            return;
                        }
                        let (handled, commit, preedit) = s.engine.process_key(sym, s.mods_depressed);
                        if handled {
                            s.intercepted_keys.insert(key);
                            if let Some(im) = &s.im {
                                let has_commit = !commit.is_empty();
                                if has_commit { im.commit_string(commit); }
                                if !preedit.is_empty() { im.set_preedit_string(preedit.clone(), 0, preedit.len() as i32); }
                                else if s.active_pre_bytes > 0 && !has_commit { im.set_preedit_string(String::new(), 0, 0); }
                                s.active_pre_bytes = preedit.len() as u32;
                                im.commit(s.serial);
                            }
                            let _ = conn.flush();
                            return;
                        } else if s.active_pre_bytes > 0 {
                            let pending = s.engine.render();
                            s.active_pre_bytes = 0; s.engine.reset();
                            if let Some(im) = &s.im {
                                if !pending.is_empty() { im.commit_string(pending); }
                                else { im.set_preedit_string(String::new(), 0, 0); }
                                im.commit(s.serial);
                            }
                            let _ = conn.flush();
                        }
                    }
                }
                if s.vk_has_keymap { if let Some(vk) = &s.vk { vk.key(time, key, if is_pressed { 1 } else { 0 }); let _ = conn.flush(); } }
            }
            _ => {}
        }
    }
}

fn main() {
    unsafe { libc::signal(libc::SIGUSR1, libc::SIG_IGN); }
    let args: Vec<String> = env::args().collect();
    if args.len() > 1 {
        let (mut active, mut layout) = read_ime_cfg();
        match args[1].as_str() {
            "toggle" => { active = !active; write_ime_cfg(active, &layout, true); }
            "on" => { active = true; write_ime_cfg(active, &layout, true); }
            "off" => { active = false; write_ime_cfg(active, &layout, true); }
            "set" if args.len() > 2 => { layout = args[2].clone(); active = true; write_ime_cfg(active, &layout, true); }
            "status" => println!("{}", if active { format!("SI:{}", layout) } else { "EN".into() }),
            _ => {}
        }
        return;
    }

    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handle_usr1 as *const () as usize;
        sa.sa_flags = 0;
        libc::sigaction(libc::SIGUSR1, &sa, ptr::null_mut());
    }

    let (init_active, init_layout) = read_ime_cfg();
    write_ime_cfg(init_active, &init_layout, false);
    let conn = Connection::connect_to_env().expect("Wayland connect failed");
    let (globals, mut q) = registry_queue_init::<ImeApp>(&conn).expect("Registry failed");
    let qh = q.handle();
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=7, ()).expect("No wl_seat");
    let im_mgr: ZwpInputMethodManagerV2 = globals.bind(&qh, 1..=1, ()).expect("No zwp_input_method_manager_v2");
    let vk_mgr: ZwpVirtualKeyboardManagerV1 = globals.bind(&qh, 1..=1, ()).expect("No zwp_virtual_keyboard_manager_v1");
    let im = im_mgr.get_input_method(&seat, &qh, ());
    let vk = vk_mgr.create_virtual_keyboard(&seat, &qh, ());

    let mut app = ImeApp {
        im: Some(im), vk: Some(vk), grab: None, xkb: None, cached_keymap: None,
        vk_has_keymap: false, mods_depressed: 0, mods_latched: 0, mods_locked: 0, mods_group: 0,
        serial: 0, im_active_surface: false, active_pre_bytes: 0,
        intercepted_keys: std::collections::HashSet::new(), held_keys: std::collections::HashSet::new(),
        last_press: (u32::MAX, 0), engine: PhoneticEngine::new(&init_layout),
        enabled: init_active, layout: init_layout,
    };

    loop {
        if RELOAD_FLAG.swap(false, std::sync::atomic::Ordering::Relaxed) {
            let (en, lay) = read_ime_cfg();
            app.enabled = en;
            app.layout = lay.clone();
            if en {
                app.engine.load_layout(&lay);
                if app.im_active_surface && app.grab.is_none() {
                    if let Some(im) = &app.im { app.grab = Some(im.grab_keyboard(&qh, ())); }
                }
            } else {
                app.engine.reset();
                app.active_pre_bytes = 0;
                if let Some(g) = app.grab.take() { g.release(); }
            }
            let _ = conn.flush();
        }
        let _ = q.dispatch_pending(&mut app);
        let _ = conn.flush();
        if let Some(guard) = q.prepare_read() {
            let fd = guard.connection_fd();
            use std::os::unix::io::AsRawFd;
            let mut pfd = libc::pollfd { fd: fd.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            let ret = unsafe { libc::poll(&mut pfd, 1, -1) };
            if ret > 0 { let _ = guard.read(); }
        }
        let _ = q.dispatch_pending(&mut app);
    }
}
