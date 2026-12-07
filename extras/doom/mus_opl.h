// SPDX-License-Identifier: MIT
//
// mus_opl.h: Doom's MUS music played through its OPL2 instruments
// (the GENMIDI lump) into IMF: (register, value, delay) quads, the delay
// a little-endian u16 of ticks at MUS_IMF_RATE after the write.

#ifndef MUS_OPL_H
#define MUS_OPL_H

// MUS's own tick rate
#define MUS_IMF_RATE 140

// The song as IMF, malloc'd, at most max bytes (cut short if longer): its
// length in *out_len. NULL if mus or genmidi isn't one.
unsigned char *MUS_ToIMF(const unsigned char *mus, int len,
                         const unsigned char *genmidi, int genmidi_len,
                         int max, int *out_len);

#endif
