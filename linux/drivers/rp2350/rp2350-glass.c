// SPDX-License-Identifier: GPL-2.0
/*
 * RP2350 HDMI glass terminal: a VT console driver (struct consw) for the
 * text display core 1 draws (boot/src/video.rs, boot/glass/).
 *
 * The VT layer keeps each console's screen buffer in RAM; this driver
 * mirrors the console on view into the display area's grid, cell for
 * cell, and loads the font into the area. A grid cell is a glyph and one
 * of 256 colour pairs; this driver makes pair a VGA attribute a's colours,
 * so a VT cell goes in as it is. Core 1 turns grid and font into lines 60-
 * odd times a second; nothing here waits for it.
 *
 * Graphics mode: while the console on view is in KD_GRAPHICS (KDSETMODE,
 * as an X server sets it), this driver leaves the area alone, and the
 * program that set it draws there instead, through /dev/glass (mmap: the
 * area's shared part, rp2350-glass.h): any of the 65536 colours in the
 * pairs, its own grid, or a framebuffer over the text's part. Back in
 * KD_TEXT the console takes the area back, puts its font back (the driver
 * keeps a copy) and redraws. glassterm (extras/glassterm) is such a
 * program: a terminal with 256 colours; the board's X server (xserver/)
 * another, with a framebuffer.
 *
 * The font: one for all consoles, at most 16x32 and 256 glyphs, from the
 * kernel's compiled-in fonts (lib/fonts: VGA8x16 by default) by name, or
 * any a program loads with KDFONTOP (setfont). The grid is as many cells
 * of it as fit the mode, centred, at most 8192:
 *
 *   rp2350_glass.font=TER16x32                  (kernel command line)
 *   echo 10x18 > /sys/module/rp2350_glass/parameters/font
 *   cat /sys/module/rp2350_glass/parameters/fonts   (what this kernel has)
 *
 * The mode: setup's (boot_mode) at boot; core 1 changes it when asked (all
 * the modes run at the one CPU speed), or turns the display off (0) and
 * on again. The grid is refitted to the new size; off, it stays as it is.
 *
 *   cat /sys/module/rp2350_glass/parameters/modes   (number, size, refresh)
 *   echo 4 > /sys/module/rp2350_glass/parameters/mode
 *
 * The display area: rp2350-glass.h. Core 1 writes its magic once the
 * display runs; without it there is no display (probe fails).
 */

#include <linux/console.h>
#include <linux/consolemap.h>
#include <linux/completion.h>
#include <linux/delay.h>
#include <linux/font.h>
#include <linux/hrtimer.h>
#include <linux/io.h>
#include <linux/jiffies.h>
#include <linux/kd.h>
#include <linux/miscdevice.h>
#include <linux/mm.h>
#include <linux/module.h>
#include <linux/mutex.h>
#include <linux/of.h>
#include <linux/platform_device.h>
#include <linux/vt_kern.h>
#include <linux/selection.h>
#include <linux/sched/mm.h>
#include <linux/uaccess.h>

#include "rp2350-glass.h"
#include "rp2350-atrans-internal.h"

static const struct consw glass_con;

static struct glass {
	void *base;		/* the shared part of the area (normal SRAM) */
	phys_addr_t phys;
	u16 *grid;
	u16 *font;	/* RP_GLASS_FONT_GLYPHS * RP_GLASS_FONT_ROWS, allocated in probe */
	unsigned int width, height;	/* the mode, pixels */
	unsigned int cw, ch;	/* the cell */
	unsigned int cols, rows;
	struct vc_data *fg;	/* the console on view */
	struct vc_data *shown;	/* the one glass_switch last drew */
	u8 palette[16];
	unsigned int mode, boot_mode;	/* setup's numbers; 0 off */
	unsigned int nmodes;
	bool up;
	struct miscdevice misc;
} g;

/*
 * How long a new mode shows the test pattern (glass_change_mode), in ms.
 * 1000 was enough between two settled modes, not for the mode glassmode
 * sets at boot while the card was still taking setup's.
 */
static unsigned int pattern_ms = 2500;
module_param(pattern_ms, uint, 0644);
MODULE_PARM_DESC(pattern_ms, "how long a new mode shows the test pattern first, ms");

/* one mode change at a time */
static DEFINE_MUTEX(mode_lock);

static char font_name[32] = "VGA8x16";

/*
 * The nearest RGB332 colour (boot/glass/src/render.rs, rgb332): red and
 * green 0, 32, .. 224, blue 0, 64, 128, 192. Rounded: truncating made VGA's
 * blue a dark navy and its greys yellow.
 */
#define RGB332_LEVEL(v, step, max)	((((v) + (step) / 2) / (step)) > (max) ? (max) : (((v) + (step) / 2) / (step)))
#define RGB332(r, g, b)	(RGB332_LEVEL(r, 32, 7) << 5 | RGB332_LEVEL(g, 32, 7) << 2 | RGB332_LEVEL(b, 64, 3))

/* the VGA text palette, by attribute colour (blue bit 0) */
static const u8 vga_palette[16] = {
	RGB332(0, 0, 0),	RGB332(0, 0, 170),	RGB332(0, 170, 0),	RGB332(0, 170, 170),
	RGB332(170, 0, 0),	RGB332(170, 0, 170),	RGB332(170, 85, 0),	RGB332(170, 170, 170),
	RGB332(85, 85, 85),	RGB332(85, 85, 255),	RGB332(85, 255, 85),	RGB332(85, 255, 255),
	RGB332(255, 85, 85),	RGB332(255, 85, 255),	RGB332(255, 255, 85),	RGB332(255, 255, 255),
};

static void glass_wr(unsigned int off, u32 v)
{
	WRITE_ONCE(*(u32 *)(g.base + off), v);
}

static u32 glass_rd(unsigned int off)
{
	return READ_ONCE(*(u32 *)(g.base + off));
}

/*
 * RGB332 as RGB565, each channel's low bits zero: the HDMI lines then send
 * what they did from RGB332, and radiate no more into the Wi-Fi band
 * (boot/glass/src/pio.rs, rgb565_of_332).
 */
static u32 rgb565_of_332(u8 c)
{
	return (c >> 5) << 13 | (c >> 2 & 7) << 8 | (c & 3) << 3;
}

/* the pairs: pair a is attribute a's colours, foreground a & 15 on a >> 4 */
static void glass_put_palette(void)
{
	int a;

	for (a = 0; a < RP_GLASS_NPAIRS; a++)
		glass_wr(RP_GLASS_PAIRS + 4 * a,
			 rgb565_of_332(g.palette[a & 15]) << 16 | rgb565_of_332(g.palette[a >> 4]));
}

/* The grid is the console's: on view, and not in graphics mode (a program
 * draws in the area then, through /dev/glass). */
static bool glass_draws(struct vc_data *vc)
{
	return con_is_visible(vc) && vc->vc_mode == KD_TEXT;
}

/* the grid for a cell of cw x ch: as many as fit, at most the area's */
static void glass_fit(unsigned int cw, unsigned int ch, unsigned int *cols, unsigned int *rows)
{
	*cols = g.width / cw;
	*rows = g.height / ch;
	if (*cols * *rows > RP_GLASS_GRID_CELLS)
		*rows = RP_GLASS_GRID_CELLS / *cols;
}

/* The grid refitted to the font and the mode, cleared, then every console
 * of this driver resized to it. Under console_lock. */
