// SPDX-License-Identifier: MIT
/*
 * glassterm.c - a terminal with 256 colours on the board's HDMI display.
 *
 * Build:  ./build.sh             (glassterm.c with ../lib/vt: vt.c, sb.c,
 *                                lz.c and vtutil.c)
 * Run:    ./glassterm [-c N] [-e COMMAND [ARGS...]]
 *
 * The kernel's console has 16 colours. The display itself takes any of
 * 65536 colours: each character cell names one of 256 colour pairs
 * (foreground and background, RGB565) in the display area core 1 draws
 * from (linux/drivers/rp2350/rp2350-glass.h). glassterm puts the console
 * in graphics mode, which makes the console driver leave the area alone,
 * maps the area (/dev/glass) and draws there itself: a shell (or the
 * command) on a pseudo-terminal, through the terminal emulator tm and
 * xterm use (../lib/vt), so programs see TERM=screen-256color.
 *
 * - Colours: the xterm 256-colour palette, the first 16 the console's VGA
 *   colours. A cell's pair is allocated when it is first drawn; when all
 *   256 are taken, the pairs no cell on screen uses are freed, and if
 *   that isn't enough the nearest pair there is stands in.
 * - Characters: through the console's Unicode map (GIO_UNIMAP), so the
 *   font's line drawing and accented letters work; a character the font
 *   lacks shows as the nearest it has (`stand_in`: rounded corners as
 *   square ones, eighth blocks as halves, braille as shades), or '?'.
 * - Keys: the console's (its keymap, Alt+Fn), turned into what
 *   screen-256color says they are.
 * - Mouse: the first evdev device that moves (/dev/input/event*: the USB
 *   mice, rp2350-kbd.c). It shows as a cell in reverse colours once it
 *   moves, until a key is typed. A program that asks for the mouse (xterm's
 *   modes 1000, 1002, 1003, with 1006's encoding) gets its buttons, wheel
 *   and motion; otherwise, on the alternate screen (less, man), the wheel
 *   is the arrow keys.
 * - Switching consoles: glassterm lets go of the display when you switch
 *   away (VT_PROCESS) and draws it all again when you come back. Started
 *   on a console not on view, it draws nothing until switched to.
 * - X: display :N (N its console) is glassterm's socket, and a login in
 *   it gets DISPLAY=:N; the first client starts the console's X server
 *   (x_start, below), so any X program runs on the display.
 *   /run/glassterm.N says "PID PTY on|off" (off: it
 *   has let go of the display), for an X program
 *   run in it to find its console (../lib/x11.h, with no DISPLAY) and the X server
 *   to find glassterm (xserver/src/glass.rs). The server takes the
 *   console with SIGUSR1, as a switch away would, and gives it back with
 *   SIGUSR2 when it ends; glassterm then asks for the console's switches
 *   again (the server had them) and draws if its console is on view. A
 *   server that dies doesn't: the display's driver puts the console back
 *   to text, and the next key there brings glassterm back (x_gone).
 * - Size: the console's grid, the font's cells in the mode; a font or
 *   mode change resizes it (SIGWINCH).
 *
 * It runs on the console it is started on (the shell there waits), or with
 * -c N on console N (/dev/ttyN), which it switches to and, when it ends,
 * back from: from ssh, say, `glassterm -c 2`. It exits with the program's
 * status, or 125 when it can't start (no display, ...), and then creates
 * the file -F names, if any. At boot, console-getty becomes
 * `glassterm -c 1 -F /run/glassterm.failed -e /bin/login` on the HDMI
 * console, and runs the plain getty once that file is there.
 */
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <termios.h>
#include <unistd.h>

#include "../lib/vt/vt.h"
#include "../lib/vt/vtutil.h"

/* What glassterm exits with when it can't start (no display, not on a
 * console, ...); otherwise it exits with the program's status. */
#define GT_FAIL 125

/* ---------- the console's ioctls (linux/kd.h, linux/vt.h) ---------- */

#define KDSETMODE   0x4B3A
#define KDGETMODE   0x4B3B
#define KD_TEXT     0
#define KD_GRAPHICS 1
#define GIO_UNIMAP  0x4B66
#define VT_GETMODE  0x5601
#define VT_SETMODE  0x5602
#define VT_GETSTATE 0x5603
#define VT_RELDISP  0x5605
#define VT_ACTIVATE 0x5606
#define VT_WAITACTIVE 0x5607
#define VT_AUTO     0
#define VT_PROCESS  1
#define VT_ACKACQ   2

struct vtmode {
    char mode, waitv;
    short relsig, acqsig, frsig;
};
struct vtstat {
    unsigned short v_active, v_signal, v_state;
};
struct unipair {
    unsigned short unicode, fontpos;
};
struct unimapdesc {
    unsigned short entry_ct;
    struct unipair *entries;
};

/* ---------- the display area (rp2350-glass.h) ---------- */

#define A_MAGIC         0x53414c47      /* "GLAS" */
#define A_VERSION       4
#define A_MAP           0x9000          /* the shared part, page-rounded */
#define A_MAGIC_OFF     0x000
#define A_VERSION_OFF   0x004
#define A_GRID_SIZE_OFF 0x024
#define A_CELL_OFF      0x028
#define A_FLAGS_OFF     0x02c
#define A_CURSOR_OFF    0x030
#define A_SHAPE_OFF     0x034
#define A_SHOWN         (1u << 16)
#define A_GRID          0x100
#define A_GRID_CELLS    8192
#define A_PAIRS         0x8100
#define NPAIRS          256

static volatile uint32_t *area;

static uint32_t area_rd(unsigned off)
{
    return area[off / 4];
}

static void area_wr(unsigned off, uint32_t v)
{
    area[off / 4] = v;
}

static volatile uint16_t *grid(void)
{
    return (volatile uint16_t *)((volatile char *)area + A_GRID);
}

/* ---------- colours ---------- */

static uint16_t palette[256];           /* RGB565 */
static uint16_t def_fg, def_bg;

static uint16_t rgb565(int r, int g, int b)
{
    return (uint16_t)((r >> 3) << 11 | (g >> 2) << 5 | b >> 3);
}

