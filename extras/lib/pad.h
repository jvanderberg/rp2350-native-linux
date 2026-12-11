/* SPDX-License-Identifier: MIT */
/*
 * pad.h: a USB joystick or gamepad from /dev/input. One header, no library.
 *
 * The board's USB port (setup's "USB port: keyboards") takes HID joysticks
 * and gamepads; Linux makes each an input device of its own
 * (linux/drivers/rp2350/rp2350-kbd.c), with its axes and buttons as
 * Linux's hid-input names them. This reads the first one there is, from
 * its evdev device, and keeps its state: call pad_poll() once a frame. A
 * pad plugged in later is found within about pad_poll()'s PAD_RESCAN_
 * calls; one unplugged reads as nothing held.
 *
 *     struct pad p;
 *     pad_init(&p);
 *     for (;;) {
 *         if (pad_poll(&p)) {
 *             int x = pad_axis(&p, PAD_LX);          (-32767 left .. 32767 right)
 *             if (pad_button(&p, PAD_START)) ...
 *             if (pad_hat_y(&p) < 0) ...             (the D-pad's up)
 *         }
 *     }
 *
 * Buttons are numbered from 0 as the PAD_* names below say, which is how
 * most USB gamepads number them (DirectInput's order, the HID report's
 * button n + 1 as n): four face buttons, then L1, R1, L2, R2, Select,
 * Start and the sticks' clicks. Pads known to number their face buttons
 * otherwise are put in this order (pad_layouts_); PAD_LAYOUT in the
 * environment does it for any pad: a comma-separated list of the PAD_*
 * number of the pad's buttons 0, 1, 2... (PAD_DEBUG=1 shows these as "the
 * pad's n"), e.g. PAD_LAYOUT=3,2,1,0 for face buttons numbered top, right,
 * bottom, left. A pad whose L2 and R2 are only analog (axes that rest at their
 * minimum) has them as buttons too, pressed past half way.
 *
 * If the program reads too seldom, Linux's queue of the pad's events fills
 * (a stick's jitter fills it fast) and it drops some, saying so: then this
 * reads what is held and where the axes are, so a press or a let-go lost
 * with them doesn't leave a button stuck.
 *
 * A button pressed and let go between two pad_poll()s (a quick tap, while
 * the program was busy) still reads as held: it is let go only once a
 * pad_poll() has said it was held and PAD_MIN_HOLD_MS after its press, so
 * a program reading it now and then, or several times a frame, sees it.
 * Pressed again before then, it reads as let go for one pad_poll() and
 * then as pressed again, so a double tap is two presses.
 *
 * PAD_DEBUG=1 in the environment logs each button pressed and let go to
 * stderr, as the pad numbers it and as PAD_* does.
 *
 * Axes: the left stick is X and Y; the right stick is Z and Rz, or Rx and
 * Ry, whichever pair rests in the middle (the other pair, if any, is L2
 * and R2, which count as pressed once they have been seen let go, at
 * their minimum). The D-pad is the hat switch, or the left stick on pads
 * with no hat (pad_hat_x and pad_hat_y read it either way, as -1, 0 or 1).
 */
#ifndef RP2350_PAD_LIB_H
#define RP2350_PAD_LIB_H

#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>

/* the axes pad_axis() reads */
enum { PAD_LX, PAD_LY, PAD_RX, PAD_RY, PAD_L2_AXIS, PAD_R2_AXIS };

/* buttons, as DirectInput gamepads number them (from 0) */
enum {
    PAD_FACE_LEFT,      /* X on an Xbox layout, square on a PlayStation's */
    PAD_FACE_DOWN,      /* A, cross */
    PAD_FACE_RIGHT,     /* B, circle */
    PAD_FACE_UP,        /* Y, triangle */
    PAD_L1,
    PAD_R1,
    PAD_L2,
    PAD_R2,
    PAD_SELECT,         /* also Back, Share */
    PAD_START,
    PAD_L3,
    PAD_R3,
};