static void glass_refit(void)
{
	unsigned int i;

	glass_fit(g.cw, g.ch, &g.cols, &g.rows);
	/* a program in graphics mode redraws its grid itself (SIGWINCH) */
	if (!g.fg || g.fg->vc_mode == KD_TEXT)
		for (i = 0; i < RP_GLASS_GRID_CELLS; i++)
			WRITE_ONCE(g.grid[i], 0x0720);
	glass_wr(RP_GLASS_GRID_SIZE_OFF, g.cols | g.rows << 16);
	glass_wr(RP_GLASS_CELL_OFF, g.cw | g.ch << 8);
	if (glass_rd(RP_GLASS_OWNER_OFF) != RP_GLASS_OWNER_FB)
		glass_wr(RP_GLASS_OWNER_OFF, RP_GLASS_OWNER_TEXT);

	for (i = 0; i < MAX_NR_CONSOLES; i++) {
		struct vc_data *vc = vc_cons[i].d;

		if (!vc || vc->vc_sw != &glass_con)
			continue;
		vc->vc_font.width = g.cw;
		vc->vc_font.height = g.ch;
		vc->vc_font.charcount = RP_GLASS_FONT_GLYPHS;
		vc->vc_cell_height = g.ch;
		vc->vc_scan_lines = g.height;
		vc_resize(vc, g.cols, g.rows);
		/* the same size: no redraw from the resize, but the grid was cleared */
		if (con_is_visible(vc))
			update_screen(vc);
	}
}

/*
 * Font data as the VT layer and lib/fonts have it: `count` glyphs of
 * `vpitch` rows of DIV_ROUND_UP(w, 8) bytes, the leftmost pixel in a
 * byte's top bit.
 */
static int glass_check_font(unsigned int w, unsigned int h, unsigned int count)
{
	unsigned int cols, rows;

	if (!w || w > RP_GLASS_CELL_W_MAX || !h || h > RP_GLASS_CELL_H_MAX || !count ||
	    count > RP_GLASS_FONT_GLYPHS)
		return -EINVAL;
	glass_fit(w, h, &cols, &rows);
	if (!cols || !rows)
		return -EINVAL;
	return 0;
}

/* The console's font into the area. */
static void glass_put_font(void)
{
	memcpy(g.base + RP_GLASS_FONT, g.font,
	       RP_GLASS_FONT_GLYPHS * RP_GLASS_FONT_ROWS * sizeof(*g.font));
}

/* The font into the area (unless a program in graphics mode has it) and
 * the grid's new shape, then every console of this driver resized to it.
 * Under console_lock. */
static int glass_set_font(const u8 *data, unsigned int w, unsigned int h, unsigned int count,
			  unsigned int vpitch)
{
	unsigned int pitch = DIV_ROUND_UP(w, 8), gl, r;
	int rc = glass_check_font(w, h, count);

	if (rc)
		return rc;
	for (gl = 0; gl < RP_GLASS_FONT_GLYPHS; gl++) {
		u16 *dst = g.font + gl * RP_GLASS_FONT_ROWS;

		for (r = 0; r < RP_GLASS_FONT_ROWS; r++) {
			u16 bits = 0;

			if (gl < count && r < h) {
				const u8 *row = data + (gl * vpitch + r) * pitch;

				bits = pitch > 1 ? row[0] << 8 | row[1] : row[0] << 8;
			}
			dst[r] = bits;
		}
	}
	/* glassterm (graphics mode, owner TEXT) draws with it too */
	if (glass_rd(RP_GLASS_OWNER_OFF) != RP_GLASS_OWNER_FB)
		glass_put_font();
	g.cw = w;
	g.ch = h;
	glass_refit();
	return 0;
}

static int glass_set_font_desc(const struct font_desc *f)
{
	if (!f)
		return -ENOENT;
	return glass_set_font(f->data, f->width, f->height, f->charcount ? f->charcount : 256, f->height);
}

/* ---- the console driver ------------------------------------------------------ */

static const char *glass_startup(void)
{
	return "rp2350-glass";
}

static void glass_init(struct vc_data *vc, bool init)
{
	vc->vc_can_do_color = 1;
	vc->vc_complement_mask = 0x7700;
	vc->vc_hi_font_mask = 0;
	vc->vc_font.width = g.cw;
	vc->vc_font.height = g.ch;
	vc->vc_font.charcount = RP_GLASS_FONT_GLYPHS;
	vc->vc_cell_height = g.ch;
	vc->vc_scan_lines = g.height;
	vc->vc_display_fg = &g.fg;
	if (!g.fg)
		g.fg = vc;
	/*
	 * Taking a console over (visual_init) drops its Unicode map; without
	 * one every character past ASCII, box drawing too, shows as '?'. The
	 * font is CP437-ordered, as the default map expects (fbcon, vgacon
	 * do the same).
	 */
	if (!*vc->uni_pagedict_loc)
		con_set_default_unimap(vc);
	if (init) {
		vc->vc_cols = g.cols;
		vc->vc_rows = g.rows;
	} else {
		vc_resize(vc, g.cols, g.rows);
	}
}

static void glass_deinit(struct vc_data *vc)
{
	if (g.fg == vc)
		g.fg = NULL;
	if (g.shown == vc)
		g.shown = NULL;
}

/* the grid's cell for (x, y), if it has one */
static u16 *glass_cell(unsigned int y, unsigned int x)
{
	if (y >= g.rows || x >= g.cols)
		return NULL;
	return g.grid + y * g.cols + x;
}

static void glass_clear(struct vc_data *vc, unsigned int y, unsigned int x, unsigned int count)
{
	u16 *p = glass_cell(y, x);
	u16 *end = g.grid + g.cols * g.rows;

	if (!glass_draws(vc) || !p)
		return;
	while (count-- && p < end)
		WRITE_ONCE(*p++, vc->vc_video_erase_char);
}

static void glass_putcs(struct vc_data *vc, const u16 *s, unsigned int count, unsigned int y,
			unsigned int x)
{
	u16 *p = glass_cell(y, x);

	if (!glass_draws(vc) || !p)
		return;
	if (count > g.cols - x)
		count = g.cols - x;
	while (count--)
		WRITE_ONCE(*p++, scr_readw(s++));
}

static void glass_putc(struct vc_data *vc, u16 ca, unsigned int y, unsigned int x)
{
	glass_putcs(vc, &ca, 1, y, x);
}

static void glass_cursor(struct vc_data *vc, bool enable)
{
	unsigned int h = g.ch, first;

	if (!glass_draws(vc))
		return;
	if (!enable || CUR_SIZE(vc->vc_cursor_type) == CUR_NONE) {
		glass_wr(RP_GLASS_CURSOR_SHAPE_OFF, 0);
		return;
	}
	switch (CUR_SIZE(vc->vc_cursor_type)) {
	case CUR_LOWER_THIRD:
		first = h * 2 / 3;
		break;
	case CUR_LOWER_HALF:
		first = h / 2;
		break;
	case CUR_TWO_THIRDS:
		first = h / 3;
		break;
	case CUR_BLOCK:
		first = 0;
		break;
	default:	/* underline */
		first = h > 8 ? h - 2 : h - 1;
		break;
	}
	glass_wr(RP_GLASS_CURSOR_OFF, vc->state.x | vc->state.y << 16);
	glass_wr(RP_GLASS_CURSOR_SHAPE_OFF, first | (h - 1) << 8 | RP_GLASS_CURSOR_SHOWN);
}

/* the grid scrolled as the VT layer then scrolls its buffer (false: it does) */
static bool glass_scroll(struct vc_data *vc, unsigned int t, unsigned int b, enum con_scroll dir,
			 unsigned int lines)
{
	unsigned int cols = g.cols, i;
	u16 *clear;

	if (!glass_draws(vc) || b > g.rows || t >= b || !lines)
		return false;
	if (lines > b - t)
		lines = b - t;
	if (dir == SM_UP) {
		memmove(g.grid + t * cols, g.grid + (t + lines) * cols, (b - t - lines) * cols * 2);
		clear = g.grid + (b - lines) * cols;
	} else {
		memmove(g.grid + (t + lines) * cols, g.grid + t * cols, (b - t - lines) * cols * 2);
		clear = g.grid + t * cols;
	}
	for (i = 0; i < lines * cols; i++)
		WRITE_ONCE(clear[i], vc->vc_video_erase_char);
	return false;
}

/*
 * The area as the console has it: its font (a program's framebuffer may
 * have been over it), the grid's shape, text shown and the pairs.
 */
