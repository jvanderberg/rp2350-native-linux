// SPDX-License-Identifier: MIT
/*
 * glass-xtear.c - a tear test through X: the whole window changes every frame.
 * The background alternates blue and yellow, a white bar moves 16 pixels a
 * frame, and the frame number is in 12 black/white blocks at the left, so
 * a frame that shows two numbers, or two colours, is a tear.
 *
 * Build:  cc -o xtear glass-xtear.c   (on the board, from tests/)
 * Run:    xtear [FRAMES]        (default 600)
 */
#define X11_TIMING
#include "../extras/lib/x11.h"

int main(int argc, char **argv)
{
    int frames = argc > 1 ? atoi(argv[1]) : 600, n;
    unsigned long long t0;

    if (x_open(NULL) < 0)
        return 1;
    x_window("xtear", 640, 480);
    t0 = xi_us();
    for (n = 0; n < frames; n++) {
        struct x_event e;
        int i, bar = (n * 16) % (x_width - 32);

        while (x_event(&e))
            if (e.type == XE_CLOSE)
                return 0;
        x_color((n & 1) ? x_rgb(255, 255, 0) : x_rgb(0, 0, 255));
        x_fill_rect(0, 0, x_width, x_height);
        x_color(x_rgb(255, 255, 255));
        x_fill_rect(bar, 0, 32, x_height);
        for (i = 0; i < 12; i++) {
            x_color((n >> (11 - i) & 1) ? x_rgb(255, 255, 255) : x_rgb(0, 0, 0));
            x_fill_rect(i * 16, 0, 16, x_height);
        }
        x_present();
        x_wait(20);
    }
    printf("xtear: %d frames, %.1f a second\n", frames, frames * 1e6 / (double)(xi_us() - t0));
    x_close();
    return 0;
}
