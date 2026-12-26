/* SPDX-License-Identifier: MIT */
/*
 * glass.h: a program's own picture on the board's HDMI display, with the
 * keyboards and mice from /dev/input. One header, no library.
 *
 * The display area (linux/drivers/rp2350/rp2350-glass.h,
 * boot/glass/src/area.rs) is SRAM that core 1 turns into the picture. A
 * program maps it through /dev/glass and draws in the framebuffer there.
 * glass_open() gives 320x200 pixels of 8 bits from a palette of 256
 * colours, doubled to 640x400, in two framebuffers: it draws in one while
 * core 1 shows the other, and glass_present() flips them. It needs a core 1
 * that knows 8-bit pixels (RP_GLASS_FEATURE_DEPTH8).
 *
 * glass_open_format() also offers GLASS_640x480x1 with two framebuffers,
 * 80 bytes per row, bit 7 first, palette entries 0 and 1 (FEATURE_DEPTH1).
 * GLASS_640x480x2 also flips, with 160 bytes per row and four colours.
 * With GLASS_ALLOW_DEPTH2 a request for x1 can return x2 on older stubs.
 * Check g.format before filling the palette and drawing.
 * The following formats use a single framebuffer that
 * is drawn in while it is shown (glass_present() then only takes a new
 * palette and the console's switches):
 *
 *     GLASS_640x480x4   640x480, 4 bits a pixel (the leftmost in a byte's
 *                       top half) from a palette of 16
 *     GLASS_320x240x8   320x240, a byte a pixel from 256, doubled to fill
 *                       640x480 (RP_GLASS_FEATURE_TALL8)
 *
 * GLASS_KEEP_SIGNALS leaves SIGINT, SIGTERM and SIGHUP to the program,
 * whose own handler should call glass_restore_() (it is safe in one).
 *
 * The console. The program takes the console it runs on (/dev/ttyN, or the
 * one whose glassterm runs it, as crystalx does: extras/glassterm), or
 * console $GLASS_VT: graphics mode, its keyboard off as text (keys come
 * from /dev/input), told of switches (VT_PROCESS). Switched away from, the
 * area becomes the console's text: the picture is kept in memory and drawn
 * in there until the console is switched back to. Alt-Fn shows console n,
 * as on a text console. glass_close() puts the console back as it was and
 * gives it back to its glassterm; if the program dies, the display's
 * driver puts the console back to text (RP_GLASS_CLAIM).
 *
 *     struct glass g;
 *     if (glass_open(&g) < 0) ...           (says why on stderr)
 *     uint8_t *px = glass_canvas(&g);       (320x200 bytes, row by row)
 *     glass_palette(&g, rgb);               (768 bytes: r, g, b for each)
 *     for (;;) {
 *         struct glass_event ev;
 *         while (glass_event(&g, &ev)) ...  (EV_KEY codes from linux/input.h)
 *         ... draw in px ...
 *         px = glass_present(&g);           (the next canvas, the same picture)
 *     }
 *     glass_close(&g);
 */
#ifndef RP2350_GLASS_LIB_H
#define RP2350_GLASS_LIB_H

#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

#define GLASS_W         320
#define GLASS_H         200
#define GLASS_BYTES     (GLASS_W * GLASS_H)

/* glass_open_format()'s formats: the area's format word, depth | 320 wide
 * << 8 | 240 high << 9 */
#define GLASS_320x200x8 (8 | 1u << 8)
#define GLASS_320x240x8 (8 | 1u << 8 | 1u << 9)
#define GLASS_640x480x4 4u
#define GLASS_640x480x2 2u
#define GLASS_640x480x1 1u
/* and its flags */
#define GLASS_KEEP_SIGNALS 1
#define GLASS_ALLOW_DEPTH2 2

