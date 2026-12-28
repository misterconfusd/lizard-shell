#define _GNU_SOURCE
#include <fcntl.h>
#include <poll.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>
#include <xkbcommon/xkbcommon.h>
#include "xdg-shell-client-protocol.h"

struct shm_slot {
    int fd;
    uint8_t *data;
    size_t size;
    struct wl_shm_pool *pool;
    struct wl_buffer *buf;
    int w, h;
    bool busy;
};

struct wl_state {
    struct wl_display *display;
    struct wl_registry *registry;
    struct wl_compositor *compositor;
    struct wl_shm *shm;
    struct xdg_wm_base *wm_base;
    struct wl_seat *seat;
    struct wl_pointer *pointer;
    struct wl_keyboard *keyboard;
    struct wl_surface *surface;
    struct xdg_surface *xdg_surface;
    struct xdg_toplevel *xdg_toplevel;
    struct wl_callback *frame_cb;
    struct xkb_context *xkb_ctx;
    struct xkb_keymap *xkb_keymap;
    struct xkb_state *xkb_state;

    int width, height;
    bool configured, closed, needs_redraw, frame_pending;
    double ptr_x, ptr_y;
    uint32_t mods;
    struct shm_slot slots[2];
};

static struct wl_state G = {
    .width = 960,
    .height = 620,
    .slots = { { .fd = -1 }, { .fd = -1 } }
};

extern void rs_on_pointer_move(double x, double y);
extern void rs_on_pointer_button(uint32_t button, uint32_t state, double x, double y);
extern void rs_on_scroll(double dy);
extern void rs_on_key(uint32_t keysym, uint32_t utf32, uint32_t mods);
extern void rs_render_frame(uint8_t *buf, int width, int height, int stride);

static void buf_release(void *data, struct wl_buffer *wl_buffer) {
    (void)wl_buffer;
    struct shm_slot *slot = (struct shm_slot *)data;
    slot->busy = false;
}
static const struct wl_buffer_listener buf_ls = { .release = buf_release };

static void frame_done(void *data, struct wl_callback *cb, uint32_t time) {
    (void)data; (void)time;
    wl_callback_destroy(cb);
    G.frame_cb = NULL;
    G.frame_pending = false;
}
static const struct wl_callback_listener frame_ls = { .done = frame_done };

static void destroy_slot(struct shm_slot *s) {
    if (s->buf) { wl_buffer_destroy(s->buf); s->buf = NULL; }
    if (s->pool) { wl_shm_pool_destroy(s->pool); s->pool = NULL; }
    if (s->data && s->data != MAP_FAILED) { munmap(s->data, s->size); s->data = NULL; }
    if (s->fd >= 0) { close(s->fd); s->fd = -1; }
    s->w = 0; s->h = 0; s->busy = false;
}

static struct shm_slot *acquire_slot(int w, int h) {
    struct shm_slot *s = !G.slots[0].busy ? &G.slots[0] : (!G.slots[1].busy ? &G.slots[1] : NULL);
    if (!s) return NULL;
    if (s->buf && s->w == w && s->h == h) return s;
    destroy_slot(s);
    size_t size = (size_t)(w * 4) * (size_t)h;
    int fd = memfd_create("lizard-files-shm", MFD_CLOEXEC);
    if (fd < 0) return NULL;
    if (ftruncate(fd, (off_t)size) < 0) { close(fd); return NULL; }
    uint8_t *data = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    if (data == MAP_FAILED) { close(fd); return NULL; }
    struct wl_shm_pool *pool = wl_shm_create_pool(G.shm, fd, (int32_t)size);
    struct wl_buffer *buf = wl_shm_pool_create_buffer(pool, 0, w, h, w * 4, WL_SHM_FORMAT_ARGB8888);
    wl_buffer_add_listener(buf, &buf_ls, s);
    s->fd = fd; s->data = data; s->size = size;
    s->pool = pool; s->buf = buf; s->w = w; s->h = h; s->busy = false;
    return s;
}

static void present_frame(void) {
    if (!G.configured || !G.shm || !G.surface || G.width <= 0 || G.height <= 0) return;
    if (G.frame_pending) return;
    struct shm_slot *s = acquire_slot(G.width, G.height);
    if (!s) return;

    rs_render_frame(s->data, G.width, G.height, G.width * 4);
    s->busy = true;
    G.frame_pending = true;
    G.needs_redraw = false;

    G.frame_cb = wl_surface_frame(G.surface);
    wl_callback_add_listener(G.frame_cb, &frame_ls, NULL);

    wl_surface_attach(G.surface, s->buf, 0, 0);
    wl_surface_damage_buffer(G.surface, 0, 0, G.width, G.height);
    wl_surface_commit(G.surface);
    wl_display_flush(G.display);
}

static void wm_ping(void *d, struct xdg_wm_base *wm, uint32_t s) { (void)d; xdg_wm_base_pong(wm, s); }
static const struct xdg_wm_base_listener wm_ls = { .ping = wm_ping };

