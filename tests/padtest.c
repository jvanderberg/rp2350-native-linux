/* SPDX-License-Identifier: MIT */
/*
 * padtest: what ../extras/lib/pad.h reads from a USB gamepad, printed on
 * each change: its name, the sticks, the analog triggers, the D-pad and
 * the buttons held (by pad.h's numbers, from 0). Runs until killed, or for
 * SECONDS if given. Plug the pad in before or while it runs.
 *
 *     cc -o padtest padtest.c && ./padtest
 */
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>

#include "../extras/lib/pad.h"

int main(int argc, char **argv)
{
    struct pad p;
    char line[256], last[256] = "";
    time_t end = argc > 1 ? time(NULL) + atoi(argv[1]) : 0;
    int was = 0;

    pad_init(&p);
    setvbuf(stdout, NULL, _IOLBF, 0);
    while (!end || time(NULL) < end) {
        int there = pad_poll(&p);

        if (there != was) {
            if (there)
                printf("pad: %s, %d buttons, %s right stick, %s hat\n", p.name, p.nbuttons,
                       pad_has_right_stick(&p) ? "a" : "no", pad_has_hat(&p) ? "a" : "no");
            else
                printf("no pad\n");
            was = there;
            last[0] = 0;
        }
        if (there) {
            uint32_t b = pad_buttons(&p);
            int n = snprintf(line, sizeof line,
                             "L %6d %6d  R %6d %6d  L2 %6d R2 %6d  D-pad %2d %2d  buttons",
                             pad_axis(&p, PAD_LX), pad_axis(&p, PAD_LY), pad_axis(&p, PAD_RX),
                             pad_axis(&p, PAD_RY), pad_axis(&p, PAD_L2_AXIS),
                             pad_axis(&p, PAD_R2_AXIS), pad_hat_x(&p), pad_hat_y(&p));

            for (int i = 0; i < 32 && n < (int)sizeof line - 4; i++)
                if (b >> i & 1)
                    n += snprintf(line + n, sizeof line - n, " %d", i);
            if (strcmp(line, last) != 0) {
                puts(line);
                strcpy(last, line);
            }
        }
        usleep(20000);
    }
    return 0;
}
