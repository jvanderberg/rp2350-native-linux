// SPDX-License-Identifier: MIT
//
// i_x11.c: Doom's screen, keyboard and mouse in a window on an X server
// (../lib/x11.h), the slow way round: for when the board's HDMI display
// isn't there (i_glass.c uses it then if DISPLAY is set, or always with
// -x11).
//
// The engine draws into a 320x200 buffer here, and each frame the rows
// that changed since the last go to the X server as pixels, shown at a
// whole-number scale (-scale N, 1 to 4, default 2). With the RENDER
// extension the server does the scaling (a transform on a 320x200 pixmap),
// so a frame is at most 256 KB at any scale; without it the pixels go
// scaled, four times as much at 2. Where the server has crystalX's
// extensions the frame goes as Doom has it, a byte a pixel and the palette
// (INDEXED-IMAGE: 64 KB), compressed with LZ4 (COMPRESS-REQUESTS) to about
// 20 KB. Every palette change (the red when hit, the gold of a pickup)
// sends the whole screen again, so it runs only as fast as the link
// carries it. The keys are those on the HDMI display; of the mouse only
// its buttons count. Frames are pipelined: the next is drawn while the
// last travels (x_fence).
//
// x11.h keeps its connection in file statics, so it is included here only.

#include <ctype.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define X11_LZ4
#include "../lib/x11.h"

#include "d_event.h"
#include "doomkeys.h"
#include "doomtype.h"
#include "i_system.h"
#include "i_video.h"
#include "m_argv.h"
#include "i_x11.h"

#define W SCREENWIDTH
#define H SCREENHEIGHT
#define BAND 8                  // rows sent in one request

static int scale = 2, ox, oy;
static byte screen[W * H];      // what the engine draws in
static byte sent[W * H];        // what the X server has
static int all;                 // send every row next time
static unsigned int pixel[256]; // the palette as the server's pixels
static int pal;                 // with INDEXED-IMAGE: the palette, else 0
static unsigned int *band;      // BAND rows, scaled (or not, with RENDER):
                                // pixels, or with pal bytes
static unsigned int canvas;     // with RENDER: the 320x200 picture, else 0
static unsigned int canvas_pic;

static void Layout(int w, int h)
{
    int s = scale;

    ox = (w - W * s) / 2;
    oy = (h - H * s) / 2;
    if (ox < 0)
        ox = 0;
    if (oy < 0)
        oy = 0;
    x_color(x_rgb(0, 0, 0));
    x_fill_rect(0, 0, w, h);
    all = 1;
}

byte *X11_Open(void)
{
    int p = M_CheckParmWithArgs("-scale", 1);

    if (p > 0)
        scale = atoi(myargv[p + 1]);
    if (scale < 1)
        scale = 1;
    if (scale > 4)
        scale = 4;
    if (x_open(NULL) < 0)
        return NULL;
    x_background(x_rgb(0, 0, 0));
    x_window("Doom", W * scale, H * scale);
    if (scale > 1 && x_has_render()) {
        unsigned int t[9] = { 0x10000 / scale, 0, 0, 0, 0x10000 / scale, 0, 0, 0, 0x10000 };
        int i;

        canvas = x_canvas(W, H);
        canvas_pic = xi_picture(canvas);
        xi_req(xi_rmajor, 28, 11);      // RenderSetPictureTransform: 1/scale
        xi_put32(canvas_pic);
        for (i = 0; i < 9; i++)
            xi_put32(t[i]);
    }
    if (x_has_indexed())
        pal = x_palette(pixel, 256);
    band = malloc(sizeof *band * W * BAND * (canvas ? 1 : scale * scale));
    if (band == NULL)
        return NULL;
    Layout(x_width, x_height);
    all = 1;
    return screen;
}

void X11_Close(void)
{
    if (x_sent != 0)
        printf("x11: sent %llu KB (%llu KB before compression)%s\n", x_sent / 1024,
               x_unpacked / 1024, pal ? ", indexed" : "");
    canvas = 0;
    pal = 0;
    x_close();
    free(band);
    band = NULL;
}