/* linux/input-event-codes.h */
#define PAD_EV_SYN_ 0
#define PAD_EV_KEY_ 1
#define PAD_SYN_DROPPED_ 3
#define PAD_EV_ABS_ 3
#define PAD_ABS_X_ 0x00
#define PAD_ABS_Y_ 0x01
#define PAD_ABS_Z_ 0x02
#define PAD_ABS_RX_ 0x03
#define PAD_ABS_RY_ 0x04
#define PAD_ABS_RZ_ 0x05
#define PAD_ABS_GAS_ 0x09
#define PAD_ABS_BRAKE_ 0x0a
#define PAD_ABS_HAT0X_ 0x10
#define PAD_ABS_HAT0Y_ 0x11
#define PAD_ABSES_ 0x20
#define PAD_BTN_JOYSTICK_ 0x120
#define PAD_BTN_GAMEPAD_ 0x130
#define PAD_BTN_TRIGGER_HAPPY_ 0x2c0
#define PAD_KEY_BYTES_ 96
/* the ioctls (asm-generic/ioctl.h: read, 'E') */
#define PAD_EVIOC_(nr, size) (2u << 30 | (unsigned)(size) << 16 | 'E' << 8 | (nr))
#define PAD_EVIOCGBIT_(ev, len) PAD_EVIOC_(0x20 + (ev), len)
#define PAD_EVIOCGABS_(abs) PAD_EVIOC_(0x40 + (abs), 24)
#define PAD_EVIOCGNAME_(len) PAD_EVIOC_(0x06, len)
#define PAD_EVIOCGID_ PAD_EVIOC_(0x02, 8)
#define PAD_EVIOCGKEY_(len) PAD_EVIOC_(0x18, len)

/* pads that number their face buttons otherwise: vendor, product, and
 * the PAD_* number of their buttons 0-3 */
static const struct {
    uint16_t vendor, product;
    signed char face[4];
} pad_layouts_[] = {
    /* DragonRise's generic pads, PlayStation-style: 1 triangle, 2 circle,
     * 3 cross, 4 square (top, right, bottom, left) */
    { 0x0079, 0x0006, { PAD_FACE_UP, PAD_FACE_RIGHT, PAD_FACE_DOWN, PAD_FACE_LEFT } },
};

/* pad_poll() calls between looks for a pad, while there is none */
#define PAD_RESCAN_ 35

/* the least time a button reads as held, from when pad_poll() saw it pressed */
#define PAD_MIN_HOLD_MS 100

struct pad {
    int fd;                     /* -1: none */
    int rescan;                 /* calls until the next look */
    char name[64];
    uint16_t vendor, product;
    signed char map[32];        /* the PAD_* number of the pad's button n */
    uint32_t raw_buttons;       /* bit n: the pad's own button n held */
    int debug;                  /* PAD_DEBUG: log the buttons to stderr */
    uint32_t has;               /* bit n: it has axis n (< PAD_ABSES_) */
    int min[PAD_ABSES_], max[PAD_ABSES_], raw[PAD_ABSES_];
    uint32_t buttons;           /* bit n: button n held */
    uint32_t letgo;             /* bit n: button n let go, not yet shown as so */
    uint32_t told;              /* bit n: a pad_poll() has said button n was held */
    uint32_t down;              /* bit n: button n held now (what the pad says) */
    uint32_t again;             /* bit n: pressed again before its let-go was shown */
    long long since[32];        /* when pad_poll() saw button n pressed (ms) */
    int nbuttons;
    int rx, ry;                 /* the right stick's axes, -1: none */
    int l2, r2;                 /* L2's and R2's axes, -1: none */
    int chosen;                 /* the stick and triggers are known (an axis moved) */
    int triggers;               /* L2 and R2 seen let go: they count as pressed */
};

static inline void pad_init(struct pad *p)
{
    memset(p, 0, sizeof *p);
    p->fd = -1;
    p->rx = p->ry = p->l2 = p->r2 = -1;
}

/* the button number (from 0) of key code `code`, or -1 */
static inline int pad_button_number_(int code)
{
    if (code >= PAD_BTN_JOYSTICK_ && code < PAD_BTN_GAMEPAD_ + 16)
        return (code - PAD_BTN_JOYSTICK_) & 15;
    if (code >= PAD_BTN_TRIGGER_HAPPY_ && code < PAD_BTN_TRIGGER_HAPPY_ + 16)
        return 16 + code - PAD_BTN_TRIGGER_HAPPY_;
    return -1;
}

static inline int pad_has_(const struct pad *p, int a)
{
    return a >= 0 && a < PAD_ABSES_ && (p->has >> a & 1);
}

/* axis `a` from -32767 to 32767 (0 if it hasn't one) */
static inline int pad_abs_(const struct pad *p, int a)
{
    long long span, v;

    if (!pad_has_(p, a) || p->max[a] <= p->min[a])
        return 0;
    span = (long long)p->max[a] - p->min[a];
    v = (long long)p->raw[a] - p->min[a];
    v = v * 65534 / span - 32767;
    return v < -32767 ? -32767 : v > 32767 ? 32767 : (int)v;
}