static void glass_take_back(void)
{
	glass_put_font();
	glass_wr(RP_GLASS_GRID_SIZE_OFF, g.cols | g.rows << 16);
	glass_wr(RP_GLASS_CELL_OFF, g.cw | g.ch << 8);
	glass_wr(RP_GLASS_OWNER_OFF, RP_GLASS_OWNER_TEXT);
	glass_put_palette();
	/* nothing of the last framebuffer's for the next: its pointer, its flip */
	glass_wr(RP_GLASS_POINTER_OFF, 0);
	glass_wr(RP_GLASS_SHOW_AT_OFF, 0);
}

/*
 * Another console on view. From one in graphics mode with a framebuffer
 * (an X server's), the next has the area as text first, whatever its own
 * mode: a program in graphics mode (glassterm) draws with the console's
 * font, and an X server takes the area again when it is told it has the
 * console (VT_PROCESS), after this.
 */
/*
 * A console to draw (the VT layer calls this on switches, and on redraws
 * of the console on view: a font or mode change). A framebuffer program's
 * console redrawn keeps its framebuffer; any other console, or that one
 * back in text mode, takes the area back.
 */
static bool glass_switch(struct vc_data *vc)
{
	bool same = vc == g.shown;

	g.shown = vc;
	if (glass_rd(RP_GLASS_OWNER_OFF) == RP_GLASS_OWNER_FB && (!same || vc->vc_mode == KD_TEXT))
		glass_take_back();
	return true;	/* redraw it all */
}

/*
 * Blanking, or (mode_switch) the console going into graphics mode (blank)
 * or back out of it. Into it: the display on, the area the program's.
 * Out: the console's grid, pairs and cursor back, and a redraw.
 */
static bool glass_blank(struct vc_data *vc, enum vesa_blank_mode blank, bool mode_switch)
{
	if (!mode_switch) {
		glass_wr(RP_GLASS_FLAGS_OFF, blank ? RP_GLASS_FLAG_BLANK : 0);
		return false;
	}
	glass_wr(RP_GLASS_FLAGS_OFF, 0);
	if (blank)
		return false;
	glass_take_back();
	return true;
}

static int glass_font_set(struct vc_data *vc, const struct console_font *font, unsigned int vpitch,
			  unsigned int flags)
{
	int rc = glass_set_font(font->data, font->width, font->height, font->charcount, vpitch);

	if (!rc)
		strscpy(font_name, "(loaded)", sizeof(font_name));
	return rc;
}

static int glass_font_get(struct vc_data *vc, struct console_font *font, unsigned int vpitch)
{
	unsigned int pitch = DIV_ROUND_UP(g.cw, 8), gl, r;

	if (vpitch < g.ch)
		return -EINVAL;
	font->width = g.cw;
	font->height = g.ch;
	font->charcount = RP_GLASS_FONT_GLYPHS;
	if (!font->data)
		return 0;
	for (gl = 0; gl < RP_GLASS_FONT_GLYPHS; gl++)
		for (r = 0; r < g.ch; r++) {
			u16 bits = g.font[gl * RP_GLASS_FONT_ROWS + r];
			u8 *row = font->data + (gl * vpitch + r) * pitch;

			row[0] = bits >> 8;
			if (pitch > 1)
				row[1] = bits;
		}
	return 0;
}

static int glass_font_default(struct vc_data *vc, struct console_font *font, const char *name)
{
	const struct font_desc *f = name ? find_font(name) : find_font("VGA8x16");
	int rc;

	if (!f)
		f = get_default_font(g.width, g.height, NULL, NULL);
	rc = glass_set_font_desc(f);
	if (rc)
		return rc;
	strscpy(font_name, f->name, sizeof(font_name));
	font->width = f->width;
	font->height = f->height;
	return 0;
}

/* the grid's shape is the font's: no other (stty, VT_RESIZE) */
static int glass_resize(struct vc_data *vc, unsigned int width, unsigned int height, bool from_user)
{
	return width == g.cols && height == g.rows ? 0 : -EINVAL;
}

/* the VT's colour map (ANSI order) onto the attribute colours, as vgacon */
static void glass_set_palette(struct vc_data *vc, const unsigned char *table)
{
	int i;

	if (!con_is_visible(vc))
		return;
	for (i = 0; i < 16; i++)
		g.palette[table[i] & 15] = RGB332(vc->vc_palette[3 * i], vc->vc_palette[3 * i + 1],
						  vc->vc_palette[3 * i + 2]);
	if (vc->vc_mode == KD_TEXT)
		glass_put_palette();	/* else when the console takes the area back */
}

static const struct consw glass_con = {
	.owner = THIS_MODULE,
	.con_startup = glass_startup,
	.con_init = glass_init,
	.con_deinit = glass_deinit,
	.con_clear = glass_clear,
	.con_putc = glass_putc,
	.con_putcs = glass_putcs,
	.con_cursor = glass_cursor,
	.con_scroll = glass_scroll,
	.con_switch = glass_switch,
	.con_blank = glass_blank,
	.con_font_set = glass_font_set,
	.con_font_get = glass_font_get,
	.con_font_default = glass_font_default,
	.con_resize = glass_resize,
	.con_set_palette = glass_set_palette,
};

/* ---- the font by name: rp2350_glass.font -------------------------------------- */

static int font_param_set(const char *val, const struct kernel_param *kp)
{
	char name[32];
	const struct font_desc *f;
	int rc;

	strscpy(name, val, sizeof(name));
	strim(name);
	f = find_font(name);
	if (!f)
		return -ENOENT;
	if (!g.up) {
		/* at boot (the command line), before probe: just the name */
		strscpy(font_name, f->name, sizeof(font_name));
		return 0;
	}
	console_lock();
	if (vc_cons[fg_console].d && vc_is_sel(vc_cons[fg_console].d))
		clear_selection();
	rc = glass_set_font_desc(f);
	console_unlock();
	if (!rc)
		strscpy(font_name, f->name, sizeof(font_name));
	return rc;
}

static int font_param_get(char *buf, const struct kernel_param *kp)
{
	return sysfs_emit(buf, "%s\n", font_name);
}

static const struct kernel_param_ops font_param_ops = {
	.set = font_param_set,
	.get = font_param_get,
};
module_param_cb(font, &font_param_ops, NULL, 0644);
MODULE_PARM_DESC(font, "the console font: a compiled-in font's name (see fonts)");

/* the compiled-in fonts that fit a cell (read only) */
static int fonts_param_get(char *buf, const struct kernel_param *kp)
{
	static const char *const names[] = {
		"VGA8x8", "VGA8x16", "PEARL8x8", "ProFont6x11", "7x14", "10x18", "SUN8x16",
		"SUN12x22", "Acorn8x8", "MINI4x6", "6x10", "TER16x32", "6x8",
	};
	int i, n = 0;

	for (i = 0; i < ARRAY_SIZE(names); i++) {
		const struct font_desc *f = find_font(names[i]);

		if (f && !glass_check_font(f->width, f->height, f->charcount ? f->charcount : 256))
			n += sysfs_emit_at(buf, n, "%s%s", n ? " " : "", f->name);
	}
	return n + sysfs_emit_at(buf, n, "\n");
}

static const struct kernel_param_ops fonts_param_ops = {
	.get = fonts_param_get,
};
module_param_cb(fonts, &fonts_param_ops, NULL, 0444);
MODULE_PARM_DESC(fonts, "the compiled-in fonts this display can use");

/* ---- the mode: rp2350_glass.mode, modes, boot_mode ------------------------- */

/* Ask core 1 for mode `n` (0: off) and wait for it: a block or two (8
 * lines each), and its loop's next pass. */
