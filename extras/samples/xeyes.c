// SPDX-License-Identifier: MIT
/*
 * xeyes.c - a pair of eyes that follow the mouse, in an X11 window.
 *
 * Build:  cc -o xeyes xeyes.c
 * Run:    DISPLAY=HOST:0 ./xeyes     (see x11.h for letting the board in)
 * Keys:   q or Escape quits, as does closing the window.
 *
 * With the X server's RENDER extension the eyes are drawn smooth, the
 * pupils placed to a fraction of a pixel; without it, as plain ellipses.
 */
#include "../lib/x11.h"

static unsigned long long isqrt(unsigned long long v)
{
    unsigned long long r = 0, bit = 1ULL << 62;

    while (bit > v)
        bit >>= 2;
    while (bit != 0) {
        if (v >= r + bit) {
            v -= r + bit;
            r = (r >> 1) + bit;
        } else {
            r >>= 1;
        }
        bit >>= 2;
    }
    return r;
}

static int smooth;                      /* the server has RENDER */

/* An ellipse centred on (cx, cy), in 16.16 fixed point. */
static void oval(x_fixed cx, x_fixed cy, x_fixed rx, x_fixed ry)
{
    if (!smooth || !x_aa_fill_ellipse(cx - rx, cy - ry, 2 * rx, 2 * ry, 255))
        x_fill_ellipse((cx - rx) >> 16, (cy - ry) >> 16, (2 * rx) >> 16, (2 * ry) >> 16);
}

/* One eye centred on (cx, cy), looking at the mouse at (mx, my): all of
 * it if `full`, else only the pupil, moved from where it was (*opx, *opy:
 * drawn over in white), so that a window drawn in directly (no back
 * buffer) never shows the eye half drawn. */
static void eye(int cx, int cy, int rx, int ry, int mx, int my, int full, x_fixed *opx, x_fixed *opy)
{
    int m = rx < ry ? rx : ry;
    int t = m / 10 + 1;                 /* outline */
    int pr = m / 3;                     /* pupil */
    long long ax = rx - t - pr - 1, ay = ry - t - pr - 1;
    long long dx = mx - cx, dy = my - cy;
    unsigned long long lhs, lim;
    x_fixed px, py;

    if (full) {
        x_color(x_rgb(0, 0, 0));
        oval(X_FX(cx), X_FX(cy), X_FX(rx), X_FX(ry));
        x_color(x_rgb(255, 255, 255));
        oval(X_FX(cx), X_FX(cy), X_FX(rx - t), X_FX(ry - t));
    }
    if (ax < 0)
        ax = 0;
    if (ay < 0)
        ay = 0;
    /* keep the pupil inside: (dx/ax)^2 + (dy/ay)^2 <= 1 */
    lhs = (unsigned long long)(dx * dx * ay * ay + dy * dy * ax * ax);
    lim = (unsigned long long)(ax * ax * ay * ay);
    px = X_FX(cx + dx);
    py = X_FX(cy + dy);
    if (lhs > lim) {                    /* on the edge, towards the mouse */
        long long s = (long long)isqrt(lim), d = (long long)isqrt(lhs);

        px = X_FX(cx) + (x_fixed)(d ? (dx << 16) * s / d : 0);
        py = X_FX(cy) + (x_fixed)(d ? (dy << 16) * s / d : 0);
    }
    if (!full && px == *opx && py == *opy)
        return;
    if (!full) {
        x_color(x_rgb(255, 255, 255));
        oval(*opx, *opy, X_FX(pr), X_FX(pr));
    }
    x_color(x_rgb(0, 0, 0));
    oval(px, py, X_FX(pr), X_FX(pr));
    *opx = px;
    *opy = py;
}

int main(int argc, char **argv)
{
    int mx = 0, my = 0, last_x = -1, last_y = -1, dirty = 1, full = 1;
    x_fixed pupil[4] = { 0, 0, 0, 0 };

    if (x_open(argc > 1 ? argv[1] : NULL) < 0)
        return 1;
    x_window("xeyes", 320, 200);
    smooth = x_has_render();
    for (;;) {
        struct x_event e;
        int rx = x_width / 4 - 4, ry = x_height / 2 - 4;

        while (x_event(&e)) {
            if (e.type == XE_CLOSE)
                return 0;
            if (e.type == XE_KEY_DOWN && (e.key == 'q' || e.key == X_KEY_ESCAPE)) {
                x_close();
                return 0;
            }
            if (e.type == XE_RESIZE)
                dirty = full = 1;
        }
        if (x_pointer(&mx, &my) && (mx != last_x || my != last_y)) {
            last_x = mx;
            last_y = my;
            dirty = 1;
        }
        if (dirty) {
            /* the background only when it all changed: each eye's white
             * covers its old pupil */
            if (full) {
                x_color(x_rgb(255, 255, 255));
                x_fill_rect(0, 0, x_width, x_height);
            }
            if (rx > 4 && ry > 4) {
                eye(x_width / 4, x_height / 2, rx, ry, mx, my, full, &pupil[0], &pupil[1]);
                eye(3 * x_width / 4, x_height / 2, rx, ry, mx, my, full, &pupil[2], &pupil[3]);
            }
            full = 0;
            x_present();
            dirty = 0;
        }
        x_wait(30);
    }
}