static void palette_init(void)
{
    /* the console's VGA colours, then the 6x6x6 cube and the greys */
    static const unsigned char base[16][3] = {
        { 0, 0, 0 },      { 170, 0, 0 },    { 0, 170, 0 },    { 170, 85, 0 },
        { 0, 0, 170 },    { 170, 0, 170 },  { 0, 170, 170 },  { 170, 170, 170 },
        { 85, 85, 85 },   { 255, 85, 85 },  { 85, 255, 85 },  { 255, 255, 85 },
        { 85, 85, 255 },  { 255, 85, 255 }, { 85, 255, 255 }, { 255, 255, 255 },
    };
    static const int cube[6] = { 0, 95, 135, 175, 215, 255 };
    int i;

    for (i = 0; i < 16; i++)
        palette[i] = rgb565(base[i][0], base[i][1], base[i][2]);
    for (i = 0; i < 216; i++)
        palette[16 + i] = rgb565(cube[i / 36], cube[i / 6 % 6], cube[i % 6]);
    for (i = 0; i < 24; i++)
        palette[232 + i] = rgb565(8 + 10 * i, 8 + 10 * i, 8 + 10 * i);
    def_fg = palette[7];
    def_bg = palette[0];
}

static uint16_t dim(uint16_t c)
{
    return (uint16_t)((c >> 1) & 0x7bef);   /* each channel halved */
}

/* A cell's colours as fg << 16 | bg. */
static uint32_t cell_colours(const struct cell *c)
{
    unsigned a = c->attr, f = CELL_FG(a), b = CELL_BG(a), fl = CELL_FL(a);
    uint16_t fg, bg, s;

    if ((fl & AT_BOLD) && f < 8)
        f += 8;                         /* bold: the bright colour */
    fg = f == COL_DEFAULT ? ((fl & AT_BOLD) ? palette[15] : def_fg) : palette[f];
    bg = b == COL_DEFAULT ? def_bg : palette[b];
    if (fl & AT_DIM)
        fg = dim(fg);
    if (fl & AT_REVERSE) {
        s = fg;
        fg = bg;
        bg = s;
    }
    if (fl & AT_HIDDEN)
        fg = bg;
    return (uint32_t)fg << 16 | bg;
}

/* ---------- colour pairs ---------- */

/*
 * pair[i]: what pair i holds (fg << 16 | bg), used[i]: whether it is
 * allocated. A small open hash from the colours to the pair, and one from
 * a background to a pair with it: a blank cell shows only its background,
 * so any such pair does for it.
 */
static uint32_t pair[NPAIRS];
static unsigned char used[NPAIRS];
static int npairs_used;
#define HASH 1024
static short hash_pair[HASH];           /* -1: empty */
static short bg_pair[HASH];             /* by background; -1: none */

static unsigned hash_of(uint32_t k)
{
    return (k * 2654435761u) >> 22;     /* 10 bits */
}

static void hash_clear(void)
{
    for (int i = 0; i < HASH; i++)
        hash_pair[i] = bg_pair[i] = -1;
}

static void hash_add(uint32_t k, int p)
{
    unsigned h = hash_of(k);

    while (hash_pair[h] >= 0)
        h = (h + 1) & (HASH - 1);
    hash_pair[h] = (short)p;
    for (h = hash_of(k & 0xffff); bg_pair[h] >= 0; h = (h + 1) & (HASH - 1))
        if ((pair[bg_pair[h]] & 0xffff) == (k & 0xffff))
            return;                     /* the background has one */
    bg_pair[h] = (short)p;
}

static int bg_find(uint16_t bg)
{
    unsigned h;

    for (h = hash_of(bg); bg_pair[h] >= 0; h = (h + 1) & (HASH - 1))
        if ((pair[bg_pair[h]] & 0xffff) == bg)
            return bg_pair[h];
    return -1;
}

static int hash_find(uint32_t k)
{
    unsigned h = hash_of(k);

    while (hash_pair[h] >= 0) {
        if (pair[hash_pair[h]] == k)
            return hash_pair[h];
        h = (h + 1) & (HASH - 1);
    }
    return -1;
}

static void pairs_reset(void)
{
    memset(used, 0, sizeof used);
    npairs_used = 0;
    hash_clear();
}

/* Free the pairs no cell of the grid (cols x rows) uses. */
static void pairs_collect(int n)
{
    unsigned char seen[NPAIRS];
    volatile uint16_t *g = grid();
    int i;

    memset(seen, 0, sizeof seen);
    for (i = 0; i < n; i++)
        seen[g[i] >> 8] = 1;
    hash_clear();
    npairs_used = 0;
    for (i = 0; i < NPAIRS; i++) {
        used[i] = seen[i] && used[i];
        if (used[i]) {
            hash_add(pair[i], i);
            npairs_used++;
        }
    }
}

static int colour_dist(uint16_t a, uint16_t b)
{
    int dr = (a >> 11) - (b >> 11), dg = ((a >> 5) & 63) - ((b >> 5) & 63), db = (a & 31) - (b & 31);

    return 4 * dr * dr + dg * dg + 4 * db * db;
}

/* The pair for colours k, allocating one; n: the grid's cells in use;
 * blank: the cell shows only its background. */
static int pair_for(uint32_t k, int n, int blank)
{
    int p = hash_find(k), i, best = 0, bd = 1 << 30;

    if (p >= 0)
        return p;
    if (blank && (p = bg_find((uint16_t)k)) >= 0)
        return p;
    if (npairs_used == NPAIRS)
        pairs_collect(n);
    if (npairs_used < NPAIRS) {
        for (i = 0; used[i]; i++)
            ;
        used[i] = 1;
        pair[i] = k;
        npairs_used++;
        hash_add(k, i);
        area_wr(A_PAIRS + 4 * i, k);
        return i;
    }
    /* all 256 on screen: the nearest */
    for (i = 0; i < NPAIRS; i++) {
        int d = (blank ? 0 : colour_dist((uint16_t)(pair[i] >> 16), (uint16_t)(k >> 16))) +
                colour_dist((uint16_t)pair[i], (uint16_t)k);

        if (d < bd) {
            bd = d;
            best = i;
        }
    }
    return best;
}

/* ---------- characters ---------- */

static struct unipair *umap;
static int numap;
static int glyph_q = '?', glyph_space = ' ';

static int unipair_cmp(const void *a, const void *b)
{
    return (int)((const struct unipair *)a)->unicode - (int)((const struct unipair *)b)->unicode;
}

/*
 * A stand-in for a character the font has no glyph for: the nearest one a
 * PC (CP437) font has, or 0. Box drawing's rounded corners and heavy lines
 * as the light ones, the eighth blocks as the half or the whole, braille as
 * a shade by how many dots it has, ...
 */