/* the display area (rp2350-glass.h) */
#define GLASS_MAP_      0x25940
#define GLASS_MAGIC_    0x53414c47      /* "GLAS" */
#define GLASS_VERSION_  4
#define GLASS_VERSION_OFF_   0x004
#define GLASS_SIZE_OFF_      0x008
#define GLASS_FEATURES_OFF_  0x018
#define GLASS_SHOWN_AT_OFF_  0x01c
#define GLASS_OWNER_OFF_     0x020
#define GLASS_FB_FORMAT_OFF_ 0x03c
#define GLASS_SHOW_AT_OFF_   0x040
#define GLASS_POINTER_OFF_   0x048
#define GLASS_FB_            0x100
#define GLASS_PALETTE_OFF_   0x0a0
#define GLASS_PALETTE8_      0x25700
#define GLASS_OWNER_FB_      2
#define GLASS_FEATURE_FLIP_   (1u << 0)
#define GLASS_FEATURE_DEPTH8_ (1u << 3)
#define GLASS_FEATURE_TALL8_  (1u << 4)
#define GLASS_FEATURE_DEPTH1_ (1u << 5)
#define GLASS_CLAIM_    0x40044702      /* RP_GLASS_CLAIM, _IOW('G', 2, int) */
#define GLASS_EVIOCGKEY16_ 0x80104518u  /* EVIOCGKEY(16): keycodes 0..127 */

/* linux/kd.h, linux/vt.h */
#define GLASS_KDSETMODE_   0x4B3A
#define GLASS_KDGKBMODE_   0x4B44
#define GLASS_KDSKBMODE_   0x4B45
#define GLASS_VT_SETMODE_  0x5602
#define GLASS_VT_GETSTATE_ 0x5603
#define GLASS_VT_RELDISP_  0x5605
#define GLASS_VT_ACTIVATE_ 0x5606

struct glass_vtmode_ {
    char mode, waitv;
    short relsig, acqsig, frsig;
};
struct glass_vtstat_ {
    unsigned short v_active, v_signal, v_state;
};

#define GLASS_INPUTS_ 8

struct glass {
    volatile uint32_t *area;
    int fd, tty, vt, kbmode;
    int glassterm;              /* the console's glassterm's pid, or 0 */
    int active;                 /* the console on view, the display ours */
    int back;                   /* the framebuffer drawn in, 0 or 1 */
    uint8_t *away;              /* the picture while the display isn't ours */
    uint32_t pal[128];          /* the palette as the area has it */
    int in[GLASS_INPUTS_], nin;
    int alt;                    /* the Alt keys held (bits 0, 1) */
    int pal_new;                /* pal changed: for the next glass_present */
    uint32_t format;            /* the area's format word (GLASS_320x200x8...) */
    int width, height, stride;  /* the framebuffer's pixels, and a row's bytes */
    int bytes;                  /* a framebuffer's */
    int flips;                  /* two framebuffers, flipped between */
    void (*on_switch)(int active); /* optional: called on VT switch away (0) / back (1) */
    volatile sig_atomic_t *quit;   /* optional: GLASS_KEEP_SIGNALS quit flag */
};

/* An input event (linux/input.h's, without its time). */
struct glass_event {
    uint16_t type, code;
    int32_t value;
};

/* What was written to the area before is there before what comes after,
 * for core 1. tcc doesn't move memory accesses, and the M33 keeps its
 * stores to SRAM in order. */
#ifdef __TINYC__
#define glass_barrier_() ((void)0)
#else
#define glass_barrier_() __sync_synchronize()
#endif

static volatile sig_atomic_t glass_release_, glass_acquire_;
static struct glass *glass_open_;

static inline uint32_t glass_rd_(struct glass *g, unsigned off)
{
    return g->area[off / 4];
}

static inline void glass_wr_(struct glass *g, unsigned off, uint32_t v)
{
    g->area[off / 4] = v;
}

static inline uint8_t *glass_fb_(struct glass *g, int k)
{
    return (uint8_t *)g->area + GLASS_FB_ + k * g->bytes;
}

static inline void glass_sleep_ms_(int ms)
{
    struct timespec t = { 0, ms * 1000000L };

    nanosleep(&t, NULL);
}

static inline void glass_on_signal_(int sig)
{
    if (sig == SIGUSR1)
        glass_release_ = 1;
    else
        glass_acquire_ = 1;
}

/* The glassterm on console vt, if one runs there: its /run/glassterm.N
 * says "PID PTY on|off" (off once it has let go of the display). */
