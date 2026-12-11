//
// Copyright(C) 2005-2014 Simon Howard
//
// This program is free software; you can redistribute it and/or
// modify it under the terms of the GNU General Public License
// as published by the Free Software Foundation; either version 2
// of the License, or (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// DESCRIPTION:
//       Joystick code: a USB gamepad on the board's USB port, through
//       ../lib/pad.h (Linux's evdev), in place of SDL's.
//
// The first pad there is is used, plugged in before Doom starts or while
// it runs. Its buttons map to Doom's "virtual" buttons through
// joystick_physical_button0-9 (default.cfg), which are numbered as pad.h's
// PAD_* (a DirectInput gamepad's): see README.md for the defaults. The
// axes joystick_x_axis (turning), joystick_y_axis (moving) and
// joystick_strafe_axis are pad.h's PAD_LX, PAD_LY, PAD_RX or PAD_RY (-1:
// none); on a pad with no right stick the left stick's X turns. The D-pad
// turns and moves as well, and Select toggles the automap.
//

#include <stdlib.h>
#include <stdio.h>
#include <string.h>

#include "../lib/pad.h"

#include "doomtype.h"
#include "doomstat.h"
#include "d_event.h"
#include "i_joystick.h"
#include "i_system.h"

#include "m_config.h"
#include "m_controls.h"
#include "m_misc.h"

// When an axis is within the dead zone, it is set to zero.
// This is a third of the full range:

#define DEAD_ZONE (32768 / 3)

static struct pad pad;
static int pad_started;
// a pad was there at the last update (its going sends a last, empty event)
static int pad_was_there;
// Select's last state, for the automap
static int map_held;
// the buttons held at the last event, for its data5 (those pressed since)
static int last_buttons;
// buttons held while the menu was up: not the game's until let go
static int menu_buttons;

// Standard default.cfg Joystick enable/disable (kept for the config file:
// a pad is used whenever there is one)

static int usejoystick = 1;

// Joystick to use (kept for the config file: the first pad is used)

static int joystick_index = 0;

// Which joystick axis to use for turning, and whether to invert the
// direction:

static int joystick_x_axis = PAD_RX;
static int joystick_x_invert = 0;

// Which joystick axis to use for moving, and whether to invert the
// direction:

static int joystick_y_axis = PAD_LY;
static int joystick_y_invert = 0;

// Which joystick axis to use for strafing?

static int joystick_strafe_axis = PAD_LX;
static int joystick_strafe_invert = 0;

// Virtual to physical button joystick button mapping: virtual 0 is Doom's
// menu "forward" and use, 1 the menu's "back", 2 fire, 3 run, 4 and 5 the
// previous and next weapon, 6 the menu, 7 the automap (Select), 8 fire too
// (for pads without R2), 9 unused (m_controls.c's joyb* say which is what).
static int joystick_physical_buttons[NUM_VIRTUAL_BUTTONS] = {
    PAD_FACE_DOWN, PAD_FACE_RIGHT, PAD_R2, PAD_L2, PAD_L1, PAD_R1,
    PAD_START, PAD_SELECT, PAD_FACE_LEFT, PAD_FACE_UP
};

#define VBUTTON_AUTOMAP 7
#define VBUTTON_FIRE2 8

void I_ShutdownJoystick(void)
{
    if (pad_started && pad_present(&pad))
    {
        close(pad.fd);
        pad_init(&pad);
    }
    pad_started = 0;
}

void I_InitJoystick(void)
{
    if (pad_started)
    {
        return;
    }
    pad_init(&pad);
    pad_started = 1;
    if (pad_poll(&pad))
    {
        printf("I_InitJoystick: %s\n", pad.name);
    }
    I_AtExit(I_ShutdownJoystick, true);
}

// Get a bitmask of all currently-pressed virtual buttons

static int GetButtonsState(void)
{
    uint32_t held = pad_buttons(&pad);
    int i;
    int result = 0;

    for (i = 0; i < NUM_VIRTUAL_BUTTONS; ++i)
    {
        int physical = joystick_physical_buttons[i];

        if (physical >= 0 && physical < 32 && (held >> physical & 1))
        {
            result |= 1 << i;
        }
    }

    // the second fire button
    if ((result & 1 << VBUTTON_FIRE2) && joybfire >= 0)
    {
        result |= 1 << joybfire;
    }

    return result;
}