static uint32_t stand_in(uint32_t cp)
{
    static const unsigned short pairs[][2] = {
        /* rounded corners, heavy and dashed lines */
        { 0x256d, 0x250c }, { 0x256e, 0x2510 }, { 0x2570, 0x2514 }, { 0x256f, 0x2518 },
        { 0x2501, 0x2500 }, { 0x2503, 0x2502 }, { 0x250f, 0x250c }, { 0x2513, 0x2510 },
        { 0x2517, 0x2514 }, { 0x251b, 0x2518 }, { 0x2523, 0x251c }, { 0x252b, 0x2524 },
        { 0x2533, 0x252c }, { 0x253b, 0x2534 }, { 0x254b, 0x253c }, { 0x2504, 0x2500 },
        { 0x2505, 0x2500 }, { 0x2508, 0x2500 }, { 0x2509, 0x2500 }, { 0x254c, 0x2500 },
        { 0x254d, 0x2500 }, { 0x2506, 0x2502 }, { 0x2507, 0x2502 }, { 0x250a, 0x2502 },
        { 0x250b, 0x2502 }, { 0x254e, 0x2502 }, { 0x254f, 0x2502 }, { 0x2574, 0x2500 },
        { 0x2576, 0x2500 }, { 0x2578, 0x2500 }, { 0x257a, 0x2500 }, { 0x2575, 0x2502 },
        { 0x2577, 0x2502 }, { 0x2579, 0x2502 }, { 0x257b, 0x2502 },
        /* left eighths: the nearest of nothing, half and all */
        { 0x258f, ' ' },    { 0x258e, 0x258c }, { 0x258d, 0x258c }, { 0x258b, 0x258c },
        { 0x258a, 0x258c }, { 0x2589, 0x2588 }, { 0x2595, 0x2590 },
        /* lower eighths */
        { 0x2581, ' ' },    { 0x2582, 0x2584 }, { 0x2583, 0x2584 }, { 0x2585, 0x2584 },
        { 0x2586, 0x2584 }, { 0x2587, 0x2588 }, { 0x2594, 0x2580 },
        /* shapes */
        { 0x25c6, 0x2666 }, { 0x25c7, 0x2666 }, { 0x25b6, 0x25ba }, { 0x25c0, 0x25c4 },
        { 0x25b8, 0x25ba }, { 0x25c2, 0x25c4 }, { 0x25b4, 0x25b2 }, { 0x25be, 0x25bc },
        { 0x25e5, '/' },    { 0x25e3, '/' },    { 0x25e4, '\\' },  { 0x25e2, '\\' },
        { 0x25cf, 0x2022 }, { 0x2b24, 0x25cb }, { 0x2713, 0x221a }, { 0x2714, 0x221a },
        { 0x2717, 'x' },    { 0x2718, 'x' },    { 0x2026, '.' },    { 0x00a0, ' ' },
        /* quotes and dashes */
        { 0x2018, '\'' },   { 0x2019, '\'' },   { 0x201c, '"' },    { 0x201d, '"' },
        { 0x2013, '-' },    { 0x2014, '-' },    { 0x2212, '-' },    { 0x2010, '-' },
    };
    unsigned i;

    if (cp >= 0x2800 && cp <= 0x28ff) {         /* braille: by its dots */
        unsigned d = cp & 0xff, n = 0;

        for (; d; d >>= 1)
            n += d & 1;
        return n == 0 ? ' ' : n <= 2 ? 0x2591 : n <= 5 ? 0x2592 : n <= 7 ? 0x2593 : 0x2588;
    }
    if (cp >= 0x2596 && cp <= 0x259f)           /* quadrants */
        return 0x2592;
    for (i = 0; i < sizeof pairs / sizeof pairs[0]; i++)
        if (pairs[i][0] == cp)
            return pairs[i][1];
    return 0;
}

static int glyph_lookup(uint32_t cp)
{
    int lo = 0, hi = numap - 1;

    if (cp > 0xffff)
        return -1;
    while (lo <= hi) {
        int mid = (lo + hi) / 2;

        if (umap[mid].unicode == cp)
            return umap[mid].fontpos & 0xff;
        if (umap[mid].unicode < cp)
            lo = mid + 1;
        else
            hi = mid - 1;
    }
    return cp < 0x80 && cp >= 0x20 ? (int)cp : -1;
}

/* The font's glyph for a character: its own, a stand-in's, or '?'. */
static int glyph_of(uint32_t cp)
{
    int g = glyph_lookup(cp);
    uint32_t s;

    if (g < 0 && (s = stand_in(cp)) != 0)
        g = glyph_lookup(s);
    return g < 0 ? glyph_q : g;
}

/* The console's Unicode map: which glyph of the font each character is. */
static void load_unimap(int tty)
{
    struct unimapdesc d;

    free(umap);
    umap = NULL;
    numap = 0;
    d.entry_ct = 0;
    d.entries = NULL;
    if (ioctl(tty, GIO_UNIMAP, &d) < 0 && errno != ENOMEM)
        return;
    if (d.entry_ct == 0)
        return;
    umap = vt_xmalloc(d.entry_ct * sizeof *umap);
    d.entries = umap;
    if (ioctl(tty, GIO_UNIMAP, &d) < 0) {
        free(umap);
        umap = NULL;
        return;
    }
    numap = d.entry_ct;
    qsort(umap, (size_t)numap, sizeof *umap, unipair_cmp);
    glyph_q = '?';
    glyph_q = glyph_of('?');
    glyph_space = glyph_of(' ');
}

/* ---------- the terminal ---------- */

static struct vt vt;
static int ptm = -1, tty = 0;
static pid_t child;
static int cols, rows, cw, ch;
static int active;                      /* the display is ours */
static int sigpipe_fd[2];
static volatile sig_atomic_t got_rel, got_acq, got_winch, got_quit, got_chld;
static struct termios saved_tio;
static int saved_kd = KD_TEXT;
static int my_vt;                       /* the console's number, 0: unknown */
static char mark[32];                   /* /run/glassterm.N, once written */
static char mark_pts[64];
static int x_listen = -1;               /* display :N's socket, while ours */
static char x_path[sizeof ((struct sockaddr_un *)0)->sun_path];  /* /tmp/.X11-unix/XN */
static pid_t x_pid;                     /* its X server, while it runs */

static void on_signal(int sig)
{
    int e = errno;
    char c = (char)sig;

    switch (sig) {
    case SIGUSR1: got_rel = 1; break;
    case SIGUSR2: got_acq = 1; break;
    case SIGWINCH: got_winch = 1; break;
    case SIGCHLD: got_chld = 1; break;
    default: got_quit = 1; break;
    }
    if (write(sigpipe_fd[1], &c, 1) < 0) {
        /* full: it will be read anyway */
    }
    errno = e;
}

