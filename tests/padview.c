/* SPDX-License-Identifier: MIT */
/*
 * padview: a USB gamepad, live, on the HDMI display: a picture of a pad
 * whose buttons light up while held (as ../extras/lib/pad.h names them),
 * whose sticks' dots follow the sticks, and whose L2 and R2 fill as far as
 * they are pressed. The frame is green while there is a pad, red while
 * there is none. Runs for SECONDS (default 600), or until Esc.
 *
 *     cc -o padview padview.c && GLASS_VT=1 ./padview
 */
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

#include "../extras/lib/glass.h"
#include "../extras/lib/pad.h"

enum { BLACK, DIM, LIT, WHITE, RED, GREEN, DOT, BAR };

static uint8_t *px;

static void rect(int x, int y, int w, int h, int c)
{
    for (int j = y; j < y + h; j++)
        for (int i = x; i < x + w; i++)
            if (i >= 0 && i < GLASS_W && j >= 0 && j < GLASS_H)
                px[j * GLASS_W + i] = (uint8_t)c;
}

static void frame(int x, int y, int w, int h, int c)
{
    rect(x, y, w, 1, c);
    rect(x, y + h - 1, w, 1, c);
    rect(x, y, 1, h, c);
    rect(x + w - 1, y, 1, h, c);
}

/* a button: lit while held, outlined */
static void button(int x, int y, int w, int h, int held)
{
    rect(x, y, w, h, held ? LIT : DIM);
    frame(x, y, w, h, WHITE);
}

/* a stick: a box, its dot, and the box lit while it is clicked */
static void stick(int x, int y, int ax, int ay, int click)
{
    int s = 50;

    rect(x, y, s, s, click ? LIT : BLACK);
    frame(x, y, s, s, WHITE);
    rect(x + s / 2, y + 1, 1, s - 2, DIM);
    rect(x + 1, y + s / 2, s - 2, 1, DIM);
    rect(x + s / 2 - 2 + ax * (s / 2 - 4) / 32767, y + s / 2 - 2 + ay * (s / 2 - 4) / 32767, 5,
         5, DOT);
}

/* an analog trigger: a bar filled as far as it is pressed */
static void bar(int x, int y, int v)
{
    rect(x, y, 50, 4, BLACK);
    rect(x, y, (v + 32767) * 50 / 65534, 4, BAR);
}

int main(int argc, char **argv)
{
    static const uint8_t pal[8 * 3] = {
        0, 0, 0,        40, 40, 48,     40, 220, 90,    230, 230, 230,
        200, 40, 40,    40, 200, 60,    255, 210, 40,   80, 140, 255,
    };
    uint8_t rgb[768];
    struct glass g;
    struct pad p;
    time_t end = time(NULL) + (argc > 1 ? atoi(argv[1]) : 600);

    if (glass_open(&g) < 0)
        return 1;
    memset(rgb, 0, sizeof rgb);
    memcpy(rgb, pal, sizeof pal);
    glass_palette(&g, rgb);
    pad_init(&p);
    px = glass_canvas(&g);
    while (time(NULL) < end) {
        struct glass_event ev;
        int there = pad_poll(&p);

        while (glass_event(&g, &ev))
            if (ev.type == 1 && ev.code == 1 && ev.value == 1)   /* Esc */
                end = 0;
        rect(0, 0, GLASS_W, GLASS_H, BLACK);
        frame(0, 0, GLASS_W, GLASS_H, there ? GREEN : RED);
        frame(1, 1, GLASS_W - 2, GLASS_H - 2, there ? GREEN : RED);
        /* shoulders: L2, L1 on the left, R2, R1 on the right */
        button(20, 12, 60, 14, pad_button(&p, PAD_L2));
        bar(25, 28, p.l2 >= 0 ? pad_axis(&p, PAD_L2_AXIS) : -32767);
        button(20, 36, 60, 14, pad_button(&p, PAD_L1));
        button(240, 12, 60, 14, pad_button(&p, PAD_R2));
        bar(245, 28, p.r2 >= 0 ? pad_axis(&p, PAD_R2_AXIS) : -32767);
        button(240, 36, 60, 14, pad_button(&p, PAD_R1));
        /* the D-pad */
        button(62, 66, 16, 16, pad_hat_y(&p) < 0);
        button(62, 98, 16, 16, pad_hat_y(&p) > 0);
        button(46, 82, 16, 16, pad_hat_x(&p) < 0);
        button(78, 82, 16, 16, pad_hat_x(&p) > 0);
        /* Select, Start */
        button(125, 86, 30, 10, pad_button(&p, PAD_SELECT));
        button(165, 86, 30, 10, pad_button(&p, PAD_START));
        /* the face buttons */
        button(242, 66, 16, 16, pad_button(&p, PAD_FACE_UP));
        button(258, 82, 16, 16, pad_button(&p, PAD_FACE_RIGHT));
        button(242, 98, 16, 16, pad_button(&p, PAD_FACE_DOWN));
        button(226, 82, 16, 16, pad_button(&p, PAD_FACE_LEFT));
        /* the sticks */
        stick(90, 130, pad_axis(&p, PAD_LX), pad_axis(&p, PAD_LY), pad_button(&p, PAD_L3));
        stick(180, 130, pad_axis(&p, PAD_RX), pad_axis(&p, PAD_RY), pad_button(&p, PAD_R3));
        /* any other button: a row of small squares, 12 to 31 */
        for (int i = 12; i < 32; i++)
            button(10 + (i - 12) * 15, 186, 12, 8, pad_button(&p, i));
        px = glass_present(&g);
    }
    glass_close(&g);
    return 0;
}
