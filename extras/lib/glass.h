/* SPDX-License-Identifier: MIT */
/*
 * glass.h: a program's own picture on the board's HDMI display, 320x200
 * pixels of 8 bits from a palette of 256 colours, doubled to 640x400; with
 * the keyboards and mice from /dev/input. One header, no library.
 *
 * The display area (linux/drivers/rp2350/rp2350-glass.h,
 * boot/glass/src/area.rs) is SRAM that core 1 turns into the picture. A
 * program maps it through /dev/glass and has two 320x200 framebuffers in
 * it: it draws in one while core 1 shows the other, and glass_present()
 * flips them. It needs a core 1 that knows 8-bit pixels
 * (RP_GLASS_FEATURE_DEPTH8).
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
#define GLASS_PALETTE8_      0x25700
#define GLASS_OWNER_FB_      2
#define GLASS_FEATURE_FLIP_   (1u << 0)
#define GLASS_FEATURE_DEPTH8_ (1u << 3)
#define GLASS_CLAIM_    0x40044702      /* RP_GLASS_CLAIM, _IOW('G', 2, int) */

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

static uint32_t glass_rd_(struct glass *g, unsigned off)
{
    return g->area[off / 4];
}

static void glass_wr_(struct glass *g, unsigned off, uint32_t v)
{
    g->area[off / 4] = v;
}

static uint8_t *glass_fb_(struct glass *g, int k)
{
    return (uint8_t *)g->area + GLASS_FB_ + k * GLASS_BYTES;
}

static void glass_sleep_ms_(int ms)
{
    struct timespec t = { 0, ms * 1000000L };

    nanosleep(&t, NULL);
}

static void glass_on_signal_(int sig)
{
    if (sig == SIGUSR1)
        glass_release_ = 1;
    else
        glass_acquire_ = 1;
}

/* The glassterm on console vt, if one runs there: its /run/glassterm.N
 * says "PID PTY on|off" (off once it has let go of the display). */
static int glass_glassterm_(int vt, int *off)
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
static int glass_vt_(void)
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

/* The display ours: the format, the palette, the picture in both
 * framebuffers (the first shown), then the owner word. */
static void glass_take_(struct glass *g)
{
    glass_wr_(g, GLASS_FB_FORMAT_OFF_, 8 | 1u << 8);
    for (int i = 0; i < 128; i++)
        glass_wr_(g, GLASS_PALETTE8_ + 4 * i, g->pal[i]);
    glass_wr_(g, GLASS_SHOW_AT_OFF_, 0);
    glass_wr_(g, GLASS_POINTER_OFF_, 0);
    memcpy(glass_fb_(g, 0), g->away, GLASS_BYTES);
    memcpy(glass_fb_(g, 1), g->away, GLASS_BYTES);
    glass_barrier_();
    glass_wr_(g, GLASS_OWNER_OFF_, GLASS_OWNER_FB_);
    g->back = 1;
    g->active = 1;
    g->pal_new = 0;
    g->alt = 0;                         /* held when we left, perhaps */
}

/* Switched away from: the picture kept, the console let go. */
static void glass_away_(struct glass *g)
{
    memcpy(g->away, glass_fb_(g, g->back), GLASS_BYTES);
    g->active = 0;
}

/* Switches asked for since the last call, done. */
static void glass_switches_(struct glass *g)
{
    if (glass_release_) {
        glass_release_ = 0;
        if (g->active)
            glass_away_(g);
        ioctl(g->tty, GLASS_VT_RELDISP_, 1);
    }
    if (glass_acquire_) {
        glass_acquire_ = 0;
        ioctl(g->tty, GLASS_VT_RELDISP_, 2);    /* VT_ACKACQ */
        if (!g->active)
            glass_take_(g);
    }
}

/* Where to draw: 320x200 bytes, row by row. It changes at each
 * glass_present() (and holds the picture last presented). */