static void reply(void *ctx, const char *s, size_t n)
{
    (void)ctx;
    while (ptm >= 0 && n > 0) {
        ssize_t w = write(ptm, s, n);

        if (w <= 0) {
            if (w < 0 && errno == EINTR)
                continue;
            return;
        }
        s += w;
        n -= (size_t)w;
    }
}

static void set_winsize(void)
{
    struct winsize ws;

    memset(&ws, 0, sizeof ws);
    ws.ws_row = (unsigned short)rows;
    ws.ws_col = (unsigned short)cols;
    ws.ws_xpixel = (unsigned short)(cols * cw);
    ws.ws_ypixel = (unsigned short)(rows * ch);
    if (ptm >= 0)
        ioctl(ptm, TIOCSWINSZ, &ws);
}

/* The grid's shape from the area (the console driver's: the font in the mode). */
static int read_shape(void)
{
    uint32_t s = area_rd(A_GRID_SIZE_OFF), c = area_rd(A_CELL_OFF);

    cols = (int)(s & 0xffff);
    rows = (int)(s >> 16);
    cw = (int)(c & 0xff);
    ch = (int)(c >> 8 & 0xff);
    return cols > 0 && rows > 0 && cw > 0 && ch > 0 && cols * rows <= A_GRID_CELLS;
}

/* ---------- the mouse pointer ---------- */

static int mouse_fd = -1;
static int ptr_x, ptr_y;                /* in pixels */
static int ptr_shown;
static int held = -1;                   /* the button held, for reports */

static int ptr_col(void) { return ptr_x / cw; }
static int ptr_row(void) { return ptr_y / ch; }

static int at_pointer(int r, int x)
{
    return ptr_shown && r == ptr_row() && x == ptr_col();
}

/* ---------- drawing ---------- */

static void draw_cursor(void)
{
    if (!vt.cursor_visible || vt.x >= cols || vt.y >= rows) {
        area_wr(A_SHAPE_OFF, 0);
        return;
    }
    area_wr(A_CURSOR_OFF, (uint32_t)vt.x | (uint32_t)vt.y << 16);
    area_wr(A_SHAPE_OFF, (uint32_t)(ch > 8 ? ch - 2 : ch - 1) | (uint32_t)(ch - 1) << 8 | A_SHOWN);
}

/*
 * The rows that changed (all: everything), then the cursor. Each cell goes
 * into the grid as soon as it has its pair: collecting the unused pairs
 * (pair_for) goes by what the grid shows.
 */
/* One cell: the pointer's shows in reverse. */
static void draw_cell(int r, int x)
{
    const struct cell *c = vt_cell(&vt, r, x);
    int gl = (c->attr & CELL_CONT) || c->ch == 0 ? glyph_space : glyph_of(c->ch);
    uint32_t k = cell_colours(c);
    int p;

    if (at_pointer(r, x))
        k = k << 16 | k >> 16;
    p = pair_for(k, cols * rows, gl == glyph_space && !(CELL_FL(c->attr) & AT_UNDER));
    grid()[r * cols + x] = (uint16_t)(p << 8 | gl);
}

static void draw(int all)
{
    int r, x;

    if (!active)
        return;
    for (r = 0; r < rows; r++) {
        if (!all && !(vt.rowdirty && vt.rowdirty[r]))
            continue;
        if (vt.rowdirty)
            vt.rowdirty[r] = 0;
        for (x = 0; x < cols; x++)
            draw_cell(r, x);
    }
    draw_cursor();
}

/* The pointer shown at (or hidden from) where it is now, `was` the cell
 * it was on (row << 16 | column, or -1). */
static void pointer_moved(int was)
{
    if (!active)
        return;
    if (was >= 0 && was >> 16 < rows && (was & 0xffff) < cols)
        draw_cell(was >> 16, was & 0xffff);
    if (ptr_shown)
        draw_cell(ptr_row(), ptr_col());
}

static int pointer_cell(void)
{
    return ptr_shown ? ptr_row() << 16 | ptr_col() : -1;
}

/* Everything again, the pairs from scratch (the display just became ours). */
static void redraw(void)
{
    volatile uint16_t *g = grid();

    if (!read_shape())
        return;
    if (vt.rows != rows || vt.cols != cols) {
        vt_resize(&vt, rows, cols);
        set_winsize();
    }
    if (!active)                        /* another console has the display */
        return;
    if (ptr_x >= cols * cw || ptr_y >= rows * ch)
        ptr_x = ptr_y = 0;
    load_unimap(tty);
    pairs_reset();
    /* every cell blank in the default colours (pair 0) first, so the
     * console's cells hold no pair */
    pair_for((uint32_t)def_fg << 16 | def_bg, 0, 0);
    for (int i = 0; i < cols * rows; i++)
        g[i] = (uint16_t)glyph_space;
    area_wr(A_FLAGS_OFF, 0);
    draw(1);
}

/* ---------- keys ---------- */

/*
 * The console's keys (TERM=linux) as screen-256color has them: F1-F5
 * differ (ESC [ [ A..E), and the arrows in application mode (ESC O A..D).
 * A sequence split across two reads goes as it is.
 */
static void send_keys(const unsigned char *s, size_t n)
{
    static const char *const fkey[5] = { "\033OP", "\033OQ", "\033OR", "\033OS", "\033[15~" };
    char out[4 * 1024 + 16];
    size_t i = 0, o = 0;

    while (i < n) {
        if (o + 8 > sizeof out) {
            reply(NULL, out, o);
            o = 0;
        }
        if (s[i] == 27 && i + 3 < n && s[i + 1] == '[' && s[i + 2] == '[' && s[i + 3] >= 'A' &&
            s[i + 3] <= 'E') {
            const char *k = fkey[s[i + 3] - 'A'];

            memcpy(out + o, k, strlen(k));
            o += strlen(k);
            i += 4;
        } else if (s[i] == 27 && i + 2 < n && s[i + 1] == '[' && vt.app_cursor && s[i + 2] >= 'A' &&
                   s[i + 2] <= 'D') {
            out[o++] = 27;
            out[o++] = 'O';
            out[o++] = (char)s[i + 2];
            i += 3;
        } else {
            out[o++] = (char)s[i++];
        }
    }
    reply(NULL, out, o);
}

/* ---------- the mouse ---------- */