static inline int glass_glassterm_(int vt, int *off)
{
    char path[32], pts[64], state[8] = "";
    int pid = 0;
    FILE *f;

    snprintf(path, sizeof path, "/run/glassterm.%d", vt);
    f = fopen(path, "r");
    if (f == NULL)
        return 0;
    if (fscanf(f, "%d %63s %7s", &pid, pts, state) < 2 || pid <= 0 || kill(pid, 0) != 0)
        pid = 0;
    fclose(f);
    if (off != NULL)
        *off = strcmp(state, "off") == 0;
    return pid;
}

/* The console this program is on: $GLASS_VT, /dev/ttyN, or the one whose
 * glassterm has its terminal. 0 if none. */
static inline int glass_vt_(void)
{
    const char *e = getenv("GLASS_VT"), *tty = ttyname(0);

    if (e != NULL && atoi(e) > 0)
        return atoi(e);
    if (tty == NULL)
        return 0;
    if (strncmp(tty, "/dev/tty", 8) == 0 && atoi(tty + 8) > 0)
        return atoi(tty + 8);
    for (int n = 1; n < 64; n++) {
        char path[32], pts[64];
        int pid;
        FILE *f;

        snprintf(path, sizeof path, "/run/glassterm.%d", n);
        f = fopen(path, "r");
        if (f == NULL)
            continue;
        if (fscanf(f, "%d %63s", &pid, pts) == 2 && strcmp(pts, tty) == 0 && kill(pid, 0) == 0) {
            fclose(f);
            return n;
        }
        fclose(f);
    }
    return 0;
}

/* The palette, as pal has it, into the area: 256 colours for 8-bit
 * pixels, else 16. */
static inline void glass_put_palette_(struct glass *g)
{
    int eight = (g->format & 0xff) == 8;

    for (int i = 0; i < (eight ? 128 : 8); i++)
        glass_wr_(g, (eight ? GLASS_PALETTE8_ : GLASS_PALETTE_OFF_) + 4 * i, g->pal[i]);
}

static inline void glass_inputs_close_(struct glass *g)
{
    for (int i = 0; i < g->nin; i++)
        close(g->in[i]);
    g->nin = 0;
    g->alt = 0;
}