void X11_Palette(const byte *rgb)
{
    int i;

    for (i = 0; i < 256; i++)
        pixel[i] = x_rgb(rgb[3 * i], rgb[3 * i + 1], rgb[3 * i + 2]);
    if (pal)
        x_set_palette(pal, pixel, 256);
    all = 1;
}

// rows y0..y1-1 of screen, at 1x to the canvas and from there scaled by
// the server to the back buffer
static void SendRender(int y0, int y1)
{
    unsigned int dst;
    int y, x;

    x_target(canvas);
    if (pal) {
        x_image8(pal, 0, y0, W, y1 - y0, screen + y0 * W, W);
    } else {
        for (y = y0; y < y1; y++)
            for (x = 0; x < W; x++)
                band[(y - y0) * W + x] = pixel[screen[y * W + x]];
        x_image(0, y0, W, y1 - y0, band, W);
    }
    x_target(0);
    dst = xi_picture(xi_dst());         // (may make it: a request of its own)
    xi_req(xi_rmajor, 8, 9);            // RenderComposite, Src
    xi_put8(1);
    xi_put8(0);
    xi_put16(0);
    xi_put32(canvas_pic);
    xi_put32(0);                        // no mask
    xi_put32(dst);
    xi_put16(0);                        // src x, y: in the scaled picture
    xi_put16((unsigned int)(y0 * scale));
    xi_put32(0);                        // mask x, y
    xi_put16((unsigned int)ox);
    xi_put16((unsigned int)(oy + y0 * scale));
    xi_put16((unsigned int)(W * scale));
    xi_put16((unsigned int)((y1 - y0) * scale));
    memcpy(sent + y0 * W, screen + y0 * W, (size_t)(y1 - y0) * W);
}

// rows y0..y1-1 of screen, scaled, to the back buffer
static void Send(int y0, int y1)
{
    int y, x, k, wide = W * scale;

    if (canvas) {
        SendRender(y0, y1);
        return;
    }
    if (pal) {
        byte *b8 = (byte *)band;

        for (y = y0; y < y1; y++) {
            byte *out = b8 + (size_t)(y - y0) * scale * wide;
            const byte *in = screen + y * W;

            for (x = 0; x < W; x++)
                memset(out + x * scale, in[x], (size_t)scale);
            for (k = 1; k < scale; k++)
                memcpy(out + k * wide, out, (size_t)wide);
        }
        x_image8(pal, ox, oy + y0 * scale, wide, (y1 - y0) * scale, b8, wide);
        memcpy(sent + y0 * W, screen + y0 * W, (size_t)(y1 - y0) * W);
        return;
    }

    for (y = y0; y < y1; y++) {
        unsigned int *out = band + (size_t)(y - y0) * scale * wide;
        const byte *in = screen + y * W;

        for (x = 0; x < W; x++)
            for (k = 0; k < scale; k++)
                out[x * scale + k] = pixel[in[x]];
        for (k = 1; k < scale; k++)
            memcpy(out + k * wide, out, sizeof *out * wide);
    }
    x_image(ox, oy + y0 * scale, wide, (y1 - y0) * scale, band, wide);
    memcpy(sent + y0 * W, screen + y0 * W, (size_t)(y1 - y0) * W);
}

void X11_Present(void)
{
    int y = 0, start = -1;

    x_fence_wait();             // the last frame is on the screen
    for (y = 0; y <= H; y++) {
        int changed = y < H && (all || memcmp(screen + y * W, sent + y * W, W) != 0);

        if (changed && start < 0)
            start = y;
        if (start >= 0 && (!changed || y - start == BAND)) {
            Send(start, y);
            start = changed ? y : -1;
        }
    }
    all = 0;
    x_present();
    x_fence();                  // this one is on its way
}

// ---------- the keyboard and the mouse ----------