/* axes `x` and `y` rest in the middle (a stick, not triggers) */
static inline int pad_centred_(const struct pad *p, int x, int y)
{
    int a = pad_abs_(p, x), b = pad_abs_(p, y);

    return pad_has_(p, x) && pad_has_(p, y) && a > -16384 && a < 16384 && b > -16384 &&
           b < 16384;
}

/* axes `x` and `y` rest at their minimum (triggers let go) */
static inline int pad_low_(const struct pad *p, int x, int y)
{
    return pad_has_(p, x) && pad_has_(p, y) && pad_abs_(p, x) < -16384 && pad_abs_(p, y) < -16384;
}

/* Which axes are the right stick and which are L2 and R2: the pair that
 * rests in the middle is the stick, the other the triggers, which rest at
 * their minimum. Linux has every axis in the middle until the pad's first
 * report, so the choice is made again after each read until an axis has
 * moved. The triggers count as pressed only once they have been seen let
 * go: a pair that rests in the middle (a pad with two such pairs) would
 * read as half pressed. */
static inline void pad_axes_(struct pad *p, int moved)
{
    if (!p->chosen) {
        p->chosen = moved;
        p->rx = p->ry = p->l2 = p->r2 = -1;
        if (pad_centred_(p, PAD_ABS_Z_, PAD_ABS_RZ_)) {
            p->rx = PAD_ABS_Z_;
            p->ry = PAD_ABS_RZ_;
            if (pad_has_(p, PAD_ABS_RX_) && pad_has_(p, PAD_ABS_RY_)) {
                p->l2 = PAD_ABS_RX_;
                p->r2 = PAD_ABS_RY_;
            }
        } else if (pad_centred_(p, PAD_ABS_RX_, PAD_ABS_RY_)) {
            p->rx = PAD_ABS_RX_;
            p->ry = PAD_ABS_RY_;
            if (pad_has_(p, PAD_ABS_Z_) && pad_has_(p, PAD_ABS_RZ_)) {
                p->l2 = PAD_ABS_Z_;
                p->r2 = PAD_ABS_RZ_;
            }
        }
        if (pad_has_(p, PAD_ABS_BRAKE_) && pad_has_(p, PAD_ABS_GAS_)) {
            p->l2 = PAD_ABS_BRAKE_;
            p->r2 = PAD_ABS_GAS_;
        }
    }
    if (!p->triggers)
        p->triggers = p->l2 >= 0 && pad_low_(p, p->l2, p->r2);
}

/* reads what is held and where the axes are now (at the start, and when
 * Linux dropped events) */
static inline void pad_sync_(struct pad *p)
{
    unsigned char keys[PAD_KEY_BYTES_];
    int i;

    memset(keys, 0, sizeof keys);
    if (ioctl(p->fd, PAD_EVIOCGKEY_(sizeof keys), keys) >= 0) {
        p->raw_buttons = 0;
        p->buttons = 0;
        for (i = 0; i < 8 * PAD_KEY_BYTES_; i++) {
            int k = pad_button_number_(i);

            if (k >= 0 && (keys[i / 8] >> (i % 8) & 1)) {
                p->raw_buttons |= 1u << k;
                p->buttons |= 1u << p->map[k];
            }
        }
        p->down = p->buttons;
    }
    for (i = 0; i < PAD_ABSES_; i++) {
        int info[6];

        if (pad_has_(p, i) && ioctl(p->fd, PAD_EVIOCGABS_(i), info) >= 0)
            p->raw[i] = info[0];
    }
    p->letgo = 0;
    p->again = 0;
    p->told = p->buttons;
    pad_axes_(p, 0);
    if (p->debug)
        fprintf(stderr, "pad: synced, buttons %08x (the pad's %08x)\n", (unsigned)p->buttons,
                (unsigned)p->raw_buttons);
}

