/* SPDX-License-Identifier: MIT */
/*
 * screen.c: glassbrot's display, input and clock, over ../../lib/glass.h,
 * behind an API of scalars and pointers for main.rs.
 *
 * sc_stop is the flag the kernels look at before each pixel. Signals set
 * it, so rendering costs no system calls: SIGIO when a key or the mouse has
 * something (O_ASYNC on /dev/input), SIGALRM at the end of a time slice,
 * and the console's switches. A pad raises none: its stick's jitter would
 * stop every render (sc_pad() reads it, ../../lib/pad.h).
 *
 * Two 320x200 framebuffers leave 25,088 bytes of the display's SRAM before
 * the palette: sc_spare(), for the bitmaps. A switch to another console
 * loses it, and sc_lost() says so.
 *
 * Without a display (sc_open(1)) it is all in memory, for tests.
 */
#define _GNU_SOURCE
#include "../../lib/glass.h"
#include "../../lib/pad.h"
#include <poll.h>

#define SPARE (GLASS_FB_ + 2 * GLASS_BYTES)

static struct glass g;
static int headless, lost;
static uint8_t *mem;
static volatile int stop_flag;
static uint16_t ptr_x, ptr_y;
static struct pad pad = { .fd = -1 };

static void on_signal(int sig)
{
    if (sig == SIGUSR1 || sig == SIGUSR2)
        glass_on_signal_(sig);
    stop_flag = 1;
}

static void async_inputs(void)
{
    for (int i = 0; i < g.nin; i++) {
        unsigned char abs[8] = { 0 };

        if (ioctl(g.in[i], PAD_EVIOCGBIT_(PAD_EV_ABS_, sizeof abs), abs) >= 0 && (abs[0] & 1))
            continue;
        fcntl(g.in[i], F_SETOWN, getpid());
        fcntl(g.in[i], F_SETFL, fcntl(g.in[i], F_GETFL) | O_ASYNC);
    }
}

/* the framebuffer on view: glass_canvas() is the other */
uint8_t *sc_front(void)
{
    if (headless)
        return mem + (g.back ? 0 : GLASS_BYTES);
    return g.active ? glass_fb_(&g, !g.back) : g.away;
}

uint8_t *sc_back(void)
{
    if (headless)
        return mem + (g.back ? GLASS_BYTES : 0);
    return glass_canvas(&g);
}

static void on_switch(int active)
{
    if (!active) {
        /* the picture is drawn in the one on view */
        memcpy(g.away, glass_fb_(&g, !g.back), GLASS_BYTES);
    } else {
        async_inputs();
        lost = 1;
    }
}

int sc_open(int without)
{
    struct sigaction sa;

    headless = without;
    if (headless) {
        g.back = 1;
        mem = calloc(1, 2 * GLASS_BYTES + 25088);
        return mem == NULL ? -1 : 0;
    }
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = on_signal;
    sigaction(SIGIO, &sa, NULL);
    sigaction(SIGALRM, &sa, NULL);
    if (glass_open(&g) < 0)
        return -1;
    sigaction(SIGUSR1, &sa, NULL);
    sigaction(SIGUSR2, &sa, NULL);
    g.on_switch = on_switch;
    async_inputs();
    return 0;
}

void sc_close(void)
{
    if (!headless)
        glass_close(&g);
}

uint8_t *sc_spare(void)
{
    return headless ? mem + 2 * GLASS_BYTES : (uint8_t *)g.area + SPARE;
}

volatile int *sc_stop(void)
{
    return &stop_flag;
}

void sc_go(void)
{
    stop_flag = 0;
}

/* The back framebuffer on view from the next frame, and copied to the
 * other. */
void sc_flip(void)
{
    if (headless) {
        g.back = !g.back;
        memcpy(sc_back(), sc_front(), GLASS_BYTES);
    } else {
        glass_present(&g);
    }
}

/* Console switches, if any were asked for (sleeps while another console is
 * on view). 1 if the picture and the spare SRAM must be made again. */
