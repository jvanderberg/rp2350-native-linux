/* SPDX-License-Identifier: GPL-2.0 */
/*
 * RP2350 HDMI glass terminal: the display area core 1 draws from
 * (boot/glass/src/area.rs: keep the two in step). 172 KiB of SRAM at
 * 0x2003d000; Linux maps and writes the first RP_GLASS_MAP bytes (the
 * device tree node's reg), the rest is core 1's. "Linux" is the console
 * driver, or a program that has the console in graphics mode (KDSETMODE
 * KD_GRAPHICS) and the area mapped (/dev/glass).
 *
 * There is one display: the console on view has it, as text (the grid,
 * the font and the pairs) or as a framebuffer over the same SRAM (a
 * program's, owner RP_GLASS_OWNER_FB). The driver keeps the font, and puts
 * it back when the console takes the area back.
 *
 * Little-endian u32 header fields; each side writes only its own:
 *   0x000 magic "GLAS" (core 1, once the display runs)
 *   0x004 version          0x008 width | height << 16, pixels
 *   0x00c frames shown     0x010 the mode (setup's number; 0 off)
 *   0x014 the last mode change done: its number << 16 | RP_GLASS_ACK_*
 *   0x018 what core 1 can do: RP_GLASS_FEATURE_* (0: an older core 1)
 *   0x01c the framebuffer shown this frame: its offset from RP_GLASS_FB
 *   0x020 owner: what is shown: 0 a test pattern, 1 text (the fields
 *         below), 2 the framebuffer
 *   0x024 columns | rows << 16
 *   0x028 cell width | cell height << 8, pixels
 *   0x02c flags: bit 0 blank
 *   0x030 cursor column | row << 16
 *   0x034 cursor first line | last line << 8 | shown << 16
 *   0x038 a mode change: its number (the last done + 1) << 16 | the mode
 *   0x03c the framebuffer's format: depth (1 at 640 wide only, 2, 4,
 *         or 8 at 320 wide only) |
 *         320x200 << 8 (else 640x480) | 320x240 << 9 (with bit 8 and 8-bit
 *         pixels only: core 1 RP_GLASS_FEATURE_TALL8)
 *   0x040 the framebuffer to show: its offset from RP_GLASS_FB (0 the
 *         first; two small ones can be flipped between), taken as a frame
 *         starts
 *   0x044 the pointer's top left: x | y << 16, s16s, framebuffer pixels
 *   0x048 the pointer: bit 0 shown (core 1 draws it over the picture)
 *   0x04c the pointer's colours: 1 | 2 << 16, RGB565
 *   0x050 how many modes there are (core 1), at most RP_GLASS_MODES_MAX
 *   0x054 each mode, 8 bytes: width | height << 16, refresh in mHz (core 1)
 *   0x094 a copy into the framebuffer shown: its rows, first | end << 16,
 *         which core 1 gives the XIP stream behind its reads, then
 *         clears this (0: none)
 *   0x098 the copy's state | frame count & 0xff << 8 | the rows core 1
 *         has read of that frame's picture << 16 (core 1, for checks)
 *   0x0a0 the framebuffer's palette: 16 RGB565 u16s (1 bit: the first 2,
 *         2 bits: the first 4, 8 bits: at 0x25700)
 *   0x100 the grid: 8192 u16 cells, row by row: the glyph in 7:0, its
 *         colour pair in 15:8
 *   0x4100 the font: 256 glyphs of 32 u16 rows, the leftmost pixel in
 *         bit 15
 *   0x8100 the colour pairs: 256 u32s, foreground << 16 | background,
 *         RGB565. The console's are VGA's attributes (pair a: colour a & 15
 *         on colour a >> 4), so a VT screen buffer's cells go in as they are.
 *   0x100 or the framebuffer, row by row, a byte's leftmost pixel in its
 *         top bits: 640x480 (rows of 320, 160 or 80 bytes) or 320x200 (320,
 *         160 or 80), shown 640 wide in the middle of the mode, 320x200
 *         doubled.
 *   0x25700 with 8-bit pixels, their palette: 256 RGB565 u16s, after two
 *         320x200 framebuffers or one 320x240 (core 1
 *         RP_GLASS_FEATURE_DEPTH8, RP_GLASS_FEATURE_TALL8)
 *   0x25900 the pointer's picture: 16 u32 rows of 16 2-bit pixels, the
 *         leftmost in bits 31:30: 0 none, 1 or 2 (3) its colour
 */
#ifndef RP2350_GLASS_H
#define RP2350_GLASS_H