/* evdev (linux/input.h; a 32-bit time) */
struct input_event32 {
    uint32_t sec, usec;
    uint16_t type, code;
    int32_t value;
};
#define EV_SYN      0
#define EV_KEY      1
#define EV_REL      2
#define REL_X       0
#define REL_Y       1
#define REL_WHEEL   8
#define BTN_LEFT    0x110
#define BTN_RIGHT   0x111
#define BTN_MIDDLE  0x112
/* EVIOCGBIT(EV_REL, 4) */
#define EVIOCGBIT_REL4 0x80044522u

/* The first event device with relative motion: the mice. */
static int mouse_open(void)
{
    char path[32];

    for (int i = 0; i < 16; i++) {
        uint32_t rel = 0;
        int fd;

        snprintf(path, sizeof path, "/dev/input/event%d", i);
        fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
        if (fd < 0)
            continue;
        if (ioctl(fd, EVIOCGBIT_REL4, &rel) >= 0 && (rel & (1u << REL_X)) && (rel & (1u << REL_Y)))
            return fd;
        close(fd);
    }
    return -1;
}

/* A report for a program that asked for the mouse (xterm's encodings). */
static void mouse_report(int b, int release, int motion)
{
    char s[48];
    int x = ptr_col() + 1, y = ptr_row() + 1;

    if (motion)
        b += 32;
    if (vt.mouse & MOUSE_SGR) {
        snprintf(s, sizeof s, "\033[<%d;%d;%d%c", b, x, y, release ? 'm' : 'M');
    } else {
        if (release)
            b = 3;
        if (x > 223) x = 223;
        if (y > 223) y = 223;
        snprintf(s, sizeof s, "\033[M%c%c%c", 32 + b, 32 + x, 32 + y);
    }
    reply(NULL, s, strlen(s));
}

static void mouse_wheel(int up)
{
    if (vt.mouse) {
        mouse_report(up ? 64 : 65, 0, 0);
    } else if (vt.g == &vt.alt) {
        const char *k = up ? (vt.app_cursor ? "\033OA" : "\033[A") : (vt.app_cursor ? "\033OB" : "\033[B");

        for (int i = 0; i < 3; i++)     /* less, man: the wheel is arrows */
            reply(NULL, k, 3);
    }
}

/* A mouse's motion, faster the faster it goes. */
static int accel(int d)
{
    return d > 4 || d < -4 ? 2 * d : d;
}

/* Pending mouse packet state (cleared when closing the mouse on VT switch). */
static int mouse_dx, mouse_dy, mouse_wheel_cnt, mouse_press[3], mouse_npress;

static void mouse_close(void)
{
    if (mouse_fd >= 0) {
        close(mouse_fd);
        mouse_fd = -1;
    }
    mouse_dx = mouse_dy = mouse_wheel_cnt = mouse_npress = 0;
    held = -1;
}

/* Open the mouse only while this console is on view; closing it when
 * switched away keeps evdev from waking (and swapping in) an inactive
 * glassterm on every mouse move. */
static void mouse_sync(void)
{
    if (active && mouse_fd < 0)
        mouse_fd = mouse_open();
    else if (!active && mouse_fd >= 0)
        mouse_close();
}

/* What the mouse sent: motion first, then the buttons and the wheel, a
 * frame (up to EV_SYN) at a time. */
static void mouse_read(void)
{
    struct input_event32 ev[16];
    ssize_t n;

    while ((n = read(mouse_fd, ev, sizeof ev)) > 0) {
        for (size_t i = 0; i < (size_t)n / sizeof ev[0]; i++) {
            const struct input_event32 *e = &ev[i];

            if (e->type == EV_REL && e->code == REL_X)
                mouse_dx += e->value;
            else if (e->type == EV_REL && e->code == REL_Y)
                mouse_dy += e->value;
            else if (e->type == EV_REL && e->code == REL_WHEEL)
                mouse_wheel_cnt += e->value;
            else if (e->type == EV_KEY && e->code >= BTN_LEFT && e->code <= BTN_MIDDLE && mouse_npress < 3)
                /* xterm's numbers: 0 left, 1 middle, 2 right; + 8: up */
                mouse_press[mouse_npress++] = (e->code == BTN_LEFT ? 0 : e->code == BTN_MIDDLE ? 1 : 2) | (e->value ? 0 : 8);
            if (e->type != EV_SYN)
                continue;
            if (active) {
                int was = pointer_cell();

                ptr_x += accel(mouse_dx);
                ptr_y += accel(mouse_dy);
                if (ptr_x < 0) ptr_x = 0;
                if (ptr_y < 0) ptr_y = 0;
                if (ptr_x >= cols * cw) ptr_x = cols * cw - 1;
                if (ptr_y >= rows * ch) ptr_y = rows * ch - 1;
                ptr_shown = 1;
                if (pointer_cell() != was) {
                    pointer_moved(was);
                    if ((vt.mouse & MOUSE_ANY) || (held >= 0 && (vt.mouse & MOUSE_DRAG)))
                        mouse_report(held >= 0 ? held : 3, 0, 1);
                } else if (was < 0) {
                    pointer_moved(-1);
                }
                for (int j = 0; j < mouse_npress; j++) {
                    int b = mouse_press[j] & 7, up = mouse_press[j] & 8;

                    if (!up)
                        held = b;
                    else if (held == b)
                        held = -1;
                    if (vt.mouse)
                        mouse_report(b, up, 0);
                }
                for (; mouse_wheel_cnt > 0; mouse_wheel_cnt--)
                    mouse_wheel(1);
                for (; mouse_wheel_cnt < 0; mouse_wheel_cnt++)
                    mouse_wheel(0);
            }
            mouse_dx = mouse_dy = mouse_wheel_cnt = mouse_npress = 0;
        }
    }
    if (n == 0 || (n < 0 && errno != EAGAIN && errno != EINTR))
        mouse_close();
}

/* ---------- the program ---------- */