static inline void glass_inputs_open_(struct glass *g)
{
    DIR *dir;
    struct dirent *de;

    glass_inputs_close_(g);
    dir = opendir("/dev/input");
    while (dir != NULL && (de = readdir(dir)) != NULL && g->nin < GLASS_INPUTS_) {
        char p[300];
        uint8_t bits[16];
        int fd;

        if (strncmp(de->d_name, "event", 5) != 0)
            continue;
        snprintf(p, sizeof p, "/dev/input/%s", de->d_name);
        fd = open(p, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
        if (fd < 0)
            continue;
        memset(bits, 0, sizeof bits);
        if (ioctl(fd, GLASS_EVIOCGKEY16_, bits) >= 0) {
            if ((bits[56 / 8] >> (56 % 8)) & 1)
                g->alt |= 1;
            if ((bits[100 / 8] >> (100 % 8)) & 1)
                g->alt |= 2;
        }
        g->in[g->nin++] = fd;
    }
    if (dir != NULL)
        closedir(dir);
}

/* The display ours: the format, the palette, the picture in each
 * framebuffer (the first shown), then the owner word. */
static inline void glass_take_(struct glass *g)
{
    glass_wr_(g, GLASS_FB_FORMAT_OFF_, g->format);
    glass_put_palette_(g);
    glass_wr_(g, GLASS_SHOW_AT_OFF_, 0);
    glass_wr_(g, GLASS_POINTER_OFF_, 0);
    memcpy(glass_fb_(g, 0), g->away, g->bytes);
    if (g->flips)
        memcpy(glass_fb_(g, 1), g->away, g->bytes);
    glass_barrier_();
    glass_wr_(g, GLASS_OWNER_OFF_, GLASS_OWNER_FB_);
    g->back = g->flips;
    g->active = 1;
    g->pal_new = 0;
    if (g->tty >= 0)
        glass_inputs_open_(g);
}

/* Switched away from: the picture kept, input devices closed so events on
 * other consoles never wake (and swap in) a background program. */
static inline void glass_away_(struct glass *g)
{
    memcpy(g->away, glass_fb_(g, g->back), g->bytes);
    glass_inputs_close_(g);
    g->active = 0;
}

/* Sleep with zero CPU until switched back to (SIGUSR2) or a caller's quit
 * flag is set by a termination signal under GLASS_KEEP_SIGNALS. */
static inline void glass_wait_acquire_(struct glass *g)
{
    sigset_t block, old;

    sigemptyset(&block);
    sigaddset(&block, SIGUSR1);
    sigaddset(&block, SIGUSR2);
    sigaddset(&block, SIGINT);
    sigaddset(&block, SIGTERM);
    sigaddset(&block, SIGHUP);
    sigprocmask(SIG_BLOCK, &block, &old);
    while (!glass_acquire_ && (!g->quit || !*g->quit))
        sigsuspend(&old);
    sigprocmask(SIG_SETMASK, &old, NULL);
}

/* Switches asked for since the last call, done. When switched away from,
 * sleeps until switched back so the program uses no CPU and stays cleanly
 * swapped out while another console is on view. */
static inline void glass_switches_(struct glass *g)
{
    if (glass_release_) {
        glass_release_ = 0;
        if (g->active) {
            glass_away_(g);
            if (g->on_switch)
                g->on_switch(0);
        }
        ioctl(g->tty, GLASS_VT_RELDISP_, 1);
    }
    if (!g->active && !glass_acquire_ && g->tty >= 0)
        glass_wait_acquire_(g);
    if (glass_acquire_) {
        glass_acquire_ = 0;
        ioctl(g->tty, GLASS_VT_RELDISP_, 2);    /* VT_ACKACQ */
        if (!g->active) {
            glass_take_(g);
            if (g->on_switch)
                g->on_switch(1);
        }
    }
}

/* Where to draw: g->height rows of g->stride bytes. With two framebuffers
 * it changes at each glass_present() (and holds the picture last
 * presented); with one it is what is shown. */
static inline uint8_t *glass_canvas(struct glass *g)
{
    return g->active ? glass_fb_(g, g->back) : g->away;
}

/*
 * What was drawn in the canvas shown, from core 1's next frame, with the
 * palette last given: then copied to the other framebuffer, which is the
 * next canvas (returned). Waits for that frame (1/60 s at most, normally),
 * so the picture never tears; if core 1 hasn't shown it within 100 ms the
 * canvas stays the same, not copied over a picture that may be on the
 * screen. Also where the console's switches are done.
 */
static inline uint8_t *glass_present(struct glass *g)
{
    if (g->active && !g->flips) {
        /* one framebuffer, drawn in as it is shown: only the palette */
        if (g->pal_new) {
            glass_barrier_();
            glass_put_palette_(g);
            g->pal_new = 0;
        }
    } else if (g->active) {
        unsigned at = g->back * g->bytes;
        int i;

        glass_barrier_();
        if (g->pal_new) {
            /* with the picture it was given for, not before */
            glass_put_palette_(g);
            g->pal_new = 0;
        }
        glass_wr_(g, GLASS_SHOW_AT_OFF_, at);
        for (i = 0; i < 100 && glass_rd_(g, GLASS_SHOWN_AT_OFF_) != at; i++)
            glass_sleep_ms_(1);
        if (i < 100) {
            memcpy(glass_fb_(g, !g->back), glass_fb_(g, g->back), g->bytes);
            g->back = !g->back;
        }
    }
    glass_switches_(g);
    return glass_canvas(g);
}

/* The palette: r, g, b for each colour (2, 4, 16 or 256 entries according
 * to the pixel depth), 0-255 each. Shown with the
 * next glass_present's picture. */
static inline void glass_palette(struct glass *g, const uint8_t *rgb)
{
    int n = 1 << (g->format & 0xff);

    for (int i = 0; i < n; i++) {
        const uint8_t *c = rgb + 3 * i;
        uint32_t v = (uint32_t)(c[0] >> 3) << 11 | (uint32_t)(c[1] >> 2) << 5 | c[2] >> 3;

        if (i & 1)
            g->pal[i / 2] = (g->pal[i / 2] & 0xffff) | v << 16;
        else
            g->pal[i / 2] = (g->pal[i / 2] & 0xffff0000u) | v;
    }
    g->pal_new = 1;
}

/*
 * The next input event, if there is one: 1 and *ev, else 0. Keys and
 * buttons are EV_KEY (value 1 down, 0 up, 2 repeat), mouse motion EV_REL.
 * Events while the display isn't ours (typed on another console) are
 * dropped. Alt-Fn shows console n, and isn't returned.
 */
static inline int glass_event(struct glass *g, struct glass_event *ev)
{
    for (int i = 0; i < g->nin; i++) {
        unsigned char b[16];

        while (read(g->in[i], b, sizeof b) == (ssize_t)sizeof b) {
            memcpy(&ev->type, b + 8, 2);
            memcpy(&ev->code, b + 10, 2);
            memcpy(&ev->value, b + 12, 4);
            /* Alt is followed on other consoles too, or one let go
             * there would still be held here */
            if (ev->type == 1 && (ev->code == 56 || ev->code == 100)) {
                int bit = ev->code == 56 ? 1 : 2;

                g->alt = ev->value ? g->alt | bit : g->alt & ~bit;
            }
            if (!g->active)
                continue;
            if (ev->type == 1 && ev->value == 1 && g->alt &&
                ((ev->code >= 59 && ev->code <= 68) || ev->code == 87 || ev->code == 88)) {
                int n = ev->code <= 68 ? ev->code - 58 : ev->code - 76;

                if (n != g->vt)
                    ioctl(g->tty, GLASS_VT_ACTIVATE_, n);
                continue;
            }
            return 1;
        }
    }
    return 0;
}

/* The console back as it was, and to its glassterm, with calls safe in
 * a signal handler only. */
static inline void glass_restore_(struct glass *g)
{
    struct glass_vtmode_ m;

    if (g == NULL || g->fd < 0)
        return;
    memset(&m, 0, sizeof m);            /* VT_AUTO */
    ioctl(g->tty, GLASS_VT_SETMODE_, &m);
    ioctl(g->tty, GLASS_KDSKBMODE_, g->kbmode);
    ioctl(g->tty, GLASS_KDSETMODE_, 0); /* KD_TEXT: the console's text back */
    /* /dev/glass closed before glassterm takes the console: its last close
     * puts a claimed console in graphics mode back to text, which would
     * undo glassterm's taking it */
    munmap((void *)g->area, GLASS_MAP_);
    close(g->fd);
    g->fd = -1;
    for (int i = 0; i < g->nin; i++)
        close(g->in[i]);
    g->nin = 0;
    close(g->tty);
    if (g->glassterm > 0)
        kill(g->glassterm, SIGUSR2);
}

/* The console back as it was, and to its glassterm. Idempotent; also
 * run at exit. */
static inline void glass_close(struct glass *g)
{
    if (g == NULL)
        return;
    glass_restore_(g);
    free(g->away);
    g->away = NULL;
}

static inline void glass_atexit_(void)
{
    glass_close(glass_open_);
}

static inline void glass_on_end_(int sig)
{
    (void)sig;
    glass_restore_(glass_open_);        /* not exit(): it may be mid-malloc */
    _exit(1);
}

/* g's format: its sizes (format, width, height, stride, bytes, flips).
 * 0, or -1 having said why. */
static inline int glass_format_(struct glass *g, uint32_t format)
{
    switch (format) {
    case GLASS_320x200x8:
        g->width = 320, g->height = 200, g->flips = 1;
        break;
    case GLASS_320x240x8:
        g->width = 320, g->height = 240, g->flips = 0;
        break;
    case GLASS_640x480x1:
    case GLASS_640x480x2:
        g->width = 640, g->height = 480, g->flips = 1;
        break;
    case GLASS_640x480x4:
        g->width = 640, g->height = 480, g->flips = 0;
        break;
    default:
        fprintf(stderr, "glass: no format %#x\n", (unsigned)format);
        return -1;
    }
    g->format = format;
    g->stride = g->width * (int)(format & 0xff) / 8;
    g->bytes = g->stride * g->height;
    return 0;
}

/* Whether the display (mapped) can show g's format: core 1's features
 * and the mode's size. 0, or -1 having said why. */
static inline int glass_can_show_(struct glass *g)
{
    uint32_t need = 0, size = glass_rd_(g, GLASS_SIZE_OFF_);
    unsigned min_h = g->height == 200 ? 400 : 480;

    if (g->format == GLASS_640x480x1)
        need |= GLASS_FEATURE_DEPTH1_;
    if ((g->format & 0xff) == 8)
        need |= GLASS_FEATURE_DEPTH8_;
    if (g->flips)
        need |= GLASS_FEATURE_FLIP_;
    if (g->format & 1u << 9)
        need |= GLASS_FEATURE_TALL8_;
    if ((glass_rd_(g, GLASS_FEATURES_OFF_) & need) != need) {
        fprintf(stderr, "glass: the display's core 1 can't show %dx%d with %u-bit pixels"
                " (an older boot stub)\n", g->width, g->height, (unsigned)(g->format & 0xff));
        return -1;
    }
    if ((size & 0xffff) < 640 || (size >> 16) < min_h) {
        fprintf(stderr, "glass: the display's mode is %ux%u, too small for 640x%u\n",
                (unsigned)(size & 0xffff), (unsigned)(size >> 16), min_h);
        return -1;
    }
    return 0;
}

/* The display, held, in another format (glass_open_format's), the
 * picture black and the palette as it was. 0, or -1 having said why (it
 * is then as it was). */
static inline int glass_reformat(struct glass *g, uint32_t format)
{
    struct glass old = *g;
    uint8_t *away;

    if (glass_format_(g, format) < 0 || glass_can_show_(g) < 0 ||
        (away = calloc(1, g->bytes)) == NULL) {
        *g = old;
        return -1;
    }
    free(g->away);
    g->away = away;
    if (g->active)
        glass_take_(g);                 /* core 1 takes the format at a frame's start */
    return 0;
}

static inline int glass_select_format_(struct glass *g, int flags)
{
    if ((flags & GLASS_ALLOW_DEPTH2) && g->format == GLASS_640x480x1 &&
        !(glass_rd_(g, GLASS_FEATURES_OFF_) & GLASS_FEATURE_DEPTH1_))
        glass_format_(g, GLASS_640x480x2);
    return glass_can_show_(g);
}

/* The display and the console in format (GLASS_640x480x4...), the
 * picture black. Flags may include GLASS_KEEP_SIGNALS and GLASS_ALLOW_DEPTH2.
 * 0, or -1 having said why on stderr. */
static inline int glass_open_format(struct glass *g, uint32_t format, int flags)
{
    struct glass_vtmode_ m;
    struct glass_vtstat_ st;
    struct sigaction sa;
    char path[32];
    int off;

    memset(g, 0, sizeof *g);
    g->fd = g->tty = -1;
    if (glass_format_(g, format) < 0)
        return -1;
    g->vt = glass_vt_();
    if (g->vt <= 0) {
        fprintf(stderr, "glass: not on a console of the HDMI display (or set GLASS_VT=N)\n");
        return -1;
    }
    g->fd = open("/dev/glass", O_RDWR | O_CLOEXEC);
    if (g->fd < 0) {
        fprintf(stderr, "glass: /dev/glass: %s (is the HDMI display on?)\n", strerror(errno));
        return -1;
    }
    g->area = mmap(NULL, GLASS_MAP_, PROT_READ | PROT_WRITE, MAP_SHARED, g->fd, 0);
    if (g->area == MAP_FAILED) {
        fprintf(stderr, "glass: /dev/glass: mmap: %s\n", strerror(errno));
        goto fail_fd;
    }
    if (g->area[0] != GLASS_MAGIC_ || glass_rd_(g, GLASS_VERSION_OFF_) != GLASS_VERSION_) {
        fprintf(stderr, "glass: /dev/glass: version %u, not %u\n",
                (unsigned)glass_rd_(g, GLASS_VERSION_OFF_), GLASS_VERSION_);
        goto fail_map;
    }
    if (glass_select_format_(g, flags) < 0)
        goto fail_map;
    g->away = calloc(1, g->bytes);
    snprintf(path, sizeof path, "/dev/tty%d", g->vt);
    g->tty = open(path, O_RDWR | O_CLOEXEC);
    if (g->away == NULL || g->tty < 0) {
        fprintf(stderr, "glass: %s: %s\n", path, g->away == NULL ? "out of memory" : strerror(errno));
        if (g->tty >= 0)
            goto fail_tty;
        goto fail_map;
    }
    if (ioctl(g->tty, GLASS_KDGKBMODE_, &g->kbmode) < 0) {
        fprintf(stderr, "glass: %s isn't a console\n", path);
        goto fail_tty;
    }
    /* a glassterm on the console lets go of the display as for a switch
     * away (SIGUSR1), and has it back at the end (SIGUSR2) */
    g->glassterm = glass_glassterm_(g->vt, NULL);
    if (g->glassterm > 0) {
        kill(g->glassterm, SIGUSR1);
        for (int i = 0; i < 100; i++) {
            if (glass_glassterm_(g->vt, &off) != g->glassterm || off)
                break;
            glass_sleep_ms_(10);
        }
    }
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = glass_on_signal_;
    sa.sa_flags = SA_RESTART;
    sigaction(SIGUSR1, &sa, NULL);
    sigaction(SIGUSR2, &sa, NULL);
    memset(&m, 0, sizeof m);
    m.mode = 1;                         /* VT_PROCESS */
    m.relsig = SIGUSR1;
    m.acqsig = SIGUSR2;
    if (ioctl(g->tty, GLASS_VT_SETMODE_, &m) < 0) {
        fprintf(stderr, "glass: VT_SETMODE: %s\n", strerror(errno));
        if (g->glassterm > 0)
            kill(g->glassterm, SIGUSR2);
        goto fail_tty;
    }
    ioctl(g->fd, GLASS_CLAIM_, g->vt);
    ioctl(g->tty, GLASS_KDSETMODE_, 1); /* KD_GRAPHICS */
    ioctl(g->tty, GLASS_KDSKBMODE_, 4); /* K_OFF */
    glass_open_ = g;
    atexit(glass_atexit_);
    if (!(flags & GLASS_KEEP_SIGNALS)) {
        sa.sa_handler = glass_on_end_;
        sa.sa_flags = 0;
        sigaction(SIGINT, &sa, NULL);
        sigaction(SIGTERM, &sa, NULL);
        sigaction(SIGHUP, &sa, NULL);
    }

    if (ioctl(g->tty, GLASS_VT_GETSTATE_, &st) == 0 && st.v_active == g->vt)
        glass_take_(g);
    return 0;

fail_tty:
    close(g->tty);
fail_map:
    free(g->away);
    g->away = NULL;
    munmap((void *)g->area, GLASS_MAP_);
fail_fd:
    close(g->fd);
    g->fd = -1;
    return -1;
}

/* Whether glass_open_format(format) could have the display: this program
 * is on one of its consoles, and the display's core 1 and mode can show
 * format. Takes nothing. 1, or 0 (having said why on stderr if the
 * display can't show it). */
static inline int glass_probe(uint32_t format)
{
    struct glass g;
    int ok;

    memset(&g, 0, sizeof g);
    if (glass_format_(&g, format) < 0 || glass_vt_() <= 0)
        return 0;
    g.fd = open("/dev/glass", O_RDWR | O_CLOEXEC);
    if (g.fd < 0)
        return 0;
    g.area = mmap(NULL, GLASS_MAP_, PROT_READ | PROT_WRITE, MAP_SHARED, g.fd, 0);
    ok = g.area != MAP_FAILED && g.area[0] == GLASS_MAGIC_ &&
         glass_rd_(&g, GLASS_VERSION_OFF_) == GLASS_VERSION_ && glass_can_show_(&g) == 0;
    if (g.area != MAP_FAILED)
        munmap((void *)g.area, GLASS_MAP_);
    close(g.fd);
    return ok;
}

/* The display and the console, 320x200 with 8-bit pixels in two
 * framebuffers, the picture black. 0, or -1 having said why on stderr. */
static inline int glass_open(struct glass *g)
{
    return glass_open_format(g, GLASS_320x200x8, 0);
}

#endif