// Read the state of an axis, inverting if necessary.

static int GetAxisState(int axis, int invert)
{
    int result;

    // Axis -1 means disabled.

    if (axis < 0)
    {
        return 0;
    }

    result = pad_axis(&pad, axis);

    if (result < DEAD_ZONE && result > -DEAD_ZONE)
    {
        result = 0;
    }

    if (invert)
    {
        result = -result;
    }

    return result;
}

static int Clamp(int v)
{
    return v < -32767 ? -32767 : v > 32767 ? 32767 : v;
}

// Select: the automap's key, pressed and let go

static void Automap(int held)
{
    event_t ev;

    if (held == map_held)
    {
        return;
    }
    map_held = held;
    memset(&ev, 0, sizeof ev);
    ev.type = held ? ev_keydown : ev_keyup;
    ev.data1 = key_map_toggle;
    D_PostEvent(&ev);
}

void I_UpdateJoystick(void)
{
    event_t ev;
    int x_axis = joystick_x_axis;
    int strafe_axis = joystick_strafe_axis;
    int buttons;

    if (!pad_started)
    {
        return;
    }
    if (!pad_poll(&pad))
    {
        if (pad_was_there)
        {
            // unplugged: nothing is held any more
            pad_was_there = 0;
            Automap(0);
            last_buttons = 0;
            menu_buttons = 0;
            memset(&ev, 0, sizeof ev);
            ev.type = ev_joystick;
            D_PostEvent(&ev);
        }
        return;
    }
    pad_was_there = 1;

    // no right stick: the left stick turns, as on a classic pad
    if (!pad_has_right_stick(&pad)
     && (x_axis == PAD_RX || x_axis == PAD_RY))
    {
        x_axis = PAD_LX;
        if (strafe_axis == PAD_LX)
        {
            strafe_axis = -1;
        }
    }

    buttons = GetButtonsState();
    Automap((buttons >> VBUTTON_AUTOMAP) & 1);

    // a button pressed in the menu and still held when it closes (A
    // choosing Load Game, say) is the game's (use) only once pressed again
    if (menuactive)
    {
        menu_buttons = buttons;
    }
    else
    {
        menu_buttons &= buttons;
    }

    memset(&ev, 0, sizeof ev);
    ev.type = ev_joystick;
    ev.data1 = buttons & ~menu_buttons;
    ev.data5 = buttons & ~last_buttons;
    last_buttons = buttons;
    ev.data2 = GetAxisState(x_axis, joystick_x_invert);
    ev.data3 = GetAxisState(joystick_y_axis, joystick_y_invert);
    ev.data4 = GetAxisState(strafe_axis, joystick_strafe_invert);

    // the D-pad turns and moves (on a pad without a hat the left stick is
    // its D-pad, and is read above)
    if (pad_has_hat(&pad))
    {
        ev.data2 = Clamp(ev.data2 + 32767 * pad_hat_x(&pad));
        ev.data3 = Clamp(ev.data3 + 32767 * pad_hat_y(&pad));
    }

    D_PostEvent(&ev);
}

void I_BindJoystickVariables(void)
{
    int i;

    M_BindVariable("use_joystick",          &usejoystick);
    M_BindVariable("joystick_index",        &joystick_index);
    M_BindVariable("joystick_x_axis",       &joystick_x_axis);
    M_BindVariable("joystick_y_axis",       &joystick_y_axis);
    M_BindVariable("joystick_strafe_axis",  &joystick_strafe_axis);
    M_BindVariable("joystick_x_invert",     &joystick_x_invert);
    M_BindVariable("joystick_y_invert",     &joystick_y_invert);
    M_BindVariable("joystick_strafe_invert",&joystick_strafe_invert);

    for (i = 0; i < NUM_VIRTUAL_BUTTONS; ++i)
    {
        char name[32];
        M_snprintf(name, sizeof(name), "joystick_physical_button%i", i);
        M_BindVariable(name, &joystick_physical_buttons[i]);
    }
}
