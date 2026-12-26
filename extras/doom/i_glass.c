// SPDX-License-Identifier: MIT
//
// i_glass.c: Doom's screen, keyboard, mouse and clock on the board's HDMI
// display (../lib/glass.h), in place of doomgeneric's i_video.c, i_input.c
// and doomgeneric.c.
//
// The engine draws straight into the display's SRAM: I_VideoBuffer is the
// framebuffer core 1 isn't showing. I_FinishUpdate shows it from core 1's
// next frame and copies it to the other, which becomes I_VideoBuffer (so
// whatever the engine draws only when it changes, such as the status bar,
// is in both). The renderer's row pointers (ylookup) and v_video's
// destination follow it.
//
// Keys come from /dev/input as Linux's codes (linux/input.h), which for
// the keys Doom knows are the PC's scan codes: doomkeys.h's are those
// plus 0x80, or the key's character.
//
// With -x11, or when the display can't be had and DISPLAY is set, it all
// goes to an X window instead (i_x11.c).

#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "../lib/glass.h"

#include "config.h"
#include "d_event.h"
#include "i_joystick.h"
#include "d_main.h"
#include "doomgeneric.h"
#include "doomkeys.h"
#include "doomstat.h"
#include "i_system.h"
#include "i_video.h"
#include "i_x11.h"
#include "m_argv.h"
#include "tables.h"
#include "v_video.h"
#include "z_zone.h"

static struct glass glass;
static int x11;               // in an X window (i_x11.c)

byte *I_VideoBuffer = NULL;
boolean screensaver_mode = false;
boolean screenvisible;
float mouse_acceleration = 2.0;
int mouse_threshold = 10;
int usegamma = 0;
int usemouse = 1;
int vanilla_keyboard_mapping = 1;

extern byte *ylookup[];   // r_draw.c's, one for each row of the view

// the palette as last set, without gamma (to find colours in it)
static byte palette_rgb[768];

void M_FindResponseFile(void);
void D_DoomMain(void);
void doomgeneric_Tick(void);
void RP_SwitchSound(int active);
static void OnSwitch(int active);

// ---------- the screen ----------

void I_InitGraphics(void)
{
    if (!M_CheckParm("-x11") && glass_open(&glass) == 0) {
        glass.on_switch = OnSwitch;
        I_VideoBuffer = glass_canvas(&glass);
    } else if (M_CheckParm("-x11") || getenv("DISPLAY") != NULL) {
        x11 = 1;
        I_VideoBuffer = X11_Open();
        if (I_VideoBuffer == NULL)
            I_Error("Can't open a window on the X server (DISPLAY)");
    } else {
        I_Error("Doom draws on the board's HDMI display: run it on one of its consoles\n"
                "(or in an X window: set DISPLAY, or give -x11)");
    }
    screenvisible = true;
}

void I_ShutdownGraphics(void)
{
    if (x11)
        X11_Close();
    else
        glass_close(&glass);
}

// The engine's pointers into the screen, from old to I_VideoBuffer.
static void Moved(byte *old)
{
    int i;

    for (i = 0; i < SCREENHEIGHT; i++)
        if (ylookup[i] != NULL)
            ylookup[i] = I_VideoBuffer + (ylookup[i] - old);
    V_RestoreBuffer();
}

void I_FinishUpdate(void)
{
    byte *old = I_VideoBuffer;

    if (x11) {
        X11_Present();
        return;
    }
    I_VideoBuffer = glass_present(&glass);
    if (I_VideoBuffer != old)
        Moved(old);
}

void I_UpdateNoBlit(void)
{
}

void I_ReadScreen(byte *scr)
{
    memcpy(scr, I_VideoBuffer, SCREENWIDTH * SCREENHEIGHT);
}

void I_SetPalette(byte *palette)
{
    byte rgb[768];
    int i;

    memcpy(palette_rgb, palette, sizeof palette_rgb);
    for (i = 0; i < 768; i++)
        rgb[i] = gammatable[usegamma][palette[i]];
    if (x11)
        X11_Palette(rgb);
    else
        glass_palette(&glass, rgb);
}

