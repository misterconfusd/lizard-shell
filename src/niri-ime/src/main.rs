use std::{env, ffi::CString, fs, os::raw::{c_char, c_int, c_void}, path::PathBuf, ptr, time::Duration};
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

#[repr(C)] struct MInputMethod { _p: [u8; 0] }
#[repr(C)]
struct MInputSpot {
    x: c_int,
    y: c_int,
    ascent: c_int,
    descent: c_int,
    fontsize: c_int,
    mt: *mut MText,
    pos: c_int,
}

#[repr(C)]
struct MInputContext {
    im: *mut MInputMethod,
    produced: *mut MText,
    arg: *mut c_void,
    active: c_int,
    spot: MInputSpot,
    info: *mut c_void,
    status: *mut MText,
    status_changed: c_int,
    preedit: *mut MText,
    preedit_changed: c_int,
}

#[repr(C)] struct MText { _p: [u8; 0] }
#[repr(C)] struct MConverter { _p: [u8; 0] }
type MSymbol = *mut c_void;


#[repr(C)] struct XkbContext { _p: [u8; 0] }
#[repr(C)] struct XkbKeymap { _p: [u8; 0] }
#[repr(C)] struct XkbState { _p: [u8; 0] }

struct XkbDyn {
    h: *mut c_void,
    ctx: *mut XkbContext,
    state: *mut XkbState,
    ctx_new: unsafe extern "C" fn(u32) -> *mut XkbContext,
    ctx_unref: unsafe extern "C" fn(*mut XkbContext),
    km_new_str: unsafe extern "C" fn(*mut XkbContext, *const c_char, u32, u32) -> *mut XkbKeymap,
    km_unref: unsafe extern "C" fn(*mut XkbKeymap),
    st_new: unsafe extern "C" fn(*mut XkbKeymap) -> *mut XkbState,
    st_unref: unsafe extern "C" fn(*mut XkbState),
    st_update_mask: unsafe extern "C" fn(*mut XkbState, u32, u32, u32, u32, u32, u32) -> u32,
    st_key_get_one_sym: unsafe extern "C" fn(*mut XkbState, u32) -> u32,
    keysym_to_utf32: unsafe extern "C" fn(u32) -> u32,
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
        let ctx = ctx_new(0);
        if ctx.is_null() { libc::dlclose(h); return None; }
        Some(Self {
            h, ctx, state: ptr::null_mut(), ctx_new,
            ctx_unref: sym!("xkb_context_unref", unsafe extern "C" fn(*mut XkbContext)),
            km_new_str: sym!("xkb_keymap_new_from_string", unsafe extern "C" fn(*mut XkbContext, *const c_char, u32, u32) -> *mut XkbKeymap),
            km_unref: sym!("xkb_keymap_unref", unsafe extern "C" fn(*mut XkbKeymap)),
            st_new: sym!("xkb_state_new", unsafe extern "C" fn(*mut XkbKeymap) -> *mut XkbState),
            st_unref: sym!("xkb_state_unref", unsafe extern "C" fn(*mut XkbState)),
            st_update_mask: sym!("xkb_state_update_mask", unsafe extern "C" fn(*mut XkbState, u32, u32, u32, u32, u32, u32) -> u32),
            st_key_get_one_sym: sym!("xkb_state_key_get_one_sym", unsafe extern "C" fn(*mut XkbState, u32) -> u32),
            keysym_to_utf32: sym!("xkb_keysym_to_utf32", unsafe extern "C" fn(u32) -> u32),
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

struct M17nApi {
    h_m17n: *mut c_void, h_core: *mut c_void,
    m17n_init: unsafe extern "C" fn(), m17n_fini: unsafe extern "C" fn(),
    msymbol: unsafe extern "C" fn(*const c_char) -> MSymbol,
    minput_open_im: unsafe extern "C" fn(MSymbol, MSymbol, *mut c_void) -> *mut MInputMethod,
    minput_close_im: unsafe extern "C" fn(*mut MInputMethod),
    minput_create_ic: unsafe extern "C" fn(*mut MInputMethod, *mut c_void) -> *mut MInputContext,
    minput_destroy_ic: unsafe extern "C" fn(*mut MInputContext),
    minput_reset_ic: unsafe extern "C" fn(*mut MInputContext),
    minput_filter: unsafe extern "C" fn(*mut MInputContext, MSymbol, *mut c_void) -> c_int,
    minput_lookup: unsafe extern "C" fn(*mut MInputContext, MSymbol, *mut c_void, *mut MText) -> c_int,
    mtext: unsafe extern "C" fn() -> *mut MText, mtext_len: unsafe extern "C" fn(*mut MText) -> c_int,
    mtext_del: unsafe extern "C" fn(*mut MText, c_int, c_int) -> c_int,
    m17n_object_unref: unsafe extern "C" fn(*mut c_void) -> c_int,
    mconv_buffer_converter: unsafe extern "C" fn(MSymbol, *const c_char, c_int) -> *mut MConverter,
    mconv_encode: unsafe extern "C" fn(*mut MConverter, *mut MText) -> c_int,
    mconv_free_converter: unsafe extern "C" fn(*mut MConverter), mcoding_utf8: MSymbol,
}
impl M17nApi {
    unsafe fn open() -> Option<Self> {
        let h_core = libc::dlopen(b"libm17n-core.so\0".as_ptr() as *const c_char, libc::RTLD_NOW | libc::RTLD_GLOBAL);
        let h_m17n = libc::dlopen(b"libm17n.so\0".as_ptr() as *const c_char, libc::RTLD_LAZY);
        if h_core.is_null() || h_m17n.is_null() {
            if !h_m17n.is_null() { libc::dlclose(h_m17n); }
            if !h_core.is_null() { libc::dlclose(h_core); }
            return None;
        }
        macro_rules! sym { ($h:expr, $n:expr, $t:ty) => {{
            let p = libc::dlsym($h, concat!($n, "\0").as_ptr() as *const c_char);
            if p.is_null() { libc::dlclose(h_m17n); libc::dlclose(h_core); return None; }
            std::mem::transmute::<*mut c_void, $t>(p)
        }}; }
        let utf8_ptr = libc::dlsym(h_core, b"Mcoding_utf_8\0".as_ptr() as *const c_char);
        if utf8_ptr.is_null() { libc::dlclose(h_m17n); libc::dlclose(h_core); return None; }
        let api = Self {
            h_m17n, h_core,
            m17n_init: sym!(h_m17n, "m17n_init", unsafe extern "C" fn()),
            m17n_fini: sym!(h_m17n, "m17n_fini", unsafe extern "C" fn()),
            msymbol: sym!(h_core, "msymbol", unsafe extern "C" fn(*const c_char) -> MSymbol),
            minput_open_im: sym!(h_m17n, "minput_open_im", unsafe extern "C" fn(MSymbol, MSymbol, *mut c_void) -> *mut MInputMethod),
            minput_close_im: sym!(h_m17n, "minput_close_im", unsafe extern "C" fn(*mut MInputMethod)),
            minput_create_ic: sym!(h_m17n, "minput_create_ic", unsafe extern "C" fn(*mut MInputMethod, *mut c_void) -> *mut MInputContext),
            minput_destroy_ic: sym!(h_m17n, "minput_destroy_ic", unsafe extern "C" fn(*mut MInputContext)),
            minput_reset_ic: sym!(h_m17n, "minput_reset_ic", unsafe extern "C" fn(*mut MInputContext)),
            minput_filter: sym!(h_m17n, "minput_filter", unsafe extern "C" fn(*mut MInputContext, MSymbol, *mut c_void) -> c_int),
            minput_lookup: sym!(h_m17n, "minput_lookup", unsafe extern "C" fn(*mut MInputContext, MSymbol, *mut c_void, *mut MText) -> c_int),
            mtext: sym!(h_core, "mtext", unsafe extern "C" fn() -> *mut MText),
            mtext_len: sym!(h_core, "mtext_len", unsafe extern "C" fn(*mut MText) -> c_int),
            mtext_del: sym!(h_core, "mtext_del", unsafe extern "C" fn(*mut MText, c_int, c_int) -> c_int),
            m17n_object_unref: sym!(h_core, "m17n_object_unref", unsafe extern "C" fn(*mut c_void) -> c_int),
            mconv_buffer_converter: sym!(h_core, "mconv_buffer_converter", unsafe extern "C" fn(MSymbol, *const c_char, c_int) -> *mut MConverter),
            mconv_encode: sym!(h_core, "mconv_encode", unsafe extern "C" fn(*mut MConverter, *mut MText) -> c_int),
            mconv_free_converter: sym!(h_core, "mconv_free_converter", unsafe extern "C" fn(*mut MConverter)),
            mcoding_utf8: *(utf8_ptr as *const MSymbol),
        };
        (api.m17n_init)();
        Some(api)
    }
}
impl Drop for M17nApi {
    fn drop(&mut self) { unsafe { (self.m17n_fini)(); libc::dlclose(self.h_m17n); libc::dlclose(self.h_core); } }
}

static RELOAD_FLAG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
extern "C" fn handle_usr1(_: c_int) { RELOAD_FLAG.store(true, std::sync::atomic::Ordering::Relaxed); }

fn state_file() -> PathBuf {
    PathBuf::from(format!("{}/.cache/niri-ime.conf", env::var("HOME").unwrap_or_default()))
}
fn read_ime_cfg() -> (bool, String) {
    let (mut active, mut layout) = (false, "si-helakuru-phonetic".to_string());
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
fn write_ime_cfg(active: bool, layout: &str) {
    let _ = fs::write(state_file(), format!("active={}\nlayout={}\n", active, layout));
    let _ = std::process::Command::new("pkill").args(["-USR1", "-x", "niri-ime"]).status();
}
fn mtext_to_string(api: &M17nApi, mt: *mut MText) -> String {
    unsafe {
        if mt.is_null() || (api.mtext_len)(mt) <= 0 { return String::new(); }
        let mut buf = vec![0u8; ((api.mtext_len)(mt) as usize * 4) + 16];
        let conv = (api.mconv_buffer_converter)(api.mcoding_utf8, buf.as_mut_ptr() as *const c_char, buf.len() as c_int);
        if conv.is_null() { return String::new(); }
        let n = (api.mconv_encode)(conv, mt);
        (api.mconv_free_converter)(conv);
        if n > 0 && (n as usize) <= buf.len() { String::from_utf8_lossy(&buf[..n as usize]).to_string() } else { String::new() }
    }
}
fn keysym_to_msymbol(api: &M17nApi, xkb: &XkbDyn, sym: u32, mods: u32) -> MSymbol {
    if (mods & (1 << 2)) != 0 || (mods & (1 << 3)) != 0 || (mods & (1 << 6)) != 0 { return ptr::null_mut(); }
    let name = match sym {
        0xff08 => Some("BackSpace"),
        0xff0d | 0xff8d => Some("Return"),
        0xff09 => Some("Tab"),
        0xff1b => Some("Escape"),
        0x0020 => Some(" "),
        _ => None,
    };
    if let Some(n) = name { if let Ok(cs) = CString::new(n) { return unsafe { (api.msymbol)(cs.as_ptr()) }; } }
    let cp = unsafe { (xkb.keysym_to_utf32)(sym) };
    if let Some(c) = char::from_u32(cp) {
        if !c.is_control() { if let Ok(cs) = CString::new(c.to_string()) { return unsafe { (api.msymbol)(cs.as_ptr()) }; } }
    }
    ptr::null_mut()
}
struct M17nEngine { api: Option<M17nApi>, im: *mut MInputMethod, ic: *mut MInputContext, cur_layout: String, preedit: String }
impl M17nEngine {
    fn new(layout: &str, active: bool) -> Self {
        let mut eng = Self { api: None, im: ptr::null_mut(), ic: ptr::null_mut(), cur_layout: String::new(), preedit: String::new() };
        if active { eng.load_layout(layout); }
        eng
    }
    fn unload(&mut self) {
        if let Some(api) = &self.api { unsafe {
            if !self.ic.is_null() { (api.minput_destroy_ic)(self.ic); self.ic = ptr::null_mut(); }
            if !self.im.is_null() { (api.minput_close_im)(self.im); self.im = ptr::null_mut(); }
        } }
        self.api = None; self.cur_layout.clear(); self.preedit.clear(); unsafe { libc::malloc_trim(0); }
    }
    fn load_layout(&mut self, layout: &str) {
        if self.api.is_some() && self.cur_layout == layout && !self.ic.is_null() { return; }
        if self.api.is_none() { self.api = unsafe { M17nApi::open() }; }
        if let Some(api) = &self.api { unsafe {
            if !self.ic.is_null() { (api.minput_destroy_ic)(self.ic); self.ic = ptr::null_mut(); }
            if !self.im.is_null() { (api.minput_close_im)(self.im); self.im = ptr::null_mut(); }
            let (lang_str, name_trim) = if let Some((l, n)) = layout.split_once('-') { (l, n) } else { ("t", layout) };
            let lang_cs = CString::new(lang_str).unwrap_or_else(|_| CString::new("si").unwrap());
            let name_cs = CString::new(name_trim).unwrap();
            self.im = (api.minput_open_im)((api.msymbol)(lang_cs.as_ptr()), (api.msymbol)(name_cs.as_ptr()), ptr::null_mut());
            if !self.im.is_null() { self.ic = (api.minput_create_ic)(self.im, ptr::null_mut()); }
        } }
        self.cur_layout = layout.to_string(); self.preedit.clear();
    }
    fn reset(&mut self) {
        if let Some(api) = &self.api { if !self.ic.is_null() { unsafe { (api.minput_reset_ic)(self.ic); } } }
        self.preedit.clear();
    }
    fn process_key(&mut self, xkb: &XkbDyn, sym: u32, mods: u32) -> (bool, String, String) {
        let Some(api) = &self.api else { return (false, String::new(), String::new()); };
        if self.ic.is_null() { return (false, String::new(), String::new()); }
        let mkey = keysym_to_msymbol(api, xkb, sym, mods);
        if mkey.is_null() { return (false, String::new(), self.preedit.clone()); }
        unsafe {
            if (api.minput_filter)(self.ic, mkey, ptr::null_mut()) != 0 {
                self.preedit = mtext_to_string(api, (*self.ic).preedit);
                return (true, String::new(), self.preedit.clone());
            }
            let prev_pre = std::mem::take(&mut self.preedit);
            let mt = (api.mtext)();
            let res = (api.minput_lookup)(self.ic, mkey, ptr::null_mut(), mt);
            let mut committed = if res == 0 { mtext_to_string(api, mt) } else { String::new() };
            if committed.is_empty() && sym == 0x0020 { committed.push(' '); }
            (api.m17n_object_unref)(mt as *mut c_void);
            if !(*self.ic).produced.is_null() {
                let plen = (api.mtext_len)((*self.ic).produced);
                if plen > 0 { (api.mtext_del)((*self.ic).produced, 0, plen); }
            }
            let live_pre = mtext_to_string(api, (*self.ic).preedit);
            if !prev_pre.is_empty() && live_pre.is_empty() && !committed.starts_with(&prev_pre) {
                committed = format!("{}{}", prev_pre, committed);
                (api.minput_reset_ic)(self.ic);
            }
            self.preedit = live_pre;
            if !committed.is_empty() || !self.preedit.is_empty() { return (true, committed, self.preedit.clone()); }
            (false, String::new(), String::new())
        }
    }
}
impl Drop for M17nEngine { fn drop(&mut self) { self.unload(); } }

struct ImeApp {
    seat: Option<wl_seat::WlSeat>, im_mgr: Option<ZwpInputMethodManagerV2>, vk_mgr: Option<ZwpVirtualKeyboardManagerV1>,
    im: Option<ZwpInputMethodV2>, vk: Option<ZwpVirtualKeyboardV1>, grab: Option<ZwpInputMethodKeyboardGrabV2>,
    xkb: Option<XkbDyn>, cached_keymap: Option<String>,
    vk_has_keymap: bool, mods_depressed: u32, mods_latched: u32, mods_locked: u32, mods_group: u32,
    serial: u32, im_active_surface: bool, active_pre_bytes: u32, intercepted_keys: std::collections::HashSet<u32>, held_keys: std::collections::HashSet<u32>, last_press: (u32, u32), engine: M17nEngine, enabled: bool, layout: String,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for ImeApp {
    fn event(s: &mut Self, reg: &wl_registry::WlRegistry, ev: wl_registry::Event, _: &GlobalListContents, _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = ev {
            match interface.as_str() {
                "wl_seat" if s.seat.is_none() => s.seat = Some(reg.bind::<wl_seat::WlSeat, _, _>(name, version.min(7), qh, ())),
                "zwp_input_method_manager_v2" if s.im_mgr.is_none() => s.im_mgr = Some(reg.bind::<ZwpInputMethodManagerV2, _, _>(name, 1, qh, ())),
                "zwp_virtual_keyboard_manager_v1" if s.vk_mgr.is_none() => s.vk_mgr = Some(reg.bind::<ZwpVirtualKeyboardManagerV1, _, _>(name, 1, qh, ())),
                _ => {}
            }
        }
    }
}
delegate_noop!(ImeApp: ignore wl_seat::WlSeat);
delegate_noop!(ImeApp: ignore ZwpInputMethodManagerV2);
delegate_noop!(ImeApp: ignore ZwpVirtualKeyboardManagerV1);
delegate_noop!(ImeApp: ignore ZwpVirtualKeyboardV1);

impl Dispatch<ZwpInputMethodV2, ()> for ImeApp {
    fn event(s: &mut Self, im: &ZwpInputMethodV2, ev: zwp_input_method_v2::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        match ev {
            zwp_input_method_v2::Event::Activate => {
                s.im_active_surface = true;
                s.active_pre_bytes = 0;
                s.engine.reset();
                if s.enabled && s.grab.is_none() { s.grab = Some(im.grab_keyboard(qh, ())); }
            }
            zwp_input_method_v2::Event::Deactivate => {
                s.im_active_surface = false;
                s.active_pre_bytes = 0;
                s.engine.reset();
                if let Some(g) = s.grab.take() { g.release(); }
            }
            zwp_input_method_v2::Event::Done => {
                s.serial = s.serial.wrapping_add(1);
            }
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
                            if let Some(xd) = &mut s.xkb { xd.load_keymap(&km_str); }
                            s.cached_keymap = Some(km_str);
                        }
                    }
                }
            }
            zwp_input_method_keyboard_grab_v2::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                s.mods_depressed = mods_depressed; s.mods_latched = mods_latched; s.mods_locked = mods_locked; s.mods_group = group;
                if let Some(xd) = &mut s.xkb { if !xd.state.is_null() { unsafe { (xd.st_update_mask)(xd.state, mods_depressed, mods_latched, mods_locked, 0, 0, group); } } }
                if s.vk_has_keymap {
                    if let Some(vk) = &s.vk { vk.modifiers(mods_depressed, mods_latched, mods_locked, group); }
                }
            }
            zwp_input_method_keyboard_grab_v2::Event::Key { time, key, state: key_state, .. } => {
                let is_pressed = matches!(key_state, WEnum::Value(wl_keyboard::KeyState::Pressed));
                let is_released = matches!(key_state, WEnum::Value(wl_keyboard::KeyState::Released));
                if !is_pressed && !is_released {
                    return;
                }
                if is_pressed {
                    if s.last_press == (key, time) || !s.held_keys.insert(key) {
                        return;
                    }
                    s.last_press = (key, time);
                } else if is_released {
                    s.held_keys.remove(&key);
                }
                if RELOAD_FLAG.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    let (en, lay) = read_ime_cfg();
                    if en != s.enabled || lay != s.layout {
                        s.enabled = en; s.layout = lay.clone();
                        if en {
                            s.engine.load_layout(&lay);
                        } else {
                            s.engine.unload();
                            s.xkb = None;
                            s.cached_keymap = None;
                            s.active_pre_bytes = 0;
                        }
                    }
                }
                if is_released && s.intercepted_keys.remove(&key) {
                    return;
                }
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
                        let (handled, commit, preedit) = s.engine.process_key(xd, sym, s.mods_depressed);
                        if handled {
                            s.intercepted_keys.insert(key);
                            if let Some(im) = &s.im {
                                let has_commit = !commit.is_empty();
                                if has_commit {
                                    im.commit_string(commit);
                                }
                                if !preedit.is_empty() {
                                    im.set_preedit_string(preedit.clone(), 0, preedit.len() as i32);
                                } else if s.active_pre_bytes > 0 && !has_commit {
                                    im.set_preedit_string(String::new(), 0, 0);
                                }
                                s.active_pre_bytes = preedit.len() as u32;
                                im.commit(s.serial);
                            }
                            let _ = conn.flush();
                            return;
                        } else if s.active_pre_bytes > 0 {
                            let pending = s.engine.preedit.clone();
                            s.active_pre_bytes = 0;
                            s.engine.reset();
                            if let Some(im) = &s.im {
                                if !pending.is_empty() {
                                    im.commit_string(pending);
                                } else {
                                    im.set_preedit_string(String::new(), 0, 0);
                                }
                                im.commit(s.serial);
                            }
                            let _ = conn.flush();
                        }
                    }
                }
                if s.vk_has_keymap {
                    if let Some(vk) = &s.vk {
                        vk.key(time, key, if is_pressed { 1 } else { 0 });
                        let _ = conn.flush();
                    }
                }
            }
            _ => {}
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() > 1 {
        let (mut active, mut layout) = read_ime_cfg();
        match args[1].as_str() {
            "toggle" => { active = !active; write_ime_cfg(active, &layout); }
            "on" => { active = true; write_ime_cfg(active, &layout); }
            "off" => { active = false; write_ime_cfg(active, &layout); }
            "set" if args.len() > 2 => { layout = args[2].clone(); active = true; write_ime_cfg(active, &layout); }
            "status" => println!("{}", if active { format!("SI:{}", layout) } else { "EN".into() }),
            _ => {}
        }
        return;
    }
    unsafe { libc::signal(libc::SIGUSR1, handle_usr1 as usize); }
    let (init_active, init_layout) = read_ime_cfg();
    write_ime_cfg(init_active, &init_layout);
    let conn = Connection::connect_to_env().expect("Wayland connect failed");
    let (globals, mut q) = registry_queue_init::<ImeApp>(&conn).expect("Registry failed");
    let qh = q.handle();
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=7, ()).expect("No wl_seat");
    let im_mgr: ZwpInputMethodManagerV2 = globals.bind(&qh, 1..=1, ()).expect("No zwp_input_method_manager_v2");
    let vk_mgr: ZwpVirtualKeyboardManagerV1 = globals.bind(&qh, 1..=1, ()).expect("No zwp_virtual_keyboard_manager_v1");
    let im = im_mgr.get_input_method(&seat, &qh, ());
    let vk = vk_mgr.create_virtual_keyboard(&seat, &qh, ());
    let mut app = ImeApp { active_pre_bytes: 0, intercepted_keys: std::collections::HashSet::new(), held_keys: std::collections::HashSet::new(), last_press: (u32::MAX, 0),
        seat: Some(seat), im_mgr: Some(im_mgr), vk_mgr: Some(vk_mgr), im: Some(im), vk: Some(vk), grab: None,
        xkb: None, cached_keymap: None,
        vk_has_keymap: false, mods_depressed: 0, mods_latched: 0, mods_locked: 0, mods_group: 0, serial: 0, im_active_surface: false,
        engine: M17nEngine::new(&init_layout, init_active), enabled: init_active, layout: init_layout,
    };
    loop {
        if RELOAD_FLAG.swap(false, std::sync::atomic::Ordering::Relaxed) {
            let (en, lay) = read_ime_cfg();
            app.enabled = en; app.layout = lay.clone();
            if en {
                app.engine.load_layout(&lay);
                if app.im_active_surface && app.grab.is_none() {
                    if let Some(im) = &app.im { app.grab = Some(im.grab_keyboard(&qh, ())); }
                }
            } else {
                app.engine.unload();
                app.xkb = None;
                app.cached_keymap = None;
                app.active_pre_bytes = 0;
                if let Some(g) = app.grab.take() { g.release(); }
            }
        }
        let _ = q.dispatch_pending(&mut app);
        let _ = conn.flush();
        if let Some(guard) = q.prepare_read() {
            let fd = guard.connection_fd();
            use std::os::unix::io::AsRawFd;
            let mut pfd = libc::pollfd { fd: fd.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            let ret = unsafe { libc::poll(&mut pfd, 1, -1) };
            if ret > 0 {
                let _ = guard.read();
            }
        }
        let _ = q.dispatch_pending(&mut app);
    }
}