static void xs_cfg(void *d, struct xdg_surface *xs, uint32_t s) {
    (void)d; xdg_surface_ack_configure(xs, s); G.configured = true; G.needs_redraw = true;
}
static const struct xdg_surface_listener xs_ls = { .configure = xs_cfg };

static void tl_cfg(void *d, struct xdg_toplevel *tl, int32_t w, int32_t h, struct wl_array *st) {
    (void)d; (void)tl; (void)st;
    if (w > 0 && h > 0 && (w != G.width || h != G.height)) { G.width = w; G.height = h; G.needs_redraw = true; }
}
static void tl_close(void *d, struct xdg_toplevel *tl) { (void)d; (void)tl; G.closed = true; }
static const struct xdg_toplevel_listener tl_ls = { .configure = tl_cfg, .close = tl_close };

static void p_enter(void *d, struct wl_pointer *p, uint32_t s, struct wl_surface *sf, wl_fixed_t sx, wl_fixed_t sy) {
    (void)d;(void)p;(void)s;(void)sf; G.ptr_x = wl_fixed_to_double(sx); G.ptr_y = wl_fixed_to_double(sy);
}
static void p_leave(void *d, struct wl_pointer *p, uint32_t s, struct wl_surface *sf) { (void)d;(void)p;(void)s;(void)sf; }
static void p_motion(void *d, struct wl_pointer *p, uint32_t t, wl_fixed_t sx, wl_fixed_t sy) {
    (void)d;(void)p;(void)t; G.ptr_x = wl_fixed_to_double(sx); G.ptr_y = wl_fixed_to_double(sy);
    rs_on_pointer_move(G.ptr_x, G.ptr_y);
}
static void p_btn(void *d, struct wl_pointer *p, uint32_t s, uint32_t t, uint32_t b, uint32_t st) {
    (void)d;(void)p;(void)s;(void)t; rs_on_pointer_button(b, st, G.ptr_x, G.ptr_y);
}
static void p_axis(void *d, struct wl_pointer *p, uint32_t t, uint32_t ax, wl_fixed_t v) {
    (void)d;(void)p;(void)t; if (ax == WL_POINTER_AXIS_VERTICAL_SCROLL) rs_on_scroll(wl_fixed_to_double(v));
}
static void p_frame(void *d, struct wl_pointer *p) { (void)d;(void)p; }
static void p_asrc(void *d, struct wl_pointer *p, uint32_t s) { (void)d;(void)p;(void)s; }
static void p_astop(void *d, struct wl_pointer *p, uint32_t t, uint32_t a) { (void)d;(void)p;(void)t;(void)a; }
static void p_adisc(void *d, struct wl_pointer *p, uint32_t a, int32_t v) { (void)d;(void)p;(void)a;(void)v; }
static const struct wl_pointer_listener p_ls = {
    .enter = p_enter, .leave = p_leave, .motion = p_motion, .button = p_btn,
    .axis = p_axis, .frame = p_frame, .axis_source = p_asrc, .axis_stop = p_astop, .axis_discrete = p_adisc,
};

static void k_map(void *d, struct wl_keyboard *k, uint32_t fmt, int32_t fd, uint32_t sz) {
    (void)d;(void)k;
    if (fmt != WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1) { close(fd); return; }
    char *s = mmap(NULL, sz, PROT_READ, MAP_PRIVATE, fd, 0);
    if (s == MAP_FAILED) { close(fd); return; }
    if (G.xkb_keymap) xkb_keymap_unref(G.xkb_keymap);
    if (G.xkb_state) xkb_state_unref(G.xkb_state);
    G.xkb_keymap = xkb_keymap_new_from_string(G.xkb_ctx, s, XKB_KEYMAP_FORMAT_TEXT_V1, XKB_KEYMAP_COMPILE_NO_FLAGS);
    munmap(s, sz); close(fd);
    if (G.xkb_keymap) G.xkb_state = xkb_state_new(G.xkb_keymap);
}
static void k_enter(void *d, struct wl_keyboard *k, uint32_t s, struct wl_surface *sf, struct wl_array *ks) { (void)d;(void)k;(void)s;(void)sf;(void)ks; }
static void k_leave(void *d, struct wl_keyboard *k, uint32_t s, struct wl_surface *sf) { (void)d;(void)k;(void)s;(void)sf; }
static void k_key(void *d, struct wl_keyboard *k, uint32_t s, uint32_t t, uint32_t key, uint32_t st) {
    (void)d;(void)k;(void)s;(void)t;
    if (st != WL_KEYBOARD_KEY_STATE_PRESSED || !G.xkb_state) return;
    xkb_keycode_t kc = key + 8;
    rs_on_key((uint32_t)xkb_state_key_get_one_sym(G.xkb_state, kc), xkb_state_key_get_utf32(G.xkb_state, kc), G.mods);
}
static void k_mods(void *d, struct wl_keyboard *k, uint32_t s, uint32_t dep, uint32_t lat, uint32_t lock, uint32_t grp) {
    (void)d;(void)k;(void)s;
    if (!G.xkb_state) return;
    xkb_state_update_mask(G.xkb_state, dep, lat, lock, 0, 0, grp);
    uint32_t m = 0;
    if (xkb_state_mod_name_is_active(G.xkb_state, XKB_MOD_NAME_CTRL, XKB_STATE_MODS_EFFECTIVE) > 0) m |= 1;
    if (xkb_state_mod_name_is_active(G.xkb_state, XKB_MOD_NAME_SHIFT, XKB_STATE_MODS_EFFECTIVE) > 0) m |= 2;
    G.mods = m;
}
static void k_rep(void *d, struct wl_keyboard *k, int32_t r, int32_t dl) { (void)d;(void)k;(void)r;(void)dl; }
static const struct wl_keyboard_listener k_ls = {
    .keymap = k_map, .enter = k_enter, .leave = k_leave, .key = k_key, .modifiers = k_mods, .repeat_info = k_rep,
};

