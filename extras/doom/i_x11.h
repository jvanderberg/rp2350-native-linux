// SPDX-License-Identifier: MIT
//
// i_x11.h: the X11 window (i_x11.c), for i_glass.c.

#ifndef I_X11_H
#define I_X11_H

#include "doomtype.h"

byte *X11_Open(void);                   // the buffer to draw in, or NULL
void X11_Close(void);
void X11_Palette(const byte *rgb);      // 768 bytes, with gamma
void X11_Present(void);                 // the buffer, to the window
void X11_Events(void);                  // posts the window's input

#endif