static int glass_change_mode(unsigned int n)
{
	u32 seq = (glass_rd(RP_GLASS_ACK_OFF) >> 16) + 1, ack, size;
	/* what was shown comes back: text, or a program's framebuffer */
	u32 owner = glass_rd(RP_GLASS_OWNER_OFF) == RP_GLASS_OWNER_FB ? RP_GLASS_OWNER_FB : RP_GLASS_OWNER_TEXT;
	unsigned long end;

	/*
	 * The new mode starts with core 1's test pattern (owner 0) for
	 * pattern_ms: a capture card seen on a board found the
	 * picture's area from what it showed, and after a mode change with
	 * the console's mostly black screen it found none (no signal) in
	 * 640x480 and 1280x720 at 60 Hz. With the pattern first it keeps the
	 * mode once the text is back.
	 */
	if (n)
		glass_wr(RP_GLASS_OWNER_OFF, 0);
	glass_wr(RP_GLASS_REQUEST_OFF, (seq & 0xffff) << 16 | n);
	end = jiffies + msecs_to_jiffies(500);
	for (;;) {
		ack = glass_rd(RP_GLASS_ACK_OFF);
		if ((ack >> 16) == (seq & 0xffff))
			break;
		if (time_after(jiffies, end))
			return -ETIMEDOUT;
		usleep_range(1000, 2000);
	}
	switch (ack & 0xff) {
	case RP_GLASS_ACK_DONE:
		break;
	case RP_GLASS_ACK_NO_MODE:
		glass_wr(RP_GLASS_OWNER_OFF, owner);
		return -EINVAL;
	default:
		glass_wr(RP_GLASS_OWNER_OFF, owner);
		return -ERANGE;
	}
	g.mode = n;
	if (!n)
		return 0;	/* off: the grid stays, drawn again when it's back */
	msleep(min(pattern_ms, 10000U));
	size = glass_rd(RP_GLASS_SIZE_OFF);
	console_lock();
	if ((size & 0xffff) != g.width || size >> 16 != g.height) {
		g.width = size & 0xffff;
		g.height = size >> 16;
		if (vc_cons[fg_console].d && vc_is_sel(vc_cons[fg_console].d))
			clear_selection();
		glass_refit();	/* the owner too */
		glass_wr(RP_GLASS_OWNER_OFF, owner);
	} else {
		glass_wr(RP_GLASS_OWNER_OFF, owner);
	}
	console_unlock();
	return 0;
}

static int mode_param_set(const char *val, const struct kernel_param *kp)
{
	unsigned int n;
	int rc = kstrtouint(val, 10, &n);

	if (rc)
		return rc;
	if (!g.up)
		return -ENODEV;
	if (n > g.nmodes)
		return -EINVAL;
	mutex_lock(&mode_lock);
	rc = n == g.mode ? 0 : glass_change_mode(n);
	mutex_unlock(&mode_lock);
	return rc;
}

static int mode_param_get(char *buf, const struct kernel_param *kp)
{
	return sysfs_emit(buf, "%u\n", g.mode);
}

static const struct kernel_param_ops mode_param_ops = {
	.set = mode_param_set,
	.get = mode_param_get,
};
module_param_cb(mode, &mode_param_ops, NULL, 0644);
MODULE_PARM_DESC(mode, "the display's mode: a number from modes, 0 off");

/* the modes, one a line: number, width x height, refresh (Hz) */
static int modes_param_get(char *buf, const struct kernel_param *kp)
{
	unsigned int i;
	int n = 0;

	if (!g.up)
		return 0;
	for (i = 0; i < g.nmodes; i++) {
		u32 size = glass_rd(RP_GLASS_MODES_OFF + 4 + 8 * i);
		u32 mhz = glass_rd(RP_GLASS_MODES_OFF + 8 + 8 * i);

		n += sysfs_emit_at(buf, n, "%u %ux%u %u\n", i + 1, size & 0xffff, size >> 16,
				   (mhz + 500) / 1000);
	}
	return n;
}

static const struct kernel_param_ops modes_param_ops = {
	.get = modes_param_get,
};
module_param_cb(modes, &modes_param_ops, NULL, 0444);
MODULE_PARM_DESC(modes, "the display's modes: number, size, refresh in Hz");

static int boot_mode_param_get(char *buf, const struct kernel_param *kp)
{
	return sysfs_emit(buf, "%u\n", g.boot_mode);
}

static const struct kernel_param_ops boot_mode_param_ops = {
	.get = boot_mode_param_get,
};
module_param_cb(boot_mode, &boot_mode_param_ops, NULL, 0444);
MODULE_PARM_DESC(boot_mode, "the mode setup chose, which the display started in");

/* ---- /dev/glass: the area for a program in graphics mode ------------------- */

/*
 * nommu: a mapping is direct, the area where it is (rp2350-pio.c does the
 * same; rp2350-atrans-dev.c opens it in the MPU for ATRANS processes).
 * At most RP_GLASS_MAP bytes (page-aligned), the header and the
 * framebuffer: core 1's part starts on the next page.
 */
static unsigned long glass_get_unmapped_area(struct file *f, unsigned long addr, unsigned long len,
					     unsigned long pgoff, unsigned long flags)
{
	if (pgoff || len > PAGE_ALIGN(RP_GLASS_MAP))
		return -EINVAL;
	return g.phys;
}

static int glass_mmap(struct file *f, struct vm_area_struct *vma)
{
	unsigned long size = vma->vm_end - vma->vm_start;

	if (!(vma->vm_flags & VM_SHARED) || vma->vm_pgoff || size > PAGE_ALIGN(RP_GLASS_MAP))
		return -EINVAL;
	vm_flags_set(vma, VM_DONTEXPAND | VM_DONTDUMP);
	return remap_pfn_range(vma, vma->vm_start, g.phys >> PAGE_SHIFT, size, vma->vm_page_prot);
}

static unsigned int glass_mmap_capabilities(struct file *f)
{
	return NOMMU_MAP_DIRECT | NOMMU_MAP_READ | NOMMU_MAP_WRITE;
}

/*
 * RP_GLASS_PRESENT: DMA channel 7 (0, 1 and 5 are the display's, 2 the
 * radio's, 3 and 4 the SD card's, 6 the sound's, all on core 1; 12-15
 * rp2350-pio.c's). Not 6: the sound's DMA runs endlessly on it, and a
 * copy here took it over, which silenced the sound until a reboot.
 *
 * The source is read by the XIP block's streaming FIFO, which the DMA
 * reads through XIP_AUX: a DMA reading PSRAM itself would hold the DMA's
 * one read port for each access, starving core 1's channels (the display
 * loses sync); the stream fetches in the QMI's idle cycles and the DMA
 * only waits on the FIFO's DREQ. It reads the block at its kernel address
 * (ATRANS5/6, fixed: not the window, which shows whichever process runs).
 * The stream translates every address, the untranslated alias's
 * (0x1c000000) too, so a block in the high pool past the kernel's RAM
 * can't be streamed: it is moved into the kernel's RAM first
 * (atrans_pool_lower). Uncached, so what the caller wrote is cleaned out of the XIP cache
 * first (its lines are tagged with window addresses). The mmap lock, held for reading, keeps the block where it is:
 * growing it takes the lock for writing, swapping it out a write trylock.
 */
#define GLASS_DMA_CH		7
#define GLASS_DMA		((void __iomem *)0x50000000 + 0x40 * GLASS_DMA_CH)
#define GLASS_DMA_READ		0x00
#define GLASS_DMA_WRITE		0x04
#define GLASS_DMA_COUNT		0x08
#define GLASS_DMA_CTRL		0x0c
#define  GLASS_DMA_BUSY		BIT(26)
#define GLASS_DMA_ABORT		((void __iomem *)0x50000000 + 0x464)
#define XIP_STAT		((void __iomem *)0x400c8008)
#define  XIP_STAT_FIFO_EMPTY	BIT(1)
#define XIP_STREAM_ADDR		((void __iomem *)0x400c8014)
#define XIP_STREAM_CTR		((void __iomem *)0x400c8018)
#define XIP_STREAM_FIFO		((void __iomem *)0x400c801c)
#define XIP_AUX_STREAM		0x50500000	/* the FIFO, for the DMA */
#define XIP_NOCACHE		0x04000000	/* 0x1x.. -> its uncached alias */
#define DREQ_XIP_STREAM		0x31