/* opens /dev/input/`name` if it is a joystick or gamepad: 1 if so */
static inline int pad_try_(struct pad *p, const char *name)
{
    unsigned char keys[PAD_KEY_BYTES_], abs[8];
    char path[300];
    int fd, i, n = 0;

    snprintf(path, sizeof path, "/dev/input/%s", name);
    fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0)
        return 0;
    memset(keys, 0, sizeof keys);
    memset(abs, 0, sizeof abs);
    if (ioctl(fd, PAD_EVIOCGBIT_(PAD_EV_KEY_, sizeof keys), keys) < 0)
        memset(keys, 0, sizeof keys);
    if (ioctl(fd, PAD_EVIOCGBIT_(PAD_EV_ABS_, sizeof abs), abs) < 0)
        memset(abs, 0, sizeof abs);
    for (i = 0; i < 8 * PAD_KEY_BYTES_; i++)
        if (keys[i / 8] >> (i % 8) & 1 && pad_button_number_(i) >= 0)
            n = pad_button_number_(i) + 1 > n ? pad_button_number_(i) + 1 : n;
    if (n == 0 && !(abs[PAD_ABS_X_ / 8] >> (PAD_ABS_X_ % 8) & 1)) {
        close(fd);
        return 0;
    }
    pad_init(p);
    p->fd = fd;
    p->nbuttons = n;
    for (i = 0; i < PAD_ABSES_; i++) {
        int info[6];

        if (!(abs[i / 8] >> (i % 8) & 1) || ioctl(fd, PAD_EVIOCGABS_(i), info) < 0)
            continue;
        p->has |= 1u << i;
        p->raw[i] = info[0];
        p->min[i] = info[1];
        p->max[i] = info[2];
    }
    if (ioctl(fd, PAD_EVIOCGNAME_(sizeof p->name - 1), p->name) < 0)
        strcpy(p->name, "joystick");
    {
        uint16_t id[4] = { 0, 0, 0, 0 };
        const char *env = getenv("PAD_LAYOUT");
        unsigned k;

        if (ioctl(fd, PAD_EVIOCGID_, id) == 0) {
            p->vendor = id[1];
            p->product = id[2];
        }
        p->debug = getenv("PAD_DEBUG") != NULL && *getenv("PAD_DEBUG") != 0 &&
                   strcmp(getenv("PAD_DEBUG"), "0") != 0;
        if (p->debug)
            fprintf(stderr, "pad: %s (%04x:%04x) on /dev/input/%s\n", p->name, p->vendor,
                    p->product, name);
        for (i = 0; i < 32; i++)
            p->map[i] = (signed char)i;
        for (k = 0; k < sizeof pad_layouts_ / sizeof pad_layouts_[0]; k++)
            if (pad_layouts_[k].vendor == p->vendor && pad_layouts_[k].product == p->product)
                memcpy(p->map, pad_layouts_[k].face, 4);
        for (i = 0; env != NULL && *env != 0 && i < 32; i++) {
            char *end;
            long v = strtol(env, &end, 10);

            if (end == env)
                break;
            if (v >= 0 && v < 32)
                p->map[i] = (signed char)v;
            env = *end == ',' ? end + 1 : end;
        }
    }
    pad_sync_(p);
    return 1;
}

/* the first joystick or gamepad in /dev/input: 1 if one was found */
static inline int pad_find_(struct pad *p)
{
    struct dirent *de;
    DIR *dir = opendir("/dev/input");
    int found = 0;

    while (dir != NULL && !found && (de = readdir(dir)) != NULL)
        if (strncmp(de->d_name, "event", 5) == 0)
            found = pad_try_(p, de->d_name);
    if (dir != NULL)
        closedir(dir);
    return found;
}

static inline void pad_lost_(struct pad *p)
{
    close(p->fd);
    pad_init(p);
    p->rescan = PAD_RESCAN_;
}

/* Reads what the pad has sent (and looks for one now and then while
 * there is none): 1 if there is a pad. */