int I_GetPaletteIndex(int r, int g, int b)
{
    int best = 0, best_diff = INT_MAX, i;

    for (i = 0; i < 256; i++) {
        int dr = r - palette_rgb[3 * i], dg = g - palette_rgb[3 * i + 1],
            db = b - palette_rgb[3 * i + 2];
        int diff = dr * dr + dg * dg + db * db;

        if (diff < best_diff) {
            best = i;
            best_diff = diff;
        }
        if (diff == 0)
            break;
    }
    return best;
}

void I_StartFrame(void)
{
}

void I_BeginRead(void)
{
}

void I_EndRead(void)
{
}

void I_SetWindowTitle(char *title)
{
}

void I_GraphicsCheckCommandLine(void)
{
}

void I_SetGrabMouseCallback(grabmouse_callback_t func)
{
}

void I_EnableLoadingDisk(void)
{
}

void I_BindVideoVariables(void)
{
}

void I_DisplayFPSDots(boolean dots_on)
{
}

void I_CheckIsScreensaver(void)
{
}

void I_InitWindowTitle(void)
{
}

void I_InitWindowIcon(void)
{
}

// ---------- the keyboard and the mouse ----------

// Linux's key codes (the PC's scan codes) 0-127: Doom's key, or 0.
static const unsigned char doom_keys[128] = {
    [1] = KEY_ESCAPE,
    [2] = '1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '-', '=', KEY_BACKSPACE,
    [15] = KEY_TAB,
    [16] = 'q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p', '[', ']', KEY_ENTER,
    [29] = KEY_FIRE,                // left Ctrl
    [30] = 'a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l', ';', '\'', '`',
    [42] = KEY_RSHIFT,
    [43] = '\\', 'z', 'x', 'c', 'v', 'b', 'n', 'm',
    [51] = KEY_STRAFE_L,            // ,
    [52] = KEY_STRAFE_R,            // .
    [53] = '/',
    [54] = KEY_RSHIFT,
    [55] = KEYP_MULTIPLY,
    [56] = KEY_RALT,                // left Alt: strafe
    [57] = KEY_USE,                 // space
    [58] = KEY_CAPSLOCK,
    [59] = KEY_F1, KEY_F2, KEY_F3, KEY_F4, KEY_F5, KEY_F6, KEY_F7, KEY_F8, KEY_F9, KEY_F10,
    [69] = KEY_NUMLOCK,
    [70] = KEY_SCRLCK,
    [71] = KEYP_7, KEYP_8, KEYP_9, KEYP_MINUS, KEYP_4, KEYP_5, KEYP_6, KEYP_PLUS,
    [79] = KEYP_1, KEYP_2, KEYP_3, KEYP_0, KEYP_PERIOD,
    [87] = KEY_F11, KEY_F12,
    [96] = KEY_ENTER,               // keypad Enter
    [97] = KEY_FIRE,                // right Ctrl
    [98] = KEYP_DIVIDE,
    [100] = KEY_RALT,               // right Alt
    [102] = KEY_HOME, KEY_UPARROW, KEY_PGUP, KEY_LEFTARROW, KEY_RIGHTARROW, KEY_END,
    [108] = KEY_DOWNARROW, KEY_PGDN, KEY_INS, KEY_DEL,
    [119] = KEY_PAUSE,
};

// The character a key types: unshifted, then with Shift (US layout).
static const char typed[128] = {
    [2] = '1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '-', '=',
    [16] = 'q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p', '[', ']',
    [30] = 'a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l', ';', '\'', '`',
    [43] = '\\', 'z', 'x', 'c', 'v', 'b', 'n', 'm', ',', '.', '/',
    [57] = ' ',
};
static const char typed_shift[128] = {
    [2] = '!', '@', '#', '$', '%', '^', '&', '*', '(', ')', '_', '+',
    [16] = 'Q', 'W', 'E', 'R', 'T', 'Y', 'U', 'I', 'O', 'P', '{', '}',
    [30] = 'A', 'S', 'D', 'F', 'G', 'H', 'J', 'K', 'L', ':', '"', '~',
    [43] = '|', 'Z', 'X', 'C', 'V', 'B', 'N', 'M', '<', '>', '?',
    [57] = ' ',
};