static int start(char *const argv[])
{
    char name[128];
    const char *sh = getenv("SHELL");
    int s;

    if (!sh || !*sh)
        sh = "/bin/sh";
    ptm = posix_openpt(O_RDWR | O_NOCTTY);
    if (ptm < 0 || grantpt(ptm) != 0 || unlockpt(ptm) != 0 || ptsname(ptm) == NULL)
        return -1;
    snprintf(name, sizeof name, "%s", ptsname(ptm));
    s = open(name, O_RDWR | O_NOCTTY);
    if (s < 0)
        return -1;
    set_winsize();
    child = fork();
    if (child < 0)
        return -1;
    if (child == 0) {
        setsid();
#ifdef TIOCSCTTY
        ioctl(s, TIOCSCTTY, 0);
#endif
        dup2(s, 0);
        dup2(s, 1);
        dup2(s, 2);
        for (int fd = 3; fd < 256; fd++)
            close(fd);
        signal(SIGPIPE, SIG_DFL);
        signal(SIGHUP, SIG_DFL);
        signal(SIGTERM, SIG_DFL);
        signal(SIGCHLD, SIG_DFL);
        signal(SIGINT, SIG_DFL);
        signal(SIGQUIT, SIG_DFL);
        signal(SIGUSR1, SIG_DFL);
        signal(SIGUSR2, SIG_DFL);
        signal(SIGWINCH, SIG_DFL);
        setenv("TERM", "screen-256color", 1);
        unsetenv("COLUMNS");
        unsetenv("LINES");
        if (argv && argv[0]) {
            execvp(argv[0], argv);
            fprintf(stderr, "%s: %s\n", argv[0], strerror(errno));
        } else {
            const char *b = strrchr(sh, '/');
            char argv0[64];

            snprintf(argv0, sizeof argv0, "-%s", b ? b + 1 : sh);
            execl(sh, argv0, (char *)NULL);
            fprintf(stderr, "%s: %s\n", sh, strerror(errno));
        }
        _exit(127);
    }
    close(s);
    fcntl(ptm, F_SETFL, fcntl(ptm, F_GETFL) | O_NONBLOCK);
    fcntl(ptm, F_SETFD, FD_CLOEXEC);
    return 0;
}

/* Read what the program wrote; 0 once it has gone. */
static int pump(void)
{
    unsigned char buf[4096];

    for (int i = 0; i < 16; i++) {
        ssize_t r = read(ptm, buf, sizeof buf);

        if (r > 0) {
            vt_write(&vt, buf, (size_t)r);
            continue;
        }
        if (r < 0 && (errno == EAGAIN || errno == EINTR))
            return 1;
        return 0;                       /* EOF or EIO: it has gone */
    }
    return 1;
}

/* ---------- the console ---------- */

static void console_restore(void)
{
    struct vtmode m;

    memset(&m, 0, sizeof m);
    m.mode = VT_AUTO;
    ioctl(tty, VT_SETMODE, &m);
    ioctl(tty, KDSETMODE, KD_TEXT);     /* never leave the console dark */
    tcsetattr(tty, TCSAFLUSH, &saved_tio);
}

/* 1 if this process's console is the one on view (or unknown). */
static int on_view(void)
{
    struct vtstat st;

    return my_vt == 0 || ioctl(tty, VT_GETSTATE, &st) != 0 || st.v_active == my_vt;
}

static int console_take(void)
{
    struct termios t;
    struct vtmode m;

    if (ioctl(tty, KDGETMODE, &saved_kd) < 0) {
        fprintf(stderr, "glassterm: not on a console (run it on the HDMI display)\n");
        return -1;
    }
    if (tcgetattr(tty, &saved_tio) < 0)
        return -1;
    t = saved_tio;
    cfmakeraw(&t);
    tcsetattr(tty, TCSAFLUSH, &t);
    memset(&m, 0, sizeof m);
    m.mode = VT_PROCESS;
    m.relsig = SIGUSR1;
    m.acqsig = SIGUSR2;
    if (ioctl(tty, VT_SETMODE, &m) < 0 || ioctl(tty, KDSETMODE, KD_GRAPHICS) < 0) {
        perror("glassterm: the console");
        console_restore();
        return -1;
    }
    /* a console not on view (init starting one again behind another) has
     * no display until it is switched to (SIGUSR2) */
    active = on_view();
    return 0;
}

/* After an X server had the console: its switches to this process again,
 * the display in graphics mode; 1 if the console is on view. */
static int console_retake(void)
{
    struct vtmode m;

    memset(&m, 0, sizeof m);
    m.mode = VT_PROCESS;
    m.relsig = SIGUSR1;
    m.acqsig = SIGUSR2;
    ioctl(tty, VT_SETMODE, &m);
    ioctl(tty, KDSETMODE, KD_GRAPHICS);
    return on_view();
}

/*
 * Keys on this console with the console in text mode and switching on its
 * own (VT_AUTO): an X server that had it ended without giving it back (it
 * crashed or was killed, and the display's driver put the console back to
 * text: rp2350-glass.c glass_release), perhaps after this process had
 * taken it again. 1, with the console this process's again, if so.
 */
static int x_gone(void)
{
    struct vtmode m;
    int kd;

    if (ioctl(tty, VT_GETMODE, &m) != 0 || m.mode != VT_AUTO ||
        ioctl(tty, KDGETMODE, &kd) != 0 || kd != KD_TEXT || !on_view())
        return 0;
    return console_retake();
}

/* /run/glassterm.N: "PID PTY on|off", for X (the top of this file);
 * pts NULL: the same terminal as before. */
static void mark_write(const char *pts, int on)
{
    char tmp[40];
    FILE *f;

    if (my_vt <= 0)
        return;
    if (pts)
        snprintf(mark_pts, sizeof mark_pts, "%s", pts);
    snprintf(mark, sizeof mark, "/run/glassterm.%d", my_vt);
    snprintf(tmp, sizeof tmp, "%s.new", mark);
    f = fopen(tmp, "w");
    if (f == NULL) {
        mark[0] = '\0';
        return;
    }
    fprintf(f, "%d %s %s\n", (int)getpid(), mark_pts, on ? "on" : "off");
    fclose(f);
    rename(tmp, mark);                  /* readers see all of it or none */
}

/* ---------- X: the console's display ---------- */

/*
 * Display :N (N this console) is glassterm's socket, /tmp/.X11-unix/XN,
 * and a login on it gets DISPLAY=:N (/etc/profile.d/glass-x.sh). The
 * console's X server starts when a client first connects: glassterm
 * accepts that connection, reads the client's GLASS (the screen it asks
 * for, as ../lib/x11.h takes it), and starts `crystalx :N --glass N` (or
 * $CRYSTALX) with the socket and the connection. The server serves them
 * and ends with its last client; glassterm then listens again. A display
 * something else already serves is left to it.
 */
static void x_listen_open(void)
{
    struct sockaddr_un a;
    int fd;

    if (my_vt <= 0)
        return;
    if (mkdir("/tmp/.X11-unix", 01777) == 0)
        chmod("/tmp/.X11-unix", 01777);
    memset(&a, 0, sizeof a);
    a.sun_family = AF_UNIX;
    snprintf(a.sun_path, sizeof a.sun_path, "/tmp/.X11-unix/X%d", my_vt);
    fd = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
    if (fd < 0)
        return;
    if (connect(fd, (struct sockaddr *)&a, sizeof a) == 0) {
        close(fd);                      /* a server has it already */
        return;
    }
    close(fd);
    unlink(a.sun_path);
    fd = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
    if (fd < 0)
        return;
    if (bind(fd, (struct sockaddr *)&a, sizeof a) != 0 || listen(fd, 8) != 0) {
        close(fd);
        return;
    }
    x_listen = fd;
    snprintf(x_path, sizeof x_path, "%s", a.sun_path);
}