static DEFINE_MUTEX(present_lock);

/* rp2350-glass.h: a flash erase or program waits for a copy to finish,
 * and holds the next one off */
void rp2350_glass_copies_hold(void)
{
	mutex_lock(&present_lock);
}

void rp2350_glass_copies_release(void)
{
	mutex_unlock(&present_lock);
}

/* the last copy's time and the wait for its frame, µs (debugging) */
static unsigned int present_us, present_wait_us;
module_param(present_us, uint, 0444);
module_param(present_wait_us, uint, 0444);

/*
 * present_vblank (an experiment, off by default): the copy starts as soon
 * as core 1 has read the frame's last picture block, and an hrtimer
 * checks, every VBL_SAMPLE_NS while it runs, that it stays ahead of core 1.
 *
 * Core 1 reads the framebuffer a block (4 lines) at a time, in its NMI:
 * when CH_CTRL's READ_ADDR says block k (list::target), core 1 is filling
 * picture block k - first (fb_nmi). So a copy is late if, while READ_ADDR
 * says a picture block, the copy hasn't yet written all of that block's
 * rows it is to write: core 1 may have read old rows into a frame that
 * also shows new ones (a tear). Between two samples READ_ADDR may have
 * moved on; if the copy was short of the new block at the earlier sample
 * but past it at this one, that is counted as "maybe" (it can't be told).
 *
 *   echo 1 > /sys/module/rp2350_glass/parameters/present_vblank   (2: control)
 *   cat /sys/module/rp2350_glass/parameters/vbl_stats   (echo 0 > resets)
 */
#define GLASS_LIST_OFF		0x26200	/* area::LIST, core 1's DMA list */
#define CORE1_CTRL_READ		((void __iomem *)0x50000000)	/* CH_CTRL READ_ADDR */
#define FB_BLOCK_LINES		4
#define VBL_SAMPLE_NS		20000
#define VBL_WAIT_NS		400000
/* core 1's copy states (RP_GLASS_COPY_STATUS_OFF, boot/src/video.rs) */
#define COPY_IDLE		0
#define COPY_WAITING		1
#define COPY_READING		2
#define COPY_REST		3

/* RP_GLASS_CHASE: watch each copy as the presents above are (costly: an
 * interrupt each 20 us while it runs) */
static bool vbl_check;
module_param(vbl_check, bool, 0644);

/* 1: start at the picture's end; 2 (a control, expected late): at its
 * start, when the old path started (RP_GLASS_CHASE checks with vbl_check) */
static unsigned int present_vblank;
module_param(present_vblank, uint, 0644);
/* mode 1: the picture block core 1 is to be at as the copy starts (120,
 * the picture's end, or earlier: from about the middle a top-down copy
 * can't catch core 1 before the frame ends) */
static unsigned int vbl_start_block = 120;
module_param(vbl_start_block, uint, 0644);

static struct vbl {
	struct hrtimer t;
	struct completion done;
	u32 list, fp, nb, stride, fb;	/* the list, the picture's blocks, the framebuffer */
	u32 d0, d1, words;		/* the copy: where to, how many words */
	int state;			/* 0: wait for the picture, 1: for its end, 2: copying, 3: go,
					 * 4: the control's wait for a blank */
	bool control;			/* start as the picture starts */
	bool chase;			/* core 1 feeds it behind its reads (RP_GLASS_CHASE) */
	u32 prev_written, prev_idx;
	ktime_t last, t_start, t_end;
	/* this copy's */
	int min_margin;			/* rows ahead of core 1, the least */
	u32 late, maybe, samples, max_gap_ns, start_idx;
	u32 start_gap_ns;		/* the start: at most this after the picture's end */
	ktime_t prev_tick;
	int late_row, late_idx;		/* the first late sample: rows written, block */
	u32 start_block;		/* vbl_start_block, for this copy */
	bool same_frame;		/* core 1 still in the frame the copy started in */
	u32 start_frames;		/* core 1's frame count then */
	u32 early, maybe_early;		/* the copy past rows core 1 had yet to read */
} vbl;

/* the last few late or maybe copies: how they went */
#define VBL_LOG 16
static struct vbl_log {
	u32 n, start_idx, start_gap_us, kbps, max_gap_us, late, maybe;
	int late_row, late_idx, min_margin;
	u32 early;
} vlog[VBL_LOG];
static u32 vlog_n;

/* all copies' since the last reset */
static struct {
	u32 presents, late_presents, maybe_presents, late, maybe, timeouts, samples;
	u32 early, maybe_early, early_presents;
	u32 starts_off;			/* copies not started at the picture's end */
	int min_margin;
	u32 max_gap_ns, max_copy_us, last_copy_us, min_kbps, last_wait_us;
} vs = { .min_margin = INT_MAX, .min_kbps = UINT_MAX };

static int vbl_stats_get(char *buf, const struct kernel_param *kp)
{
	return sysfs_emit(buf,
		"presents %u late_presents %u maybe_presents %u late_samples %u maybe_samples %u\n"
		"min_margin_rows %d samples %u max_gap_us %u starts_off %u timeouts %u\n"
		"copy_us_max %u copy_us_last %u kbps_min %u wait_us_last %u\n"
		"early_presents %u early_samples %u maybe_early_samples %u\n",
		vs.presents, vs.late_presents, vs.maybe_presents, vs.late, vs.maybe,
		vs.min_margin == INT_MAX ? 0 : vs.min_margin, vs.samples, vs.max_gap_ns / 1000,
		vs.starts_off, vs.timeouts, vs.max_copy_us, vs.last_copy_us,
		vs.min_kbps == UINT_MAX ? 0 : vs.min_kbps, vs.last_wait_us,
		vs.early_presents, vs.early, vs.maybe_early);
}

static int vbl_log_get(char *buf, const struct kernel_param *kp)
{
	u32 i, k, n = min_t(u32, vlog_n, VBL_LOG);
	int len = 0;

	len += sysfs_emit_at(buf, len, "present start_idx start_gap_us kbps max_gap_us late maybe late_row late_block min_margin early\n");
	for (i = 0; i < n; i++) {
		struct vbl_log *l = &vlog[(vlog_n - n + i) % VBL_LOG];

		k = len;
		len += sysfs_emit_at(buf, len, "%u %u %u %u %u %u %u %d %d %d %u\n", l->n, l->start_idx,
				     l->start_gap_us, l->kbps, l->max_gap_us, l->late, l->maybe,
				     l->late_row, l->late_idx, l->min_margin, l->early);
		if (len == k)
			break;
	}
	return len;
}

static const struct kernel_param_ops vbl_log_ops = {
	.get = vbl_log_get,
};
module_param_cb(vbl_log, &vbl_log_ops, NULL, 0444);

static int vbl_stats_set(const char *val, const struct kernel_param *kp)
{
	vlog_n = 0;
	memset(&vs, 0, sizeof(vs));
	vs.min_margin = INT_MAX;
	vs.min_kbps = UINT_MAX;
	return 0;
}

static const struct kernel_param_ops vbl_stats_ops = {
	.get = vbl_stats_get,
	.set = vbl_stats_set,
};
module_param_cb(vbl_stats, &vbl_stats_ops, NULL, 0644);

static u32 vbl_idx(void)
{
	return (readl(CORE1_CTRL_READ) - vbl.list) / 16;
}

static enum hrtimer_restart vbl_tick(struct hrtimer *t)
{
	struct vbl *v = &vbl;
	/* the copy's place before core 1's for the late checks (it can only
	 * have got further), after it for the early ones */
	u32 written = readl(GLASS_DMA + GLASS_DMA_WRITE), idx = vbl_idx(), need, fend;
	u32 written_after = readl(GLASS_DMA + GLASS_DMA_WRITE);
	bool pic = idx >= v->fp && idx < v->fp + v->nb;
	ktime_t now = ktime_get(), prev = v->prev_tick;
	bool late_phase;
	u64 gap;