static int shift_held;
static int mouse_buttons, mouse_dx, mouse_dy, mouse_moved;
// the keys Doom thinks are down, let go when the display stops being ours
static unsigned char down[128];
static int was_active = 1;

static int Accelerate(int v)
{
    if (v < 0)
        return -Accelerate(-v);
    if (v > mouse_threshold)
        return (int)((v - mouse_threshold) * mouse_acceleration + mouse_threshold);
    return v;
}

static void Key(int code, int pressed)
{
    event_t ev;
    int key = code < 128 ? doom_keys[code] : 0;

    if (code == 42 || code == 54)
        shift_held = pressed;
    if (key == 0)
        return;
    down[code] = pressed;
    memset(&ev, 0, sizeof ev);
    ev.type = pressed ? ev_keydown : ev_keyup;
    ev.data1 = key;
    // what it types, for the menus' text (savegame names, the chat)
    ev.data2 = pressed ? (shift_held ? typed_shift : typed)[code] : 0;
    if (pressed && ev.data2 == 0 && key < 128)
        ev.data2 = key;
    D_PostEvent(&ev);
}

static void OnSwitch(int active)
{
    int i;

    if (!active) {
        for (i = 0; i < 128; i++)
            if (down[i])
                Key(i, 0);
        if (mouse_buttons) {
            mouse_buttons = 0;
            mouse_moved = 1;
        }
        shift_held = 0;
    }
    RP_SwitchSound(active);
}

void I_StartTic(void)
{
    struct glass_event e;
    event_t ev;
    int i;

    // the gamepad, if there is one (in a window too)
    I_UpdateJoystick();
    if (x11) {
        X11_Events();
        return;
    }
    if (glass.active != was_active) {
        // switched away and back: nothing is still held
        for (i = 0; i < 128; i++)
            if (down[i])
                Key(i, 0);
        if (mouse_buttons) {
            mouse_buttons = 0;
            mouse_moved = 1;
        }
        shift_held = 0;
        was_active = glass.active;
    }
    while (glass_event(&glass, &e)) {
        if (e.type == 1 && e.code >= 0x110 && e.code <= 0x112) {   // BTN_LEFT, RIGHT, MIDDLE
            int bit = e.code == 0x110 ? 1 : e.code == 0x111 ? 2 : 4;

            if (e.value)
                mouse_buttons |= bit;
            else
                mouse_buttons &= ~bit;
            mouse_moved = 1;
        } else if (e.type == 1 && e.value != 2) {   // a key, not its repeats
            Key(e.code, e.value);
        } else if (e.type == 2 && e.code == 0) {    // REL_X
            mouse_dx += e.value;
            mouse_moved = 1;
        } else if (e.type == 2 && e.code == 1) {    // REL_Y
            mouse_dy += e.value;
            mouse_moved = 1;
        }
    }
    if (mouse_moved && usemouse) {
        memset(&ev, 0, sizeof ev);
        ev.type = ev_mouse;
        ev.data1 = mouse_buttons;
        ev.data2 = Accelerate(mouse_dx);
        ev.data3 = -Accelerate(mouse_dy);
        D_PostEvent(&ev);
    }
    mouse_dx = mouse_dy = mouse_moved = 0;
}

void I_InitInput(void)
{
}

// ---------- the clock ----------

uint32_t DG_GetTicksMs(void)
{
    static struct timespec t0;
    struct timespec t;

    clock_gettime(CLOCK_MONOTONIC, &t);
    if (t0.tv_sec == 0 && t0.tv_nsec == 0)
        t0 = t;
    return (uint32_t)((t.tv_sec - t0.tv_sec) * 1000 + (t.tv_nsec - t0.tv_nsec) / 1000000);
}

void DG_SleepMs(uint32_t ms)
{
    struct timespec t = { ms / 1000, (long)(ms % 1000) * 1000000L };

    nanosleep(&t, NULL);
}

int main(int argc, char **argv)
{
    myargc = argc;
    myargv = argv;
    M_FindResponseFile();
    D_DoomMain();
    for (;;)
        doomgeneric_Tick();
}