static inline long long pad_ms_(void)
{
    struct timespec t;

    clock_gettime(CLOCK_MONOTONIC, &t);
    return (long long)t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

static inline int pad_poll(struct pad *p)
{
    /* a struct input_event: its time (two longs), type, code, value */
    unsigned char b[2 * sizeof(long) + 8];
    ssize_t n;
    int dropped = 0, moved = 0, i;
    long long now = pad_ms_();

    if (p->fd < 0) {
        if (p->rescan-- > 0 || !pad_find_(p)) {
            if (p->rescan < 0)
                p->rescan = PAD_RESCAN_;
            return 0;
        }
    }
    /* pressed again before the let-go was shown: shown now, the let-go
     * having been */
    for (i = 0; i < 32; i++)
        if (p->again >> i & 1 && !(p->buttons >> i & 1)) {
            p->again &= ~(1u << i);
            p->buttons |= 1u << i;
            p->told &= ~(1u << i);
            p->since[i] = now;
            if (!(p->down >> i & 1))
                p->letgo |= 1u << i;
        }
    while ((n = read(p->fd, b, sizeof b)) == (ssize_t)sizeof b) {
        uint16_t type, code;
        int32_t value;

        memcpy(&type, b + 2 * sizeof(long), 2);
        memcpy(&code, b + 2 * sizeof(long) + 2, 2);
        memcpy(&value, b + 2 * sizeof(long) + 4, 4);
        if (type == PAD_EV_KEY_) {
            int k = pad_button_number_(code);

            if (k >= 0 && value != 2) {
                int m = p->map[k];

                p->raw_buttons = value ? p->raw_buttons | 1u << k : p->raw_buttons & ~(1u << k);
                if (value) {
                    p->down |= 1u << m;
                    if (p->letgo >> m & 1) {
                        /* still shown held from a tap: shown let go
                         * first, then pressed again */
                        p->again |= 1u << m;
                    } else {
                        p->buttons |= 1u << m;
                        p->told &= ~(1u << m);
                        p->since[m] = now;
                    }
                } else {
                    p->down &= ~(1u << m);
                    p->letgo |= 1u << m;    /* below, when it may be */
                }
                if (p->debug)
                    fprintf(stderr, "pad: button %d (the pad's %d) %s\n", m, k,
                            value ? "down" : "up");
            }
        } else if (type == PAD_EV_ABS_ && code < PAD_ABSES_) {
            p->raw[code] = value;
            moved = 1;
        } else if (type == PAD_EV_SYN_ && code == PAD_SYN_DROPPED_) {
            dropped = 1;
        }
    }
    if (n < 0 && errno != EAGAIN && errno != EWOULDBLOCK) {
        /* unplugged (ENODEV) */
        if (p->debug)
            fprintf(stderr, "pad: lost (%s)\n", strerror(errno));
        pad_lost_(p);
        return 0;
    }
    if (dropped)
        pad_sync_(p);
    pad_axes_(p, moved);
    /* let go of what was told held and has been for long enough */
    for (i = 0; i < 32; i++)
        if ((p->letgo & p->told) >> i & 1 && now - p->since[i] >= PAD_MIN_HOLD_MS) {
            p->buttons &= ~(1u << i);
            p->letgo &= ~(1u << i);
        }
    p->told |= p->buttons;
    return 1;
}

/* whether there is a pad (as of the last pad_poll) */
static inline int pad_present(const struct pad *p)
{
    return p->fd >= 0;
}

/* axis `which` (PAD_LX ...) from -32767 to 32767; 0 if it hasn't one */
static inline int pad_axis(const struct pad *p, int which)
{
    switch (which) {
    case PAD_LX: return pad_abs_(p, PAD_ABS_X_);
    case PAD_LY: return pad_abs_(p, PAD_ABS_Y_);
    case PAD_RX: return pad_abs_(p, p->rx);
    case PAD_RY: return pad_abs_(p, p->ry);
    case PAD_L2_AXIS: return pad_abs_(p, p->l2);
    case PAD_R2_AXIS: return pad_abs_(p, p->r2);
    }
    return 0;
}

/* whether it has a right stick */
static inline int pad_has_right_stick(const struct pad *p)
{
    return p->rx >= 0;
}

/* whether its D-pad is a hat (or D-pad buttons), not the left stick */
static inline int pad_has_hat(const struct pad *p)
{
    return pad_has_(p, PAD_ABS_HAT0X_);
}

/* buttons held, bit n button n (with analog L2 and R2 as PAD_L2, PAD_R2) */
static inline uint32_t pad_buttons(const struct pad *p)
{
    uint32_t b = p->buttons;

    if (p->triggers && pad_abs_(p, p->l2) > 0)
        b |= 1u << PAD_L2;
    if (p->triggers && pad_abs_(p, p->r2) > 0)
        b |= 1u << PAD_R2;
    return b;
}

static inline int pad_button(const struct pad *p, int n)
{
    return n >= 0 && n < 32 && (pad_buttons(p) >> n & 1);
}

/* the D-pad, -1 left, 0, 1 right: the hat, or the left stick without one */
static inline int pad_hat_x(const struct pad *p)
{
    int v;

    if (pad_has_(p, PAD_ABS_HAT0X_))
        return p->raw[PAD_ABS_HAT0X_] < 0 ? -1 : p->raw[PAD_ABS_HAT0X_] > 0;
    v = pad_axis(p, PAD_LX);
    return v < -16384 ? -1 : v > 16384;
}

/* the D-pad, -1 up, 0, 1 down */
static inline int pad_hat_y(const struct pad *p)
{
    int v;

    if (pad_has_(p, PAD_ABS_HAT0Y_))
        return p->raw[PAD_ABS_HAT0Y_] < 0 ? -1 : p->raw[PAD_ABS_HAT0Y_] > 0;
    v = pad_axis(p, PAD_LY);
    return v < -16384 ? -1 : v > 16384;
}

#endif