static void s_caps(void *d, struct wl_seat *seat, uint32_t caps) {
    (void)d;
    if ((caps & WL_SEAT_CAPABILITY_POINTER) && !G.pointer) {
        G.pointer = wl_seat_get_pointer(seat);
        wl_pointer_add_listener(G.pointer, &p_ls, NULL);
    }
    if ((caps & WL_SEAT_CAPABILITY_KEYBOARD) && !G.keyboard) {
        G.keyboard = wl_seat_get_keyboard(seat);
        wl_keyboard_add_listener(G.keyboard, &k_ls, NULL);
    }
}
static void s_name(void *d, struct wl_seat *s, const char *n) { (void)d;(void)s;(void)n; }
static const struct wl_seat_listener s_ls = { .capabilities = s_caps, .name = s_name };

static void r_glob(void *d, struct wl_registry *reg, uint32_t name, const char *iface, uint32_t ver) {
    (void)d;(void)ver;
    if (strcmp(iface, wl_compositor_interface.name) == 0) G.compositor = wl_registry_bind(reg, name, &wl_compositor_interface, 4);
    else if (strcmp(iface, wl_shm_interface.name) == 0) G.shm = wl_registry_bind(reg, name, &wl_shm_interface, 1);
    else if (strcmp(iface, xdg_wm_base_interface.name) == 0) {
        G.wm_base = wl_registry_bind(reg, name, &xdg_wm_base_interface, 1);
        xdg_wm_base_add_listener(G.wm_base, &wm_ls, NULL);
    } else if (strcmp(iface, wl_seat_interface.name) == 0) {
        G.seat = wl_registry_bind(reg, name, &wl_seat_interface, 5);
        wl_seat_add_listener(G.seat, &s_ls, NULL);
    }
}
static void r_rem(void *d, struct wl_registry *r, uint32_t n) { (void)d;(void)r;(void)n; }
static const struct wl_registry_listener r_ls = { .global = r_glob, .global_remove = r_rem };

void wl_request_redraw(void) { G.needs_redraw = true; }
void wl_request_close(void) { G.closed = true; }

int wl_run_app(int init_w, int init_h) {
    G.width = init_w; G.height = init_h;
    G.xkb_ctx = xkb_context_new(XKB_CONTEXT_NO_FLAGS);
    G.display = wl_display_connect(NULL);
    if (!G.display) return 1;
    G.registry = wl_display_get_registry(G.display);
    wl_registry_add_listener(G.registry, &r_ls, NULL);
    wl_display_roundtrip(G.display);
    wl_display_roundtrip(G.display);
    if (!G.compositor || !G.shm || !G.wm_base) return 1;

    G.surface = wl_compositor_create_surface(G.compositor);
    G.xdg_surface = xdg_wm_base_get_xdg_surface(G.wm_base, G.surface);
    xdg_surface_add_listener(G.xdg_surface, &xs_ls, NULL);
    G.xdg_toplevel = xdg_surface_get_toplevel(G.xdg_surface);
    xdg_toplevel_add_listener(G.xdg_toplevel, &tl_ls, NULL);
    xdg_toplevel_set_title(G.xdg_toplevel, "Lizard Files");
    xdg_toplevel_set_app_id(G.xdg_toplevel, "lizard-files");

    wl_surface_commit(G.surface);
    wl_display_flush(G.display);

    struct pollfd pfd = { .fd = wl_display_get_fd(G.display), .events = POLLIN };
    while (!G.closed) {
        while (wl_display_prepare_read(G.display) != 0) {
            wl_display_dispatch_pending(G.display);
        }
        wl_display_flush(G.display);
        if (G.needs_redraw && G.configured && !G.frame_pending) {
            wl_display_cancel_read(G.display);
            present_frame();
            continue;
        }
        if (poll(&pfd, 1, -1) > 0) {
            wl_display_read_events(G.display);
            wl_display_dispatch_pending(G.display);
        } else {
            wl_display_cancel_read(G.display);
        }
        if (G.needs_redraw && G.configured && !G.frame_pending) {
            present_frame();
        }
    }
    destroy_slot(&G.slots[0]);
    destroy_slot(&G.slots[1]);
    return 0;
}