int sc_lost(void)
{
    int l;

    if (!headless)
        glass_switches_(&g);
    l = lost;
    lost = 0;
    return l;
}

/* 768 bytes of r, g, b: shown at once */
void sc_palette(const uint8_t *rgb)
{
    if (headless)
        return;
    glass_palette(&g, rgb);
    if (g.active) {
        glass_put_palette_(&g);
        g.pal_new = 0;
    }
}

/* The next input event: 1, else 0. */
int sc_event(int *type, int *code, int *value)
{
    struct glass_event e;

    if (headless || !glass_event(&g, &e))
        return 0;
    *type = e.type;
    *code = e.code;
    *value = e.value;
    return 1;
}

/* Core 1 draws the pointer over the picture, which stays as it is. */
void sc_pointer(int x, int y, int show)
{
    static const uint16_t shape[16] = {
        0x8000, 0xc000, 0xe000, 0xf000, 0xf800, 0xfc00, 0xfe00, 0xff00,
        0xff80, 0xf800, 0xd800, 0x8c00, 0x0c00, 0x0600, 0x0600, 0,
    };

    if (headless || !g.active)
        return;
    ptr_x = x;
    ptr_y = y;
    if (show && !(glass_rd_(&g, GLASS_POINTER_OFF_) & 1)) {
        for (int r = 0; r < 16; r++) {
            uint32_t v = 0, up = r ? shape[r - 1] : 0, dn = r < 15 ? shape[r + 1] : 0;
            uint32_t in = shape[r] & (shape[r] << 1) & (shape[r] >> 1) & up & dn;

            for (int c = 0; c < 16; c++) {
                uint32_t bit = 0x8000u >> c;
                uint32_t k = in & bit ? 1 : shape[r] & bit ? 2 : 0;

                v |= k << (30 - 2 * c);
            }
            glass_wr_(&g, 0x25900 + 4 * r, v);
        }
        glass_wr_(&g, 0x04c, 0xffffu);          /* white, edged black */
    }
    glass_wr_(&g, 0x044, (uint32_t)ptr_x | (uint32_t)ptr_y << 16);
    glass_wr_(&g, GLASS_POINTER_OFF_, show ? 1 : 0);
}

unsigned sc_now_us(void)
{
    struct timespec t;

    clock_gettime(CLOCK_MONOTONIC, &t);
    return (unsigned)t.tv_sec * 1000000u + (unsigned)(t.tv_nsec / 1000);
}

/* The stop flag, set after us microseconds; 0: not. */
void sc_slice(int us)
{
    ualarm(us, 0);
}

/* Until there is input, a signal, or ms milliseconds. */
void sc_wait(int ms)
{
    struct pollfd p[GLASS_INPUTS_ + 1];
    int n = g.nin;

    for (int i = 0; i < g.nin; i++) {
        p[i].fd = g.in[i];
        p[i].events = POLLIN;
    }
    if (pad_present(&pad)) {
        p[n].fd = pad.fd;
        p[n++].events = POLLIN;
    } else if (ms > 2000) {
        ms = 2000;                      /* look for one plugged in */
        pad.rescan = 0;
    }
    if (!stop_flag)
        poll(p, n, ms);
}

/* The first pad: 1 if there is one, and in s how far right and down its
 * left stick or D-pad is, its right stick down, and its buttons (bit n:
 * PAD_* n). */
int sc_pad(int *s)
{
    if (headless || !pad_poll(&pad))
        return 0;
    s[0] = pad_axis(&pad, PAD_LX);
    s[1] = pad_axis(&pad, PAD_LY);
    if (pad_hat_x(&pad) && pad_has_hat(&pad))
        s[0] = 32767 * pad_hat_x(&pad);
    if (pad_hat_y(&pad) && pad_has_hat(&pad))
        s[1] = 32767 * pad_hat_y(&pad);
    s[2] = pad_has_right_stick(&pad) ? pad_axis(&pad, PAD_RY) : 0;
    s[3] = (int)pad_buttons(&pad);
    return 1;
}