/* A connection waiting on the socket, or -1. The socket stays blocking for
 * the server (Rust's accept loop), so only this accept is not. */
static int x_accept(void)
{
    int fl = fcntl(x_listen, F_GETFL), c;

    fcntl(x_listen, F_SETFL, fl | O_NONBLOCK);
    c = accept4(x_listen, NULL, NULL, SOCK_CLOEXEC);
    fcntl(x_listen, F_SETFL, fl & ~O_NONBLOCK);
    return c;
}

/* The client's GLASS (WxH or WxHxDEPTH): the new server's screen. */
static void x_screen(int c, char *size, size_t sn, char *depth, size_t dn)
{
    struct ucred cr;
    socklen_t len = sizeof cr;
    char path[32], env[4096];
    int fd, w, h, d;
    ssize_t n;

    if (getsockopt(c, SOL_SOCKET, SO_PEERCRED, &cr, &len) != 0 || cr.pid <= 0)
        return;
    snprintf(path, sizeof path, "/proc/%d/environ", (int)cr.pid);
    fd = open(path, O_RDONLY | O_CLOEXEC);
    if (fd < 0)
        return;
    n = read(fd, env, sizeof env - 1);
    close(fd);
    if (n <= 0)
        return;
    env[n] = '\0';
    for (char *p = env; p < env + n; p += strlen(p) + 1) {
        if (strncmp(p, "GLASS=", 6) != 0)
            continue;
        if (sscanf(p + 6, "%dx%d", &w, &h) == 2) {
            snprintf(size, sn, "%dx%d", w, h);
            if (sscanf(p + 6, "%dx%dx%d", &w, &h, &d) == 3)
                snprintf(depth, dn, "%d", d);
        }
        return;
    }
}

/* The first client: start the console's server with it. */
static void x_start(void)
{
    char disp[16], vtn[16], lfd[16], cfd[16], size[16] = "640x480", depth[4] = "4";
    char logp[32];
    const char *server = getenv("CRYSTALX");
    int c = x_accept();

    if (c < 0)
        return;
    x_screen(c, size, sizeof size, depth, sizeof depth);
    if (server == NULL || *server == '\0')
        server = "crystalx";
    snprintf(disp, sizeof disp, ":%d", my_vt);
    snprintf(vtn, sizeof vtn, "%d", my_vt);
    snprintf(lfd, sizeof lfd, "%d", x_listen);
    snprintf(cfd, sizeof cfd, "%d", c);
    snprintf(logp, sizeof logp, "/run/crystalx.%d.log", my_vt);
    x_pid = fork();
    if (x_pid == 0) {
        int null = open("/dev/null", O_RDWR), log;

        setsid();
        log = open(logp, O_WRONLY | O_CREAT | O_TRUNC, 0644);
        if (null >= 0)
            dup2(null, 0);
        /* its messages in the log: on the console they would show when it
         * goes back to text */
        dup2(log >= 0 ? log : null, 1);
        dup2(log >= 0 ? log : null, 2);
        for (int fd = 3; fd < 256; fd++)
            if (fd != x_listen && fd != c)
                close(fd);
        fcntl(x_listen, F_SETFD, 0);
        fcntl(c, F_SETFD, 0);
        signal(SIGPIPE, SIG_DFL);
        execlp(server, server, disp, "--glass", vtn, "--size", size, "--depth", depth,
               "--listen-fd", lfd, "--conn-fd", cfd, (char *)NULL);
        fprintf(stderr, "glassterm: can't run the X server %s: %s\n", server, strerror(errno));
        _exit(127);
    }
    if (x_pid < 0)
        x_pid = 0;
    close(c);                           /* the server's, or dropped */
}

/* After SIGCHLD: whether the server has ended. One that failed leaves its
 * clients' connections, which get an end instead of starting it again and
 * again. */
static void x_reap(void)
{
    int status, c;

    if (x_pid <= 0 || waitpid(x_pid, &status, WNOHANG) != x_pid)
        return;
    x_pid = 0;
    if (!WIFEXITED(status) || WEXITSTATUS(status) != 0)
        while ((c = x_accept()) >= 0)
            close(c);
}

static void x_listen_close(void)
{
    if (x_listen < 0)
        return;
    close(x_listen);
    x_listen = -1;
    if (x_pid <= 0)                     /* a running server still serves it */
        unlink(x_path);
}

/*
 * -c N: console N as this process's own (its session's controlling
 * terminal), on view. Returns the console that was on view before (0:
 * unknown). A session leader (init's child, as from console-getty) lets
 * go of its terminal and takes N; any other process forks, and the caller
 * waits for the child, which starts a session of its own.
 */
static int own_console(int n)
{
    char name[32];
    struct vtstat st;
    pid_t pid;
    int fd, status, before = 0;

    if (ioctl(0, VT_GETSTATE, &st) == 0)
        before = st.v_active;
    if (getsid(0) == getpid()) {
        /* letting go sends the session SIGHUP: this process is in it */
        signal(SIGHUP, SIG_IGN);
        ioctl(0, TIOCNOTTY);
        signal(SIGHUP, SIG_DFL);
    } else {
        fflush(NULL);
        pid = fork();
        if (pid < 0)
            return -1;
        if (pid > 0) {                  /* the caller's side: wait for it */
            signal(SIGINT, SIG_IGN);
            while (waitpid(pid, &status, 0) < 0 && errno == EINTR)
                ;
            exit(WIFEXITED(status) ? WEXITSTATUS(status) : GT_FAIL);
        }
        setsid();
    }
    snprintf(name, sizeof name, "/dev/tty%d", n);
    fd = open(name, O_RDWR);            /* the session's terminal now */
    if (fd < 0) {
        perror(name);
        exit(GT_FAIL);
    }
    if (before == 0 && ioctl(fd, VT_GETSTATE, &st) == 0)
        before = st.v_active;
    ioctl(fd, VT_ACTIVATE, n);
    ioctl(fd, VT_WAITACTIVE, n);
    dup2(fd, 0);
    if (fd != 0)
        close(fd);
    return before;
}