	v->prev_tick = now;

	if (v->chase)
		goto check;
	if (v->state == 4) {
		/* the control: from a blank, so it goes as a picture starts */
		hrtimer_forward_now(t, ns_to_ktime(VBL_SAMPLE_NS));
		if (pic)
			return HRTIMER_RESTART;
		v->state = 0;
		return HRTIMER_RESTART;
	}
	if (v->state == 0) {
		if (!pic) {
			hrtimer_forward_now(t, ns_to_ktime(v->control ? VBL_SAMPLE_NS : VBL_WAIT_NS));
			return HRTIMER_RESTART;
		}
		v->state = v->control ? 3 : 1;
	}
	if (v->state == 1 || v->state == 3) {
		if (pic && v->state == 1 && idx < v->fp + v->start_block) {
			/* a block is 4 lines, about 127 us: sleep until close */
			u32 left = v->fp + v->start_block - idx;
			u64 ns = left > 3 ? (u64)(left - 3) * 120000 : VBL_SAMPLE_NS;

			hrtimer_forward_now(t, ns_to_ktime(ns));
			return HRTIMER_RESTART;
		}
		/* core 1 is done with this frame's picture: go */
		writel(v->words, XIP_STREAM_CTR);
		v->start_gap_ns = ktime_to_ns(ktime_sub(now, prev));
		v->t_start = now;
		v->last = now;
		v->start_idx = idx;
		v->prev_written = v->d0;
		v->prev_idx = idx;
		v->same_frame = pic && !v->control;
		v->start_frames = glass_rd(RP_GLASS_FRAMES_OFF);
		v->state = 2;
		hrtimer_forward_now(t, ns_to_ktime(VBL_SAMPLE_NS));
		return HRTIMER_RESTART;
	}
check:
	/* copying: where it is against where core 1 is */
	if (v->chase) {
		/* core 1's state and the rows it has read, read after the
		 * copy's place: what it let the stream have then is no more */
		u32 st = glass_rd(RP_GLASS_COPY_STATUS_OFF), cs = st & 0xff;
		u32 lim = cs == COPY_READING ? v->fb + (st >> 16) * v->stride : v->d0;

		/* where core 1 is, read after its state: read before it, a
		 * block that state's NMI had already moved past */
		idx = vbl_idx();
		pic = idx >= v->fp && idx < v->fp + v->nb;

		/* the frame showing the old picture is the one the status was
		 * written in (core 1 goes idle once all is given the stream,
		 * and writes it no more): past it, the copy must be ahead */
		late_phase = cs == COPY_REST ||
			     (cs == COPY_READING && (st >> 8 & 0xff) != (glass_rd(RP_GLASS_FRAMES_OFF) & 0xff));
		if (!late_phase) {
			/* the frame that shows the old picture: not past what
			 * core 1 says it has read, nor what it can have */
			u32 hb = v->fb + (idx - v->fp + 1) * FB_BLOCK_LINES * v->stride;

			/* (the copy's place starts at its first row) */
			if (written > max(lim, v->d0) && lim < v->d1)
				v->early++;
			else if (cs == COPY_READING && pic && written > max(hb, v->d0) && hb < v->d1)
				v->early++;
		}
		goto late;
	}
	/* a sample can come late enough to miss the blank between two
	 * pictures: core 1's frame count says a new one has started
	 * (it counts as it starts the picture's first block) */
	if (v->same_frame && (glass_rd(RP_GLASS_FRAMES_OFF) != v->start_frames || idx < v->prev_idx)) {
		u32 pbs = v->fb + (v->prev_idx - v->fp) * FB_BLOCK_LINES * v->stride;

		if (written_after > max(pbs, v->d0) && pbs < v->d1)
			v->maybe_early++;
		v->same_frame = false;
	}
	if (v->same_frame) {
		/* this frame shows the old picture: core 1 must read none
		 * of the new rows (it is reading block idx, from its start;
		 * since the last sample, from prev_idx's at least) */
		u32 pbs = v->fb + (v->prev_idx - v->fp) * FB_BLOCK_LINES * v->stride;

		if (pic) {
			u32 bs = v->fb + (idx - v->fp) * FB_BLOCK_LINES * v->stride;

			if (written_after > max(bs, v->d0) && bs < v->d1)
				v->early++;
			else if (written_after > max(pbs, v->d0) && pbs < v->d1)
				v->maybe_early++;
		} else {
			if (written_after > max(pbs, v->d0) && pbs < v->d1)
				v->maybe_early++;
			v->same_frame = false;
		}
	}
	late_phase = !v->same_frame;
late:
	if (late_phase && pic) {
		fend = v->fb + (idx - v->fp + 1) * FB_BLOCK_LINES * v->stride;
		need = clamp(fend, v->d0, v->d1);
		if (written < v->d1) {
			int m = ((int)written - (int)fend) / (int)v->stride;

			if (m < v->min_margin)
				v->min_margin = m;
		}
		if (written < need) {
			if (!v->late++) {
				v->late_row = (int)(written - v->fb) / (int)v->stride;
				v->late_idx = idx - v->fp;
			}
		} else if (idx != v->prev_idx && v->prev_written < need) {
			v->maybe++;
		}
	}
	gap = ktime_to_ns(ktime_sub(now, v->last));
	if (gap > v->max_gap_ns)
		v->max_gap_ns = gap;
	v->last = now;
	v->prev_written = written;
	v->prev_idx = idx;
	v->samples++;
	if (readl(GLASS_DMA + GLASS_DMA_CTRL) & GLASS_DMA_BUSY ||
	    (v->chase && glass_rd(RP_GLASS_COPY_OFF))) {
		hrtimer_forward_now(t, ns_to_ktime(VBL_SAMPLE_NS));
		return HRTIMER_RESTART;
	}
	v->t_end = now;
	complete(&v->done);
	return HRTIMER_NORESTART;
}

/* a framebuffer row's bytes: 640 or 320 pixels of 2, 4 or 8 bits */
static u32 glass_stride_for(u32 fmt)
{
	return (fmt & 0xff00 ? 320 : 640) * (fmt & 0xff) / 8;
}

/* a framebuffer's rows: 480, or 320 wide 200 (240 with bit 9) */
static u32 glass_rows_for(u32 fmt)
{
	return !(fmt & 0xff00) ? 480 : fmt & 0x200 ? 240 : 200;
}

/*
 * RP_GLASS_CHASE: the copy (DMA_CH armed, the stream set up, its count
 * 0) given core 1, which feeds the stream rows behind its reads.
 */
static void chase_arm(u32 off, u32 len, u32 stride)
{
	glass_wr(RP_GLASS_COPY_STATUS_OFF, COPY_IDLE);
	dsb(sy);
	glass_wr(RP_GLASS_COPY_OFF, off / stride | (off + len) / stride << 16);
}

/* a copy given up on: core 1 drops it at its next frame's start */
static void chase_drop(void)
{
	u32 frames = glass_rd(RP_GLASS_FRAMES_OFF);
	unsigned long end = jiffies + msecs_to_jiffies(40);

	glass_wr(RP_GLASS_COPY_OFF, 0);
	while (glass_rd(RP_GLASS_FRAMES_OFF) == frames && time_before(jiffies, end))
		usleep_range(500, 1000);
}

/*
 * The copy (DMA_CH armed, the stream set up, XIP_STREAM_CTR not yet
 * written) from the next picture's end, or given core 1 (chase), watched.
 * present_lock held.
 */
