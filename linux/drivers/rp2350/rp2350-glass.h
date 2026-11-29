/* SPDX-License-Identifier: GPL-2.0 */
/*
 * RP2350 HDMI glass terminal: the display area core 1 draws from
 * (boot/glass/src/area.rs: keep the two in step). 64 KiB of SRAM at
 * 0x20058000; Linux maps and writes the first RP_GLASS_SHARED bytes (the
 * device tree node's reg), the rest is core 1's. "Linux" is the console
 * driver, or a program that has the console in graphics mode (KDSETMODE
 * KD_GRAPHICS) and the area mapped (/dev/glass).
 *
 * Little-endian u32 header fields; each side writes only its own:
 *   0x000 magic "GLAS" (core 1, once the display runs)
 *   0x004 version          0x008 width | height << 16, pixels
 *   0x00c frames shown     0x010 the mode (setup's number; 0 off)
 *   0x014 the last mode change done: its number << 16 | RP_GLASS_ACK_*
 *   0x020 owner: 1 = Linux draws (the fields below), 0 = a test pattern
 *   0x024 columns | rows << 16
 *   0x028 cell width | cell height << 8, pixels
 *   0x02c flags: bit 0 blank
 *   0x030 cursor column | row << 16
 *   0x034 cursor first line | last line << 8 | shown << 16
 *   0x038 a mode change: its number (the last done + 1) << 16 | the mode
 *   0x050 how many modes there are (core 1), at most RP_GLASS_MODES_MAX
 *   0x054 each mode, 8 bytes: width | height << 16, refresh in mHz (core 1)
 *   0x100 the grid: 8192 u16 cells, row by row: the glyph in 7:0, its
 *         colour pair in 15:8
 *   0x4100 the font: 256 glyphs of 32 u16 rows, the leftmost pixel in
 *         bit 15
 *   0x8100 the colour pairs: 256 u32s, foreground << 16 | background,
 *         RGB565. The console's are VGA's attributes (pair a: colour a & 15
 *         on colour a >> 4), so a VT screen buffer's cells go in as they are.
 */
#ifndef RP2350_GLASS_H
#define RP2350_GLASS_H

#define RP_GLASS_MAGIC		0x53414c47	/* "GLAS" */
#define RP_GLASS_VERSION	3
#define RP_GLASS_SHARED		0x8500

#define RP_GLASS_MAGIC_OFF	0x000
#define RP_GLASS_VERSION_OFF	0x004
#define RP_GLASS_SIZE_OFF	0x008
#define RP_GLASS_FRAMES_OFF	0x00c
#define RP_GLASS_MODE_OFF	0x010
#define RP_GLASS_ACK_OFF	0x014
#define  RP_GLASS_ACK_DONE	0
#define  RP_GLASS_ACK_NO_MODE	1
#define  RP_GLASS_ACK_CANT	2
#define RP_GLASS_OWNER_OFF	0x020
#define RP_GLASS_GRID_SIZE_OFF	0x024
#define RP_GLASS_CELL_OFF	0x028
#define RP_GLASS_FLAGS_OFF	0x02c
#define  RP_GLASS_FLAG_BLANK	BIT(0)
#define RP_GLASS_CURSOR_OFF	0x030
#define RP_GLASS_CURSOR_SHAPE_OFF 0x034
#define  RP_GLASS_CURSOR_SHOWN	BIT(16)
#define RP_GLASS_REQUEST_OFF	0x038
#define RP_GLASS_MODES_OFF	0x050
#define RP_GLASS_MODES_MAX	8

#define RP_GLASS_GRID		0x100
#define RP_GLASS_GRID_CELLS	8192
#define RP_GLASS_FONT		0x4100
#define RP_GLASS_FONT_GLYPHS	256
#define RP_GLASS_FONT_ROWS	32
#define RP_GLASS_CELL_W_MAX	16
#define RP_GLASS_CELL_H_MAX	32
#define RP_GLASS_PAIRS		0x8100
#define RP_GLASS_NPAIRS		256

#endif