static uint8_t *glass_canvas(struct glass *g)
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
static uint8_t *glass_present(struct glass *g)
{
    if (g->active) {
        unsigned at = g->back * GLASS_BYTES;
        int i;

        glass_barrier_();
        if (g->pal_new) {
            /* with the picture it was given for, not before */
            for (i = 0; i < 128; i++)
                glass_wr_(g, GLASS_PALETTE8_ + 4 * i, g->pal[i]);
            g->pal_new = 0;
        }
        glass_wr_(g, GLASS_SHOW_AT_OFF_, at);
        for (i = 0; i < 100 && glass_rd_(g, GLASS_SHOWN_AT_OFF_) != at; i++)
            glass_sleep_ms_(1);
        if (i < 100) {
            memcpy(glass_fb_(g, !g->back), glass_fb_(g, g->back), GLASS_BYTES);
            g->back = !g->back;
        }
    }
    glass_switches_(g);
    return glass_canvas(g);
}

/* The palette: r, g, b for each of the 256 colours, 0-255 each. Shown
 * with the next glass_present's picture. */
static void glass_palette(struct glass *g, const uint8_t *rgb)
{
    for (int i = 0; i < 256; i++) {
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
static int glass_event(struct glass *g, struct glass_event *ev)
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
static void glass_restore_(struct glass *g)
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
static void glass_close(struct glass *g)
{
    if (g == NULL)
        return;
    glass_restore_(g);
    free(g->away);
    g->away = NULL;
}

static void glass_atexit_(void)
{
    glass_close(glass_open_);
}

static void glass_on_end_(int sig)
{
    (void)sig;
    glass_restore_(glass_open_);        /* not exit(): it may be mid-malloc */
    _exit(1);
}

/* The display and the console, the picture black. 0, or -1 having said
 * why on stderr. */
static int glass_open(struct glass *g)
{
    struct glass_vtmode_ m;
    struct glass_vtstat_ st;
    struct sigaction sa;
    char path[32];
    DIR *dir;
    struct dirent *de;
    uint32_t size;
    int off;

    memset(g, 0, sizeof *g);
    g->fd = g->tty = -1;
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
    if (!(glass_rd_(g, GLASS_FEATURES_OFF_) & GLASS_FEATURE_DEPTH8_) ||
        !(glass_rd_(g, GLASS_FEATURES_OFF_) & GLASS_FEATURE_FLIP_)) {
        fprintf(stderr, "glass: the display's core 1 has no 256-colour framebuffer"
                " (an older boot stub)\n");
        goto fail_map;
    }
    size = glass_rd_(g, GLASS_SIZE_OFF_);
    if ((size & 0xffff) < 640 || (size >> 16) < 400) {
        fprintf(stderr, "glass: the display's mode is %ux%u, too small for 640x400\n",
                (unsigned)(size & 0xffff), (unsigned)(size >> 16));
        goto fail_map;
    }
    g->away = calloc(1, GLASS_BYTES);
    snprintf(path, sizeof path, "/dev/tty%d", g->vt);
    g->tty = open(path, O_RDWR | O_CLOEXEC);
    if (g->away == NULL || g->tty < 0) {
        fprintf(stderr, "glass: %s: %s\n", path, strerror(errno));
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
    sa.sa_handler = glass_on_end_;
    sa.sa_flags = 0;
    sigaction(SIGINT, &sa, NULL);
    sigaction(SIGTERM, &sa, NULL);
    sigaction(SIGHUP, &sa, NULL);

    /* every input device: the keyboards are one, the mice another */
    dir = opendir("/dev/input");
    while (dir != NULL && (de = readdir(dir)) != NULL && g->nin < GLASS_INPUTS_) {
        char p[300];
        int fd;

        if (strncmp(de->d_name, "event", 5) != 0)
            continue;
        snprintf(p, sizeof p, "/dev/input/%s", de->d_name);
        fd = open(p, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
        if (fd >= 0)
            g->in[g->nin++] = fd;
    }
    if (dir != NULL)
        closedir(dir);

    if (ioctl(g->tty, GLASS_VT_GETSTATE_, &st) == 0 && st.v_active == g->vt)
        glass_take_(g);
    return 0;

fail_tty:
    close(g->tty);
fail_map:
    free(g->away);
    munmap((void *)g->area, GLASS_MAP_);
fail_fd:
    close(g->fd);
    g->fd = -1;
    return -1;
}

#endif