static long glass_present_vbl(u32 off, u32 len, u32 stride, ktime_t t0, bool chase)
{
	u32 size = glass_rd(RP_GLASS_SIZE_OFF), h = size >> 16;
	struct vbl *v = &vbl;
	u32 us, kbps;
	long rc = 0;

	if (!stride)
		return -EINVAL;
	v->list = (u32)g.phys + GLASS_LIST_OFF;
	v->fp = 3 + (h > 480);		/* list::FIRST_ACTIVE, then a top border */
	v->nb = 480 / FB_BLOCK_LINES;
	v->stride = stride;
	v->fb = (u32)g.phys + RP_GLASS_FB;
	v->d0 = v->fb + off;
	v->d1 = v->d0 + len;
	v->words = len / 4;
	v->control = !chase && present_vblank == 2;
	v->chase = chase;
	v->state = v->control ? 4 : 0;
	v->min_margin = INT_MAX;
	v->late = v->maybe = v->samples = v->max_gap_ns = 0;
	v->early = v->maybe_early = 0;
	v->start_block = min(vbl_start_block, v->nb);
	reinit_completion(&v->done);
	if (chase) {
		v->t_start = v->last = v->prev_tick = ktime_get();
		v->start_idx = vbl_idx();
		v->prev_written = v->d0;
		v->prev_idx = v->fp - 1;
		chase_arm(off, len, stride);
	}
	hrtimer_start(&v->t, ns_to_ktime(VBL_SAMPLE_NS), HRTIMER_MODE_REL);
	if (!wait_for_completion_timeout(&v->done, msecs_to_jiffies(100))) {
		hrtimer_cancel(&v->t);
		vs.timeouts++;
		return -ETIMEDOUT;
	}
	us = ktime_us_delta(v->t_end, v->t_start);
	kbps = us ? (u32)div_u64((u64)len * 1000, us) : 0;	/* bytes/ms = KB/s */
	vs.presents++;
	vs.late += v->late;
	vs.maybe += v->maybe;
	vs.late_presents += !!v->late;
	vs.early += v->early;
	vs.maybe_early += v->maybe_early;
	vs.early_presents += !!(v->early || v->maybe_early);
	vs.maybe_presents += !!v->maybe;
	vs.samples += v->samples;
	vs.starts_off += !chase && v->start_idx != v->fp + (v->control ? 0 : v->start_block);
	if (v->min_margin < vs.min_margin)
		vs.min_margin = v->min_margin;
	if (v->max_gap_ns > vs.max_gap_ns)
		vs.max_gap_ns = v->max_gap_ns;
	if (us > vs.max_copy_us)
		vs.max_copy_us = us;
	vs.last_copy_us = us;
	if (kbps < vs.min_kbps)
		vs.min_kbps = kbps;
	vs.last_wait_us = ktime_us_delta(v->t_start, t0);
	if (v->late || v->maybe || v->early || v->maybe_early) {
		struct vbl_log *l = &vlog[vlog_n++ % VBL_LOG];

		l->n = vs.presents;
		l->start_idx = v->start_idx;
		l->start_gap_us = v->start_gap_ns / 1000;
		l->kbps = kbps;
		l->max_gap_us = v->max_gap_ns / 1000;
		l->late = v->late;
		l->maybe = v->maybe;
		l->late_row = v->late ? v->late_row : -1;
		l->late_idx = v->late ? v->late_idx : -1;
		l->min_margin = v->min_margin;
		l->early = v->early + v->maybe_early;
	}
	return rc;
}

static long glass_present(struct rp_glass_present __user *up, bool chase)
{
	struct rp_glass_present p;
	struct mm_struct *mm = current->mm;
	unsigned long kva, size, flags, end;
	u32 frames, src;
	ktime_t t0, t1;
	bool vblank;
	long rc = 0;

	if (copy_from_user(&p, up, sizeof(p)))
		return -EFAULT;
	if (!p.len || ((p.src | p.off | p.len) & 3) || p.off > RP_GLASS_MAP - RP_GLASS_FB ||
	    p.len > RP_GLASS_MAP - RP_GLASS_FB - p.off)
		return -EINVAL;
	if (!mm || !mm->context.atrans)
		return -EINVAL;
	if (mm->context.atrans->slot)
		return -EOPNOTSUPP;
	if (glass_rd(RP_GLASS_OWNER_OFF) != RP_GLASS_OWNER_FB)
		return -EBUSY;
	if (chase && !(glass_rd(RP_GLASS_FEATURES_OFF) & RP_GLASS_FEATURE_COPY))
		return -EOPNOTSUPP;
	/* Keep swap-in and pool lowering outside present_lock so we never invert
	 * present_lock against JFFS2/flash locks (rp2350_glass_copies_hold takes
	 * present_lock under rpfl_lock / JFFS2 semaphores). */
	{
		int tries;

		for (tries = 0; tries < 2; tries++) {
			if (!mm->context.atrans_kva)
				rp2350_atrans_swap_self(ATRANS_SWIN_UACCESS);
			if (mm->context.atrans_kva && !block_direct(mm->context.atrans_kva))
				atrans_pool_lower(mm);
			if (mutex_lock_interruptible(&present_lock))
				return -EINTR;
			if (glass_rd(RP_GLASS_OWNER_OFF) != RP_GLASS_OWNER_FB) {
				mutex_unlock(&present_lock);
				return -EBUSY;
			}
			if (mmap_read_lock_killable(mm)) {
				mutex_unlock(&present_lock);
				return -EINTR;
			}
			if (mm->context.atrans_kva && block_direct(mm->context.atrans_kva))
				break;
			if (tries == 0) {
				mmap_read_unlock(mm);
				mutex_unlock(&present_lock);
				continue;
			}
			break;
		}
	}
	kva = mm->context.atrans_kva;
	size = mm->context.atrans_size;
	if (!kva || p.src < ATRANS_WINDOW + ATRANS_TPSIZE || p.src - ATRANS_WINDOW >= size ||
	    p.len > size - (p.src - ATRANS_WINDOW)) {
		rc = -EFAULT;
		goto out;
	}
	/* still in the high pool (no room in the kernel's RAM, or back from
	 * swap there meanwhile): the stream would show kernel memory */
	if (!block_direct(kva)) {
		rc = -ENOMEM;
		goto out;
	}
	/* Snapshot format geometry after locking so user writes to the mmap'd
	 * glass header cannot cause a divide-by-zero in chase_arm/vbl_tick. */
	{
		u32 fmt = glass_rd(RP_GLASS_FB_FORMAT_OFF);
		u32 stride = glass_stride_for(fmt);
		u32 rows = glass_rows_for(fmt);

		if (chase && (!stride || p.off % stride || p.len % stride ||
			      glass_rd(RP_GLASS_SHOWN_AT_OFF) ||
			      p.off + p.len > stride * rows)) {
			rc = -EINVAL;
			goto out;
		}
		t0 = ktime_get();
		/* watched (the checks know 640x480 only, needs valid stride) */
		vblank = !(fmt & 0xff00) && stride && (chase ? vbl_check : present_vblank);
		if (!vblank && !chase) {
			/* as the next frame starts: the copy, faster than the scan, keeps
			 * ahead of it down the screen */
			frames = glass_rd(RP_GLASS_FRAMES_OFF);
			end = jiffies + msecs_to_jiffies(40);
			while (glass_rd(RP_GLASS_FRAMES_OFF) == frames && time_before(jiffies, end))
				usleep_range(200, 400);
			t1 = ktime_get();
			present_wait_us = ktime_us_delta(t1, t0);
		}
		/* what the caller drew, out of the cache (if its block is the one
		 * ATRANS4 shows; else switching away cleaned it) */
		local_irq_save(flags);
		if (loaded == kva)
			xip_flush_all();
		local_irq_restore(flags);
		/* no stream left running, its FIFO empty */
		writel(0, XIP_STREAM_CTR);
		while (!(readl(XIP_STAT) & XIP_STAT_FIFO_EMPTY))
			readl(XIP_STREAM_FIFO);
		src = (u32)(kva + (p.src - ATRANS_WINDOW)) + XIP_NOCACHE;
		writel(src, XIP_STREAM_ADDR);
		writel(XIP_AUX_STREAM, GLASS_DMA + GLASS_DMA_READ);
		writel((u32)g.phys + RP_GLASS_FB + p.off, GLASS_DMA + GLASS_DMA_WRITE);
		writel(p.len / 4, GLASS_DMA + GLASS_DMA_COUNT);
		dsb(sy);
		writel(BIT(0) |				/* EN */
		       2 << 2 |				/* words */
		       BIT(6) |				/* INCR_WRITE (the FIFO stays put) */
		       GLASS_DMA_CH << 13 |		/* CHAIN_TO itself: no chain */
		       DREQ_XIP_STREAM << 17 |		/* paced by the FIFO */
		       BIT(23),				/* IRQ_QUIET */
		       GLASS_DMA + GLASS_DMA_CTRL);
		t1 = ktime_get();
		if (vblank) {
			/* XIP_STREAM_CTR written by vbl_tick, or core 1 (chase) */
			vbl.t_start = t1;
			rc = glass_present_vbl(p.off, p.len, stride, t0, chase);
			t1 = vbl.t_start;
		} else if (chase) {
			chase_arm(p.off, p.len, stride);
		} else {
			writel(p.len / 4, XIP_STREAM_CTR);	/* go */
		}
		end = jiffies + msecs_to_jiffies(100);
		/* done: all written, and (chase) core 1 done with it, so that a next
		 * copy finds it idle; on error (rc != 0), always tear down */
		while (rc || (readl(GLASS_DMA + GLASS_DMA_CTRL) & GLASS_DMA_BUSY) ||
		       (chase && glass_rd(RP_GLASS_COPY_OFF))) {
			if (rc || time_after(jiffies, end)) {
				if (chase)
					chase_drop();
				writel(0, XIP_STREAM_CTR);
				/* RP2350-E5: disabled before the abort, preserving
				 * CHAIN_TO = self so no beat chains to ch 0 */
				writel(GLASS_DMA_CH << 13, GLASS_DMA + GLASS_DMA_CTRL);
				writel(BIT(GLASS_DMA_CH), GLASS_DMA_ABORT);
				while (readl(GLASS_DMA_ABORT) & BIT(GLASS_DMA_CH))
					cpu_relax();
				while (!(readl(XIP_STAT) & XIP_STAT_FIFO_EMPTY))
					readl(XIP_STREAM_FIFO);
				if (!rc)
					rc = -ETIMEDOUT;
				break;
			}
			usleep_range(100, 200);
		}
		present_us = ktime_us_delta(ktime_get(), t1);
	}
out:
	mmap_read_unlock(mm);
	mutex_unlock(&present_lock);
	return rc;
}