static int run(char **cmd, int console);
/* -F: a file to create when glassterm can't start (console-getty's sign to
 * run the plain getty instead). */
static const char *fail_mark;

int main(int argc, char **argv)
{
    char **cmd = NULL;
    int console = 0, rc;

    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "-e") == 0 && i + 1 < argc) {
            cmd = argv + i + 1;
            break;
        }
        if (strcmp(argv[i], "-c") == 0 && i + 1 < argc && atoi(argv[i + 1]) > 0) {
            console = atoi(argv[++i]);
            continue;
        }
        if (strcmp(argv[i], "-F") == 0 && i + 1 < argc) {
            fail_mark = argv[++i];
            continue;
        }
        fprintf(stderr, "usage: glassterm [-c N] [-F FILE] [-e COMMAND [ARGS...]]\n");
        return 2;
    }
    rc = run(cmd, console);
    if (rc == GT_FAIL && fail_mark)
        close(open(fail_mark, O_WRONLY | O_CREAT, 0644));
    return rc;
}

/* All but the options: glassterm itself. */
static int run(char **cmd, int console)
{
    int fd, status = 0, back = 0;
    struct sigaction sa;

    if (console && (back = own_console(console)) < 0) {
        perror("glassterm: fork");
        return GT_FAIL;
    }
    fd = open("/dev/glass", O_RDWR);
    if (fd < 0) {
        perror("glassterm: /dev/glass");
        return GT_FAIL;
    }
    area = mmap(NULL, A_MAP, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    if (area == MAP_FAILED) {
        perror("glassterm: mapping the display");
        return GT_FAIL;
    }
    close(fd);
    if (area_rd(A_MAGIC_OFF) != A_MAGIC || area_rd(A_VERSION_OFF) != A_VERSION) {
        fprintf(stderr, "glassterm: the display's area is version %u, not %u\n",
                (unsigned)area_rd(A_VERSION_OFF), A_VERSION);
        return GT_FAIL;
    }
    if (!read_shape()) {
        fprintf(stderr, "glassterm: the console has no grid\n");
        return GT_FAIL;
    }
    palette_init();

    if (pipe(sigpipe_fd) < 0)
        return GT_FAIL;
    fcntl(sigpipe_fd[0], F_SETFL, O_NONBLOCK);
    fcntl(sigpipe_fd[1], F_SETFL, O_NONBLOCK);
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = on_signal;
    sigaction(SIGUSR1, &sa, NULL);
    sigaction(SIGUSR2, &sa, NULL);
    sigaction(SIGWINCH, &sa, NULL);
    sigaction(SIGCHLD, &sa, NULL);
    sigaction(SIGTERM, &sa, NULL);
    sigaction(SIGHUP, &sa, NULL);
    signal(SIGPIPE, SIG_IGN);

    vt_init(&vt, rows, cols, NULL, 0, 0);  /* no scrollback: RAM */
    vt.reply = reply;
    if (start(cmd) != 0) {
        perror("glassterm: pseudo-terminal");
        return GT_FAIL;
    }
    {
        const char *t = ttyname(tty);

        if (t && strncmp(t, "/dev/tty", 8) == 0 && t[8] >= '1' && t[8] <= '9')
            my_vt = atoi(t + 8);
    }
    if (console_take() != 0) {
        kill(child, SIGHUP);
        return GT_FAIL;
    }
    mark_write(ptsname(ptm), active);
    x_listen_open();
    mouse_sync();
    redraw();

    while (!got_quit) {
        struct pollfd p[5];
        unsigned char buf[1024];
        int dirty = 0;

        p[0].fd = tty;
        p[0].events = POLLIN;
        p[0].revents = 0;
        p[1].fd = ptm;
        p[1].events = POLLIN;
        p[1].revents = 0;
        p[2].fd = sigpipe_fd[0];
        p[2].events = POLLIN;
        p[2].revents = 0;
        p[3].fd = mouse_fd;             /* -1: none, poll skips it */
        p[3].events = POLLIN;
        p[3].revents = 0;
        p[4].fd = x_pid > 0 ? -1 : x_listen;   /* the server's while it runs */
        p[4].events = POLLIN;
        p[4].revents = 0;
        if (poll(p, 5, -1) < 0 && errno != EINTR)
            break;
        while (read(sigpipe_fd[0], buf, sizeof buf) > 0)
            ;
        if (got_chld) {
            got_chld = 0;
            x_reap();
        }
        if (p[4].revents & POLLIN)
            x_start();
        if (got_rel) {
            got_rel = 0;
            active = 0;
            mouse_sync();
            ioctl(tty, VT_RELDISP, 1);  /* the console may switch away */
            mark_write(NULL, 0);        /* an X server waits for this */
        }
        if (got_acq) {
            got_acq = 0;
            ioctl(tty, VT_RELDISP, VT_ACKACQ);
            /* a switch here, or an X server's end (on view or not) */
            if (console_retake()) {
                active = 1;
                mouse_sync();
                redraw();
                mark_write(NULL, 1);
            }
        }
        if (got_winch) {
            got_winch = 0;
            if (active)                 /* another console has the display */
                redraw();
        }
        if (p[0].revents & POLLIN) {
            ssize_t r = read(tty, buf, sizeof buf);

            if (r > 0 && x_gone()) {
                /* the key that showed it: the terminal back, the key not
                 * sent on */
                active = 1;
                mouse_sync();
                redraw();
                mark_write(NULL, 1);
            } else if (r > 0) {
                send_keys(buf, (size_t)r);
                if (ptr_shown) {        /* typing: the pointer goes */
                    int was = pointer_cell();

                    ptr_shown = 0;
                    pointer_moved(was);
                }
            }
        }
        if (mouse_fd >= 0) {
            if (p[3].revents & (POLLHUP | POLLERR))
                mouse_close();
            else if (p[3].revents & POLLIN)
                mouse_read();
        }
        if (p[1].revents & (POLLIN | POLLHUP | POLLERR)) {
            if (!pump())
                break;
            dirty = 1;
        }
        if (dirty && vt.dirty) {
            vt.dirty = 0;
            draw(0);
        }
    }
    if (ptm >= 0)
        close(ptm);
    if (child > 0) {
        kill(child, SIGHUP);
        waitpid(child, &status, 0);
    }
    if (mark[0])
        unlink(mark);
    x_listen_close();
    console_restore();
    if (console && back > 0 && back != console)
        ioctl(tty, VT_ACTIVATE, back);
    return WIFEXITED(status) ? WEXITSTATUS(status) : 0;
}