// A key from the server (ASCII, or an X keysym) as Doom's, or 0. With
// Shift a key gives another character, so that is undone (US layout): a
// key let go after Shift is still the key that was pressed.
static int DoomKey(int k)
{
    static const char shifted[] = "!@#$%^&*()_+{}:\"~|<>?";
    static const char plain[] = "1234567890-=[];'`\\,./";
    const char *s;

    if (k >= X_KEY_F1 && k < X_KEY_F1 + 10)
        return KEY_F1 + k - X_KEY_F1;
    switch (k) {
    case X_KEY_F1 + 10: return KEY_F11;
    case X_KEY_F1 + 11: return KEY_F12;
    case X_KEY_ESCAPE: return KEY_ESCAPE;
    case X_KEY_RETURN: case X_KEY_KP_ENTER: return KEY_ENTER;
    case X_KEY_TAB: case X_KEY_BACKTAB: return KEY_TAB;
    case X_KEY_BACKSPACE: return KEY_BACKSPACE;
    case X_KEY_LEFT: return KEY_LEFTARROW;
    case X_KEY_RIGHT: return KEY_RIGHTARROW;
    case X_KEY_UP: return KEY_UPARROW;
    case X_KEY_DOWN: return KEY_DOWNARROW;
    case X_KEY_HOME: return KEY_HOME;
    case X_KEY_END: return KEY_END;
    case X_KEY_PAGE_UP: return KEY_PGUP;
    case X_KEY_PAGE_DOWN: return KEY_PGDN;
    case X_KEY_INSERT: return KEY_INS;
    case X_KEY_DELETE: return KEY_DEL;
    case 0xff13: return KEY_PAUSE;                          // Pause
    case X_KEY_SHIFT_L: case X_KEY_SHIFT_R: return KEY_RSHIFT;
    case X_KEY_CONTROL_L: case X_KEY_CONTROL_R: return KEY_FIRE;
    case 0xffe9: case 0xffea: case 0xff7e: return KEY_RALT; // Alt; a Mac's Option
    case ' ': return KEY_USE;
    case ',': case '<': return KEY_STRAFE_L;
    case '.': case '>': return KEY_STRAFE_R;
    }
    if (k > 0 && k < 128 && (s = strchr(shifted, k)) != NULL)
        return plain[s - shifted];
    if (k > 0 && k < 128)
        return tolower(k);
    return 0;
}

// The mouse's buttons only: the pointer isn't held in the window, so its
// moving (to the title bar, say) would turn the player.
static int mouse_buttons;

void X11_Events(void)
{
    struct x_event e;
    event_t ev;
    int moved = 0;

    while (x_event(&e)) {
        memset(&ev, 0, sizeof ev);
        switch (e.type) {
        case XE_CLOSE:
            I_Quit();
            break;
        case XE_RESIZE:
            Layout(e.x, e.y);
            break;
        case XE_KEY_DOWN:
        case XE_KEY_UP:
            ev.data1 = DoomKey(e.key);
            if (ev.data1 == 0)
                break;
            ev.type = e.type == XE_KEY_DOWN ? ev_keydown : ev_keyup;
            // what it types, for the menus' text (savegame names, the chat)
            if (e.type == XE_KEY_DOWN && e.key >= 32 && e.key < 127)
                ev.data2 = e.key;
            D_PostEvent(&ev);
            break;
        case XE_BUTTON_DOWN:
        case XE_BUTTON_UP:
            if (e.button >= 1 && e.button <= 3) {
                int bit = e.button == 1 ? 1 : e.button == 3 ? 2 : 4;

                if (e.type == XE_BUTTON_DOWN)
                    mouse_buttons |= bit;
                else
                    mouse_buttons &= ~bit;
                moved = 1;
            }
            break;
        }
    }
    if (moved) {
        memset(&ev, 0, sizeof ev);
        ev.type = ev_mouse;
        ev.data1 = mouse_buttons;
        D_PostEvent(&ev);
    }
}