/*
 * misc_open leaves the miscdevice in private_data; this file keeps the
 * claimed console there instead (0: none claimed), so clear it.
 */
static int glass_open(struct inode *inode, struct file *f)
{
	f->private_data = NULL;
	return 0;
}

static long glass_ioctl(struct file *f, unsigned int cmd, unsigned long arg)
{
	if (cmd == RP_GLASS_PRESENT || cmd == RP_GLASS_CHASE)
		return glass_present((struct rp_glass_present __user *)arg, cmd == RP_GLASS_CHASE);
	if (cmd == RP_GLASS_CLAIM) {
		if (arg < 1 || arg > MAX_NR_CONSOLES)
			return -EINVAL;
		f->private_data = (void *)arg;
		return 0;
	}
	return -ENOTTY;
}

/*
 * The last close of a file that claimed a console (RP_GLASS_CLAIM: an X
 * server, which puts the console back itself as it ends): if it didn't
 * (it crashed, was killed), the console back to text, its keyboard and
 * switching reset, and the area taken back if it is on view.
 */
static int glass_release(struct inode *inode, struct file *f)
{
	unsigned long n = (unsigned long)f->private_data;
	struct vc_data *vc;

	if (!n)
		return 0;
	console_lock();
	vc = vc_cons[n - 1].d;
	if (vc && vc->vc_mode == KD_GRAPHICS) {
		pr_info("rp2350-glass: console %lu left in graphics mode: back to text\n", n);
		reset_vc(vc);
		if (vc == g.fg)
			redraw_screen(vc, 0);
	}
	console_unlock();
	return 0;
}

static const struct file_operations glass_fops = {
	.owner = THIS_MODULE,
	.open = glass_open,
	.unlocked_ioctl = glass_ioctl,
	.release = glass_release,
	.mmap = glass_mmap,
	.get_unmapped_area = glass_get_unmapped_area,
	.mmap_capabilities = glass_mmap_capabilities,
};

/* ---- probe ----------------------------------------------------------------- */

static int glass_probe(struct platform_device *pdev)
{
	struct resource *res = platform_get_resource(pdev, IORESOURCE_MEM, 0);
	const struct font_desc *f;
	u32 size;
	int rc;

	if (!res || resource_size(res) < RP_GLASS_MAP)
		return -EINVAL;
	g.phys = res->start;
	g.base = devm_memremap(&pdev->dev, res->start, resource_size(res), MEMREMAP_WB);
	if (IS_ERR(g.base))
		return PTR_ERR(g.base);
	if (glass_rd(RP_GLASS_MAGIC_OFF) != RP_GLASS_MAGIC || glass_rd(RP_GLASS_VERSION_OFF) != RP_GLASS_VERSION) {
		dev_info(&pdev->dev, "the display isn't running (core 1)\n");
		return -ENODEV;
	}
	size = glass_rd(RP_GLASS_SIZE_OFF);
	g.width = size & 0xffff;
	g.height = size >> 16;
	g.mode = g.boot_mode = glass_rd(RP_GLASS_MODE_OFF);
	g.nmodes = min_t(u32, glass_rd(RP_GLASS_MODES_OFF), RP_GLASS_MODES_MAX);
	g.font = devm_kcalloc(&pdev->dev, RP_GLASS_FONT_GLYPHS * RP_GLASS_FONT_ROWS,
			      sizeof(*g.font), GFP_KERNEL);
	if (!g.font)
		return -ENOMEM;
	g.grid = g.base + RP_GLASS_GRID;
	memcpy(g.palette, vga_palette, sizeof(g.palette));
	glass_put_palette();
	glass_wr(RP_GLASS_FLAGS_OFF, 0);
	glass_wr(RP_GLASS_CURSOR_SHAPE_OFF, 0);

	f = find_font(font_name);
	if (!f || glass_check_font(f->width, f->height, f->charcount ? f->charcount : 256))
		f = find_font("VGA8x16");
	if (!f)
		f = get_default_font(g.width, g.height, NULL, NULL);
	if (!f)
		return -ENOENT;

	console_lock();
	rc = glass_set_font_desc(f);
	if (!rc)
		rc = do_take_over_console(&glass_con, 0, MAX_NR_CONSOLES - 1, 1);
	console_unlock();
	if (rc) {
		glass_wr(RP_GLASS_OWNER_OFF, 0);
		return rc;
	}
	strscpy(font_name, f->name, sizeof(font_name));
	g.up = true;
	hrtimer_init(&vbl.t, CLOCK_MONOTONIC, HRTIMER_MODE_REL);
	vbl.t.function = vbl_tick;
	init_completion(&vbl.done);
	g.misc.minor = MISC_DYNAMIC_MINOR;
	g.misc.name = "glass";
	g.misc.fops = &glass_fops;
	g.misc.mode = 0600;
	g.misc.parent = &pdev->dev;
	rc = misc_register(&g.misc);
	if (rc)
		dev_warn(&pdev->dev, "no /dev/glass: %d\n", rc);
	dev_info(&pdev->dev, "%ux%u, %ux%u text in %s (mode %u)\n", g.width, g.height, g.cols, g.rows,
		 font_name, glass_rd(RP_GLASS_MODE_OFF));
	return 0;
}

static const struct of_device_id glass_of_match[] = {
	{ .compatible = "raspberrypi,rp2350-glass" },
	{ }
};

static struct platform_driver glass_driver = {
	.probe = glass_probe,
	.driver = {
		.name = "rp2350-glass",
		.of_match_table = glass_of_match,
		.suppress_bind_attrs = true,
	},
};
builtin_platform_driver(glass_driver);