#define RP_GLASS_MAGIC		0x53414c47	/* "GLAS" */
#define RP_GLASS_VERSION	4
#define RP_GLASS_SHARED		0x8500	/* text's part */
#define RP_GLASS_MAP		0x25940	/* the header, the framebuffer, the pointer */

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
#define  RP_GLASS_OWNER_PATTERN	0
#define  RP_GLASS_OWNER_TEXT	1
#define  RP_GLASS_OWNER_FB	2
#define RP_GLASS_GRID_SIZE_OFF	0x024
#define RP_GLASS_CELL_OFF	0x028
#define RP_GLASS_FLAGS_OFF	0x02c
#define  RP_GLASS_FLAG_BLANK	BIT(0)
#define RP_GLASS_CURSOR_OFF	0x030
#define RP_GLASS_CURSOR_SHAPE_OFF 0x034
#define  RP_GLASS_CURSOR_SHOWN	BIT(16)
#define RP_GLASS_REQUEST_OFF	0x038
#define RP_GLASS_FB_FORMAT_OFF	0x03c
#define  RP_GLASS_FB_SMALL	BIT(8)
#define RP_GLASS_MODES_OFF	0x050
#define RP_GLASS_MODES_MAX	8
#define RP_GLASS_PALETTE_OFF	0x0a0
#define RP_GLASS_PALETTE8	0x25700	/* 8-bit pixels' palette: 256 u16s */
#define RP_GLASS_FEATURES_OFF	0x018
#define  RP_GLASS_FEATURE_FLIP	BIT(0)
#define  RP_GLASS_FEATURE_POINTER BIT(1)
#define  RP_GLASS_FEATURE_COPY	BIT(2)
#define  RP_GLASS_FEATURE_DEPTH8	BIT(3)
#define  RP_GLASS_FEATURE_TALL8	BIT(4)	/* 320x240 of 8-bit pixels, one framebuffer */
#define  RP_GLASS_FEATURE_DEPTH1	BIT(5)	/* 640x480 of 1-bit pixels */
#define RP_GLASS_COPY_OFF	0x094
#define RP_GLASS_COPY_STATUS_OFF 0x098
#define RP_GLASS_SHOWN_AT_OFF	0x01c
#define RP_GLASS_SHOW_AT_OFF	0x040
#define RP_GLASS_POINTER_OFF	0x048

#define RP_GLASS_GRID		0x100
#define RP_GLASS_GRID_CELLS	8192
#define RP_GLASS_FONT		0x4100
#define RP_GLASS_FONT_GLYPHS	256
#define RP_GLASS_FONT_ROWS	32
#define RP_GLASS_CELL_W_MAX	16
#define RP_GLASS_CELL_H_MAX	32
#define RP_GLASS_PAIRS		0x8100
#define RP_GLASS_NPAIRS		256
#define RP_GLASS_FB		0x100

/*
 * /dev/glass ioctl: copy len bytes from the caller's memory at src (an
 * ATRANS process's window address) to the framebuffer at off, by DMA,
 * started as a frame starts so that it stays ahead of the scan. All three
 * multiples of 4; the display must be the framebuffer's (owner FB).
 * Returns when the copy is done.
 */
struct rp_glass_present {
	__u32 src;
	__u32 off;
	__u32 len;
};
#define RP_GLASS_PRESENT	_IOW('G', 1, struct rp_glass_present)
/*
 * /dev/glass ioctl: as RP_GLASS_PRESENT, whole rows into the framebuffer
 * shown (the first; core 1 FEATURE_COPY), with no tear: core 1 feeds the
 * copy to the stream only rows it has read of the frame on its way, so
 * that frame shows none of it and the next all of it. Returns when the
 * copy is done: within about two frames.
 */
#define RP_GLASS_CHASE		_IOW('G', 3, struct rp_glass_present)
/*
 * /dev/glass ioctl: this file's program has console arg (1..) in graphics
 * mode for its framebuffer. If the file closes with the console still in
 * graphics mode (the program died), the driver puts it back to text.
 */
#define RP_GLASS_CLAIM		_IOW('G', 2, int)

/*
 * rp2350-flash.c: no copy (RP_GLASS_PRESENT, RP_GLASS_CHASE) runs between
 * hold and release. A copy streams PSRAM through the QMI, which a flash
 * erase or program takes over: the bootrom's flash functions never return
 * with the stream fetching. Hold waits for a copy under way (one or two
 * frames); it sleeps, so not with interrupts off.
 */
void rp2350_glass_copies_hold(void);
void rp2350_glass_copies_release(void);

#endif
