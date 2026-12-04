// SPDX-License-Identifier: MIT
/*
 * xasteroids.c - a vector rocks-in-space shooter in an X11 window.
 *
 * Build:  cc -o xasteroids xasteroids.c     (or ./build.sh xasteroids)
 * Run:    ./xasteroids            on a glass console, or with DISPLAY set
 *         ./xasteroids -demo      the computer plays, over and over
 *         ./xasteroids -frames N  stop after N frames and print the
 *                                 average time a frame took (for tests)
 * Keys:   left/right or a/d turn, up or w thrust, space or Ctrl fire,
 *         down, s or h hyperspace, p pause, q or Escape quit;
 *         space or Enter starts a game.
 *
 * Everything is drawn as thin line segments, all integer maths (the board
 * has no FPU), and nothing is cleared: each frame first draws the last
 * frame's segments again in black, then the new ones. On the board's
 * glass display x11.h draws straight into the window (no back buffer), so
 * a frame touches only the pixels and rows that changed. The text is
 * drawn with segments too, from a small stroke font: the server's text
 * would be slower there.
 *
 * Positions are in 1/256 pixel. Sizes are given for a window 480 pixels
 * high and scaled to the window's smaller side.
 */
#include "../lib/x11.h"

#define FRAME_MS    50              /* 20 frames a second: glass shows 20 */
#define STEPS       2               /* game steps a frame: it runs at 40 a second */
#define Q           256             /* fixed point: 1/256 pixel */
#define MAX_ROCKS   48
#define ROCK_VERTS  10
#define MAX_SHOTS   4
#define MAX_USHOTS  2
#define MAX_PARTS   96
#define SHOT_LIFE   18
#define USHOT_LIFE  28
#define START_LIVES 3
#define EXTRA_LIFE  10000
#define TURN        0x0a00          /* a frame's turn, in 65536ths of a turn */

enum { TITLE, PLAY, OVER };
/* colour groups, drawn in this order */
enum { G_ROCK, G_UFO, G_USHOT, G_FLAME, G_SPARK, G_WHITE, NGROUPS };

typedef struct {
    int x, y, vx, vy;               /* 1/256 px, 1/256 px a frame */
    int size;                       /* 3 big, 2 medium, 1 small; 0 gone */
    int rot, spin;                  /* 65536ths of a turn */
    unsigned char f[ROCK_VERTS];    /* each vertex's radius, 256ths */
} Rock;

typedef struct { int x, y, vx, vy, life; } Shot;
typedef struct { int x, y, vx, vy, life, group; } Part;

/* ---- the frame's segments, by colour ---- */

static const int group_cap[NGROUPS] = { 1024, 128, 32, 32, 256, 512 };
static short *segs[2][NGROUPS];     /* this frame's and the last */
static int nsegs[2][NGROUPS];
static int cur;                     /* which of segs[] is this frame's */
static unsigned int group_px[NGROUPS], black;

/*
 * With a back buffer (any server but the glass display) the frame is
 * cleared with one rectangle instead of erased, and the text that stays
 * put (the title, "GAME OVER") is drawn once into a canvas, the layer,
 * and copied in each frame (ORed, so black lets what's under it show),
 * which saves sending it again: over a network every byte counts.
 */
static int backbuf;                 /* the server keeps a back buffer */
static unsigned int layer;          /* a canvas the window's size */
static short *ovs[NGROUPS];         /* the layer's segments */
static int novs[NGROUPS], ov_on, ov_dirty;
static int ov_x0, ov_y0, ov_x1, ov_y1;      /* what of the layer has lines */
static char ov_key[64];             /* what the layer shows */

static void seg(int g, int x1, int y1, int x2, int y2)
{
    short *s;

    if (ov_on) {
        if (novs[g] >= group_cap[g])
            return;
        s = ovs[g] + 4 * novs[g]++;
        if (x1 < ov_x0 || x2 < ov_x0)
            ov_x0 = x1 < x2 ? x1 : x2;
        if (y1 < ov_y0 || y2 < ov_y0)
            ov_y0 = y1 < y2 ? y1 : y2;
        if (x1 >= ov_x1 || x2 >= ov_x1)
            ov_x1 = (x1 > x2 ? x1 : x2) + 1;
        if (y1 >= ov_y1 || y2 >= ov_y1)
            ov_y1 = (y1 > y2 ? y1 : y2) + 1;
    } else {
        if (nsegs[cur][g] >= group_cap[g])
            return;
        s = segs[cur][g] + 4 * nsegs[cur][g]++;
    }
    s[0] = (short)x1;
    s[1] = (short)y1;
    s[2] = (short)x2;
    s[3] = (short)y2;
}

/* ---- the world ---- */

static int W, H;                    /* window size, pixels */
static int WQ, HQ;                  /* and in 1/256 px */
static int S;                       /* scale: 256 for a window 480 high */

static int SC(int v) { return v * S / 256; }        /* a size, in pixels */
static int SQ(int v) { return v * S; }              /* a size, in 1/256 px */

static unsigned int rng = 2463534242u;
static unsigned int rnd(void)
{
    rng ^= rng << 13;
    rng ^= rng >> 17;
    rng ^= rng << 5;
    return rng;
}
static int rnd_in(int lo, int hi) { return lo + (int)(rnd() % (unsigned int)(hi - lo + 1)); }

static int wrap(int v, int m)
{
    while (v < 0)
        v += m;
    while (v >= m)
        v -= m;
    return v;
}

/* The shortest way from a to b on a wrapping axis m long. */
static int wdelta(int a, int b, int m)
{
    int d = b - a;

    if (d > m / 2)
        d -= m;
    else if (d < -m / 2)
        d += m;
    return d;
}

static long long dist2(int ax, int ay, int bx, int by)
{
    long long dx = wdelta(ax, bx, WQ), dy = wdelta(ay, by, HQ);

    return dx * dx + dy * dy;
}

/* Does the path from (px, py) moving by (vx, vy) pass within r of (cx, cy)?
 * For shots, which move further in a frame than a small target is wide. */
static int swept_hit(int px, int py, int vx, int vy, int cx, int cy, int r)
{
    long long dx = wdelta(px, cx, WQ), dy = wdelta(py, cy, HQ);
    long long vv = (long long)vx * vx + (long long)vy * vy, t, ex, ey;

    t = vv == 0 ? 0 : (dx * vx + dy * vy) * 256 / vv;  /* along the path, 256ths */
    if (t < 0)
        t = 0;
    if (t > 256)
        t = 256;
    ex = dx - (long long)vx * t / 256;
    ey = dy - (long long)vy * t / 256;
    return ex * ex + ey * ey < (long long)r * r;
}

/* Rotate (lx, ly), in units of `unit` 1/256 px, by angle a and add it to
 * (x, y): a point of a shape, in pixels. */
static void rot_pt(int x, int y, int a, int lx, int ly, int unit, int *ox, int *oy)
{
    long long c = x_cos(a), s = x_sin(a);
    long long rx = (lx * c - ly * s) * unit >> 16, ry = (lx * s + ly * c) * unit >> 16;

    *ox = (int)((x + rx) >> 8);
    *oy = (int)((y + ry) >> 8);
}

/* The copies of a shape of radius r (1/256 px) at (x, y) needed to show it
 * wrapping round the edges: offsets in pixels, at most four. */
static int copies(int x, int y, int r, int *ox, int *oy)
{
    int xs[2] = { 0, 0 }, ys[2] = { 0, 0 }, nx = 1, ny = 1, n = 0;

    if (x - r < 0)
        xs[nx++] = W;
    else if (x + r >= WQ)
        xs[nx++] = -W;
    if (y - r < 0)
        ys[ny++] = H;
    else if (y + r >= HQ)
        ys[ny++] = -H;
    for (int i = 0; i < nx; i++)
        for (int j = 0; j < ny; j++) {
            ox[n] = xs[i];
            oy[n] = ys[j];
            n++;
        }
    return n;
}

/* A closed or open shape: pts in pixels, drawn at each wrapped copy. */
static void shape(int g, const int *pts, int n, int closed, int x, int y, int r)
{
    int ox[4], oy[4], k = copies(x, y, r, ox, oy);

    for (int c = 0; c < k; c++)
        for (int i = 0; i + 1 < n + closed; i++) {
            int j = (i + 1) % n;

            seg(g, pts[2 * i] + ox[c], pts[2 * i + 1] + oy[c], pts[2 * j] + ox[c], pts[2 * j + 1] + oy[c]);
        }
}

/* ---- stroke font ----
 * Each glyph is on a grid 4 wide and 6 high: polylines of "xy" digit
 * pairs, separated by spaces. */

static const char *glyph(int c)
{
    static const char *digits[10] = {
        "0040460600", "2026", "004043030646", "00404606 0343", "000343 4046",
        "400003434606", "400006464303", "004046", "0040460600 0343", "4303004046",
    };
    static const char *letters[26] = {
        "0602204246 0444", "06003041423344453606 0333", "40000646", "00204244260600",
        "40000646 0333", "400006 0333", "41400006464323", "0006 4046 0343",
        "0040 2026 0646", "40462604", "0006 400346", "000646",
        "0600224046", "06004640", "0040460600", "0600404303",
        "004044260600 2446", "0600404303 1346", "400003434606", "0040 2026",
        "00064640", "002640", "0006244640", "0046 4006",
        "002240 2226", "00400646",
    };

    if (c >= '0' && c <= '9')
        return digits[c - '0'];
    if (c >= 'a' && c <= 'z')
        c -= 32;
    if (c >= 'A' && c <= 'Z')
        return letters[c - 'A'];
    switch (c) {
    case '-': return "0343";
    case ':': return "2122 2425";
    case '.': return "2526";
    case ',': return "2527";
    case '/': return "4006";
    case '!': return "2023 2526";
    case '\'': return "2021";
    }
    return "";
}

/* Text with its top left at (x, y) pixels, u pixels to a grid step. */
static int text_width(const char *s, int u) { return (int)strlen(s) * 6 * u - 2 * u; }

static void text(int g, int x, int y, int u, const char *s)
{
    for (; *s; s++, x += 6 * u) {
        const char *p = glyph((unsigned char)*s);

        while (*p) {
            int px = -1, py = -1;

            while (p[0] >= '0' && p[0] <= '9' && p[1] >= '0' && p[1] <= '9') {
                int nx = x + (p[0] - '0') * u, ny = y + (p[1] - '0') * u;

                if (px >= 0)
                    seg(g, px, py, nx, ny);
                px = nx;
                py = ny;
                p += 2;
            }
            while (*p == ' ')
                p++;
        }
    }
}

static void text_center(int g, int y, int u, const char *s) { text(g, (W - text_width(s, u)) / 2, y, u, s); }

/* ---- game state ---- */

static int state = TITLE, demo, paused;
static int score, hiscore, lives, level, next_extra;
static Rock rocks[MAX_ROCKS];
static Shot shots[MAX_SHOTS], ushots[MAX_USHOTS];
static Part parts[MAX_PARTS];

static struct {
    int x, y, vx, vy, a;
    int alive, dead_for;            /* frames since it blew up */
    int thrusting, fire_wait, invisible;
} ship;

/* the ship's three lines as it blew up, flying apart */
static struct { int x, y, vx, vy, a, spin, l1x, l1y, l2x, l2y; } debris[3];

static struct {
    int on, small, x, y, vx, vy, turn_in, fire_in;
} ufo;
static int ufo_in;                  /* frames until the next one */
static int level_in;                /* frames until the next level starts, or 0 */
static int over_for;                /* frames since the game ended */

/* key state */
static int k_left, k_right, k_thrust, k_fire, k_fire_edge, k_hyper_edge;
/* pressed since the last frame: a tap shorter than a frame still counts */
static int t_left, t_right, t_thrust;

/* what the ship is told to do this frame, by the keys or the autopilot */
struct ctl { int left, right, thrust, fire, fire_edge, hyper_edge; };
static struct ctl ai;

/* Ship outline, in half pixels at size 480, nose along +x. */
static const int ship_pts[] = { 24, 0, -16, -15, -10, -12, -10, 12, -16, 15 };

static const int rock_r[4] = { 0, 9, 18, 36 };      /* pixels at 480 */
static const int rock_pts[4] = { 0, 100, 50, 20 };

static void add_score(int n)
{
    if (state != PLAY)
        return;
    score += n;
    if (demo)
        return;                     /* no extra ships or high score */
    if (score >= next_extra) {
        lives++;
        next_extra += EXTRA_LIFE;
    }
    if (score > hiscore)
        hiscore = score;
}

static void burst(int x, int y, int n, int speed, int g)
{
    for (int i = 0, k = 0; i < MAX_PARTS && k < n; i++) {
        Part *p = &parts[i];
        int a, sp;

        if (p->life > 0)
            continue;
        a = (int)(rnd() & 0xffff);
        sp = rnd_in(speed / 4, speed);
        p->x = x;
        p->y = y;
        p->vx = (int)((long long)x_cos(a) * sp >> 16);
        p->vy = (int)((long long)x_sin(a) * sp >> 16);
        p->life = rnd_in(8, 20);
        p->group = g;
        k++;
    }
}

static Rock *new_rock(int size, int x, int y)
{
    for (int i = 0; i < MAX_ROCKS; i++) {
        Rock *r = &rocks[i];
        int a, sp;

        if (r->size)
            continue;
        r->size = size;
        r->x = x;
        r->y = y;
        a = (int)(rnd() & 0xffff);
        sp = SQ(size == 3 ? rnd_in(40, 70) : size == 2 ? rnd_in(60, 100) : rnd_in(90, 140)) / 64;
        sp += sp * (level > 8 ? 8 : level) / 16;
        r->vx = (int)((long long)x_cos(a) * sp >> 16);
        r->vy = (int)((long long)x_sin(a) * sp >> 16);
        r->rot = (int)(rnd() & 0xffff);
        r->spin = rnd_in(-0x180, 0x180);
        for (int v = 0; v < ROCK_VERTS; v++)
            r->f[v] = (unsigned char)rnd_in(170, 255);
        return r;
    }
    return NULL;
}

static int rocks_left(void)
{
    int n = 0;

    for (int i = 0; i < MAX_ROCKS; i++)
        n += rocks[i].size != 0;
    return n;
}

static void start_level(void)
{
    int n = 3 + level;

    if (n > 11)
        n = 11;
    for (int i = 0; i < n; i++) {
        int x, y;

        /* away from the middle, where the ship is */
        do {
            x = (int)(rnd() % (unsigned int)WQ);
            y = (int)(rnd() % (unsigned int)HQ);
        } while (dist2(x, y, WQ / 2, HQ / 2) < (long long)SQ(150) * SQ(150));
        new_rock(3, x, y);
    }
    ufo_in = rnd_in(300, 500) - level * 20;
    if (ufo_in < 160)
        ufo_in = 160;
}

static void place_ship(void)
{
    ship.x = WQ / 2;
    ship.y = HQ / 2;
    ship.vx = ship.vy = 0;
    ship.a = 0xc000;                /* nose up */
    ship.alive = 1;
    ship.dead_for = 0;
    ship.invisible = 0;
}

static void new_game(void)
{
    memset(rocks, 0, sizeof rocks);
    memset(shots, 0, sizeof shots);
    memset(ushots, 0, sizeof ushots);
    ufo.on = 0;
    score = 0;
    lives = START_LIVES;
    level = 1;
    next_extra = EXTRA_LIFE;
    level_in = 0;
    state = PLAY;
    place_ship();
    start_level();
}

static void split_rock(Rock *r, int by_player)
{
    int size = r->size, x = r->x, y = r->y;

    if (by_player)
        add_score(rock_pts[size]);
    r->size = 0;
    burst(x, y, 4 + 3 * size, SQ(4), G_SPARK);
    if (size > 1)
        for (int i = 0; i < 2; i++)
            new_rock(size - 1, x, y);
}

static void kill_ship(void)
{
    static const int l[3][4] = { { 24, 0, -16, -15 }, { 24, 0, -16, 15 }, { -10, -12, -10, 12 } };

    if (!ship.alive)
        return;
    ship.alive = 0;
    ship.dead_for = 0;
    burst(ship.x, ship.y, 24, SQ(5), G_SPARK);
    for (int i = 0; i < 3; i++) {
        int a = (int)(rnd() & 0xffff), sp = SQ(rnd_in(30, 90)) / 64;

        debris[i].x = ship.x;
        debris[i].y = ship.y;
        debris[i].vx = ship.vx / 2 + (int)((long long)x_cos(a) * sp >> 16);
        debris[i].vy = ship.vy / 2 + (int)((long long)x_sin(a) * sp >> 16);
        debris[i].a = ship.a;
        debris[i].spin = rnd_in(-0x800, 0x800);
        debris[i].l1x = l[i][0];
        debris[i].l1y = l[i][1];
        debris[i].l2x = l[i][2];
        debris[i].l2y = l[i][3];
    }
    if (!demo)
        lives--;
}

static void kill_ufo(int by_player)
{
    if (by_player)
        add_score(ufo.small ? 1000 : 200);
    burst(ufo.x, ufo.y, 20, SQ(5), G_UFO);
    ufo.on = 0;
    ufo_in = rnd_in(250, 450);
}

static void move(int *x, int *y, int vx, int vy)
{
    *x = wrap(*x + vx, WQ);
    *y = wrap(*y + vy, HQ);
}

/* ---- the computer's play, for -demo and the title screen ---- */

static void autopilot(void)
{
    long long best = -1;
    int tx = 0, ty = 0, tr = 0, cross, dot;
    long long hx = x_cos(ship.a), hy = x_sin(ship.a), dx, dy, d;

    memset(&ai, 0, sizeof ai);
    if (!ship.alive)
        return;
    for (int i = 0; i < MAX_ROCKS; i++) {
        long long dd;

        if (!rocks[i].size)
            continue;
        dd = dist2(ship.x, ship.y, rocks[i].x, rocks[i].y);
        if (best < 0 || dd < best) {
            best = dd;
            tx = rocks[i].x + rocks[i].vx * 8;
            ty = rocks[i].y + rocks[i].vy * 8;
            tr = SQ(rock_r[rocks[i].size]);
        }
    }
    if (ufo.on) {
        tx = ufo.x;
        ty = ufo.y;
        tr = SQ(10);
        best = dist2(ship.x, ship.y, tx, ty);
    }
    if (best < 0)
        return;
    dx = wdelta(ship.x, tx, WQ);
    dy = wdelta(ship.y, ty, HQ);
    d = dx * dx + dy * dy;
    /* sin and cos of the angle to it, against the heading, scaled */
    cross = (int)((hx * dy - hy * dx) >> 16);
    dot = (int)((hx * dx + hy * dy) >> 16);
    /* turn unless it's about dead ahead (a turn is 14 degrees) */
    if (dot < 0 || (long long)cross * cross * 32 > (long long)dot * dot) {
        if (cross > 0)
            ai.right = 1;
        else
            ai.left = 1;
    }
    if (dot > 0 && (long long)cross * cross * 64 < (long long)dot * dot)
        ai.fire = 1, ai.fire_edge = (rnd() & 3) == 0;
    if (d > (long long)SQ(220) * SQ(220) && (rnd() & 3) == 0)
        ai.thrust = 1;
    if (d < (long long)(tr + SQ(14)) * (tr + SQ(14)) && (rnd() & 7) == 0)
        ai.hyper_edge = 1;
}

/* ---- one frame of the game ---- */

static void step(void)
{
    struct ctl in;

    if (paused)
        return;
    if (demo || state != PLAY) {
        autopilot();
        in = ai;
    } else {
        in.left = k_left || t_left;
        in.right = k_right || t_right;
        in.thrust = k_thrust || t_thrust;
        in.fire = k_fire;
        in.fire_edge = k_fire_edge;
        in.hyper_edge = k_hyper_edge;
    }
    if (state == TITLE && ship.alive == 0 && ship.dead_for > 60)
        place_ship();

    /* the ship */
    if (ship.alive) {
        int thrust = SQ(26) / 64;   /* a frame's push */

        if (in.left)
            ship.a -= TURN;
        if (in.right)
            ship.a += TURN;
        ship.a &= 0xffff;
        ship.thrusting = in.thrust;
        if (ship.thrusting) {
            ship.vx += (int)((long long)x_cos(ship.a) * thrust >> 16);
            ship.vy += (int)((long long)x_sin(ship.a) * thrust >> 16);
        }
        ship.vx -= ship.vx / 48;
        ship.vy -= ship.vy / 48;
        {
            long long v2 = (long long)ship.vx * ship.vx + (long long)ship.vy * ship.vy;
            long long most = (long long)SQ(11) * SQ(11);

            if (v2 > most) {
                ship.vx = ship.vx * 15 / 16;
                ship.vy = ship.vy * 15 / 16;
            }
        }
        move(&ship.x, &ship.y, ship.vx, ship.vy);
        if (ship.fire_wait > 0)
            ship.fire_wait--;
        if ((in.fire_edge || (in.fire && ship.fire_wait == 0)) && state != OVER) {
            for (int i = 0; i < MAX_SHOTS; i++) {
                Shot *s = &shots[i];
                int sp = SQ(14);

                if (s->life > 0)
                    continue;
                s->x = wrap(ship.x + (int)((long long)x_cos(ship.a) * SQ(12) >> 16), WQ);
                s->y = wrap(ship.y + (int)((long long)x_sin(ship.a) * SQ(12) >> 16), HQ);
                s->vx = ship.vx + (int)((long long)x_cos(ship.a) * sp >> 16);
                s->vy = ship.vy + (int)((long long)x_sin(ship.a) * sp >> 16);
                s->life = SHOT_LIFE;
                ship.fire_wait = 5;
                break;
            }
        }
        if (in.hyper_edge) {
            ship.x = (int)(rnd() % (unsigned int)WQ);
            ship.y = (int)(rnd() % (unsigned int)HQ);
            ship.vx = ship.vy = 0;
            ship.invisible = 6;
        }
        if (ship.invisible > 0)
            ship.invisible--;
    } else {
        ship.dead_for++;
        for (int i = 0; i < 3; i++) {
            move(&debris[i].x, &debris[i].y, debris[i].vx, debris[i].vy);
            debris[i].a = (debris[i].a + debris[i].spin) & 0xffff;
        }
        /* back when the middle is clear */
        if (state == PLAY && lives > 0 && ship.dead_for > 50) {
            int clear = 1;

            for (int i = 0; i < MAX_ROCKS; i++)
                if (rocks[i].size && dist2(rocks[i].x, rocks[i].y, WQ / 2, HQ / 2) <
                                         (long long)SQ(rock_r[rocks[i].size] + 70) * SQ(rock_r[rocks[i].size] + 70))
                    clear = 0;
            if (ufo.on && dist2(ufo.x, ufo.y, WQ / 2, HQ / 2) < (long long)SQ(120) * SQ(120))
                clear = 0;
            if (clear || ship.dead_for > 200)
                place_ship();
        }
        if (state == PLAY && lives <= 0 && ship.dead_for > 40) {
            state = OVER;
            over_for = 0;
        }
    }
    k_fire_edge = k_hyper_edge = 0;
    t_left = t_right = t_thrust = 0;

    /* shots */
    for (int i = 0; i < MAX_SHOTS; i++)
        if (shots[i].life > 0) {
            shots[i].life--;
            move(&shots[i].x, &shots[i].y, shots[i].vx, shots[i].vy);
        }
    for (int i = 0; i < MAX_USHOTS; i++)
        if (ushots[i].life > 0) {
            ushots[i].life--;
            move(&ushots[i].x, &ushots[i].y, ushots[i].vx, ushots[i].vy);
        }

    /* rocks */
    for (int i = 0; i < MAX_ROCKS; i++) {
        Rock *r = &rocks[i];

        if (!r->size)
            continue;
        move(&r->x, &r->y, r->vx, r->vy);
        r->rot = (r->rot + r->spin) & 0xffff;
    }

    /* the saucer */
    if (!ufo.on && state != OVER && ship.alive && --ufo_in <= 0) {
        int from_left = rnd() & 1;

        ufo.on = 1;
        ufo.small = score >= 10000 ? rnd() % 4 != 0 : rnd() % 4 == 0;
        ufo.x = from_left ? 0 : WQ - 1;
        ufo.y = (int)(rnd() % (unsigned int)HQ);
        ufo.vx = (from_left ? 1 : -1) * SQ(ufo.small ? 5 : 3) / 2;
        ufo.vy = 0;
        ufo.turn_in = 20;
        ufo.fire_in = 20;
    }
    if (ufo.on) {
        ufo.x += ufo.vx;
        ufo.y = wrap(ufo.y + ufo.vy, HQ);
        if (ufo.x < 0 || ufo.x >= WQ) {
            ufo.on = 0;
            ufo_in = rnd_in(200, 400);
        }
        if (--ufo.turn_in <= 0) {
            ufo.vy = (rnd_in(-1, 1)) * (ufo.vx < 0 ? -ufo.vx : ufo.vx);
            ufo.turn_in = rnd_in(15, 40);
        }
        if (--ufo.fire_in <= 0 && ufo.on) {
            ufo.fire_in = ufo.small ? 14 : 22;
            for (int i = 0; i < MAX_USHOTS; i++) {
                Shot *s = &ushots[i];
                int a, sp = SQ(9);

                if (s->life > 0)
                    continue;
                a = (int)(rnd() & 0xffff);
                if (ufo.small && ship.alive) {
                    /* aimed, roughly: steps round to the angle nearest the ship */
                    long long dx = wdelta(ufo.x, ship.x, WQ), dy = wdelta(ufo.y, ship.y, HQ);
                    long long bestd = -1;
                    int err = 0x1800 - (score / 1000) * 0x100;

                    for (int t = 0; t < 0x10000; t += 0x400) {
                        long long dd = x_cos(t) * dx + x_sin(t) * dy;

                        if (bestd < 0 || dd > bestd) {
                            bestd = dd;
                            a = t;
                        }
                    }
                    if (err < 0x200)
                        err = 0x200;
                    a += rnd_in(-err, err);
                }
                s->x = ufo.x;
                s->y = ufo.y;
                s->vx = (int)((long long)x_cos(a) * sp >> 16);
                s->vy = (int)((long long)x_sin(a) * sp >> 16);
                s->life = USHOT_LIFE;
                break;
            }
        }
    }

    /* particles */
    for (int i = 0; i < MAX_PARTS; i++)
        if (parts[i].life > 0) {
            parts[i].life--;
            move(&parts[i].x, &parts[i].y, parts[i].vx, parts[i].vy);
        }

    /* hits: shots and rocks */
    for (int i = 0; i < MAX_ROCKS; i++) {
        Rock *r = &rocks[i];
        int rr;

        if (!r->size)
            continue;
        rr = SQ(rock_r[r->size]) * 7 / 8;
        for (int j = 0; j < MAX_SHOTS && r->size; j++) {
            Shot *s = &shots[j];

            if (s->life > 0 && swept_hit(s->x - s->vx, s->y - s->vy, s->vx, s->vy, r->x, r->y, rr)) {
                s->life = 0;
                split_rock(r, 1);
            }
        }
        for (int j = 0; j < MAX_USHOTS && r->size; j++) {
            Shot *s = &ushots[j];

            if (s->life > 0 && swept_hit(s->x - s->vx, s->y - s->vy, s->vx, s->vy, r->x, r->y, rr)) {
                s->life = 0;
                split_rock(r, 0);
            }
        }
        if (r->size && ship.alive && !ship.invisible &&
            dist2(r->x, r->y, ship.x, ship.y) < (long long)(rr + SQ(8)) * (rr + SQ(8))) {
            split_rock(r, 1);
            kill_ship();
        }
        if (r->size && ufo.on &&
            dist2(r->x, r->y, ufo.x, ufo.y) < (long long)(rr + SQ(ufo.small ? 5 : 10)) * (rr + SQ(ufo.small ? 5 : 10))) {
            split_rock(r, 0);
            kill_ufo(0);
        }
    }
    if (ufo.on) {
        int ur = SQ(ufo.small ? 6 : 11);

        for (int j = 0; j < MAX_SHOTS && ufo.on; j++) {
            Shot *s = &shots[j];

            if (s->life > 0 && swept_hit(s->x - s->vx, s->y - s->vy, s->vx, s->vy, ufo.x, ufo.y, ur)) {
                s->life = 0;
                kill_ufo(1);
            }
        }
        if (ufo.on && ship.alive && !ship.invisible &&
            dist2(ufo.x, ufo.y, ship.x, ship.y) < (long long)(ur + SQ(8)) * (ur + SQ(8))) {
            kill_ufo(1);
            kill_ship();
        }
    }
    if (ship.alive && !ship.invisible)
        for (int j = 0; j < MAX_USHOTS; j++) {
            Shot *s = &ushots[j];

            if (s->life > 0 && swept_hit(s->x - s->vx, s->y - s->vy, s->vx, s->vy, ship.x, ship.y, SQ(8))) {
                s->life = 0;
                kill_ship();
            }
        }

    /* the next level */
    if (rocks_left() == 0 && state != OVER) {
        if (level_in == 0)
            level_in = 40;
        else if (--level_in == 0) {
            level++;
            start_level();
        }
    }
    if (state == OVER) {
        over_for++;
        if (demo && over_for > 60)
            new_game();
    }
}

/* ---- drawing ---- */

static void draw_ship_at(int g, int x, int y, int a, int unit)
{
    int p[10];

    for (int i = 0; i < 5; i++)
        rot_pt(x, y, a, ship_pts[2 * i], ship_pts[2 * i + 1], unit, &p[2 * i], &p[2 * i + 1]);
    /* the nose to each wing tip, and the back between them */
    int ox[4], oy[4], k = copies(x, y, SQ(13), ox, oy);

    for (int c = 0; c < k; c++) {
        seg(g, p[0] + ox[c], p[1] + oy[c], p[2] + ox[c], p[3] + oy[c]);
        seg(g, p[0] + ox[c], p[1] + oy[c], p[8] + ox[c], p[9] + oy[c]);
        seg(g, p[4] + ox[c], p[5] + oy[c], p[6] + ox[c], p[7] + oy[c]);
    }
}

static void draw_rock(const Rock *r)
{
    int p[2 * ROCK_VERTS], rad = SQ(rock_r[r->size]);

    for (int v = 0; v < ROCK_VERTS; v++)
        rot_pt(r->x, r->y, r->rot + v * (0x10000 / ROCK_VERTS), r->f[v], 0, rad / 256, &p[2 * v], &p[2 * v + 1]);
    shape(G_ROCK, p, ROCK_VERTS, 1, r->x, r->y, rad);
}

static void draw_ufo(void)
{
    /* in pixels at 480 for the big one: hull, band, dome */
    static const int pts[][4] = {
        { -12, 1, 12, 1 }, { -12, 1, -5, -3 }, { 12, 1, 5, -3 }, { -5, -3, 5, -3 },
        { -12, 1, -5, 5 }, { 12, 1, 5, 5 }, { -5, 5, 5, 5 },
        { -5, -3, -3, -7 }, { 5, -3, 3, -7 }, { -3, -7, 3, -7 },
    };
    int u = ufo.small ? S / 2 : S, ox[4], oy[4], k = copies(ufo.x, ufo.y, SQ(13), ox, oy);

    for (int c = 0; c < k; c++)
        for (int i = 0; i < (int)(sizeof pts / sizeof pts[0]); i++)
            seg(G_UFO, ((ufo.x + pts[i][0] * u) >> 8) + ox[c], ((ufo.y + pts[i][1] * u) >> 8) + oy[c],
                ((ufo.x + pts[i][2] * u) >> 8) + ox[c], ((ufo.y + pts[i][3] * u) >> 8) + oy[c]);
}

static void draw_shot(int g, const Shot *s)
{
    int x = s->x >> 8, y = s->y >> 8;

    /* a short streak behind it */
    seg(g, x, y, x - s->vx / 512, y - s->vy / 512);
    seg(g, x + 1, y, x + 1, y + 1);
}

static void draw_hud(void)
{
    char b[32];
    int u = SC(3) > 1 ? SC(3) : 1, m = SC(14);

    if (state != TITLE) {
        snprintf(b, sizeof b, "%d", score);
        text(G_WHITE, m, m, u, b);
    }
    if (hiscore > 0) {
        snprintf(b, sizeof b, "%d", hiscore);
        text_center(G_WHITE, m, u > 1 ? u - 1 : 1, b);
    }
    if (state == PLAY)
        for (int i = 0; i < lives && i < 10; i++)
            draw_ship_at(G_WHITE, SQ(20 + 18 * i) + m * Q, SQ(10) + m * Q + 7 * u * Q, 0xc000, S / 3);
}

static void draw(void)
{
    int u = SC(3) > 1 ? SC(3) : 1;

    for (int g = 0; g < NGROUPS; g++)
        nsegs[cur][g] = 0;

    for (int i = 0; i < MAX_ROCKS; i++)
        if (rocks[i].size)
            draw_rock(&rocks[i]);
    if (ufo.on)
        draw_ufo();
    for (int i = 0; i < MAX_USHOTS; i++)
        if (ushots[i].life > 0)
            draw_shot(G_USHOT, &ushots[i]);
    for (int i = 0; i < MAX_SHOTS; i++)
        if (shots[i].life > 0)
            draw_shot(G_WHITE, &shots[i]);
    for (int i = 0; i < MAX_PARTS; i++)
        if (parts[i].life > 0) {
            int x = parts[i].x >> 8, y = parts[i].y >> 8;

            seg(parts[i].group, x, y, x + 1, y);
        }
    if (ship.alive && !ship.invisible && state != OVER) {
        draw_ship_at(G_WHITE, ship.x, ship.y, ship.a, S / 2);
        if (ship.thrusting && (rnd() & 1)) {
            int p[6], len = -18 - (int)(rnd() % 6);

            rot_pt(ship.x, ship.y, ship.a, -10, -6, S / 2, &p[0], &p[1]);
            rot_pt(ship.x, ship.y, ship.a, len, 0, S / 2, &p[2], &p[3]);
            rot_pt(ship.x, ship.y, ship.a, -10, 6, S / 2, &p[4], &p[5]);
            shape(G_FLAME, p, 3, 0, ship.x, ship.y, SQ(14));
        }
    } else if (!ship.alive && ship.dead_for < 40) {
        for (int i = 0; i < 3; i++) {
            int x1, y1, x2, y2;

            rot_pt(debris[i].x, debris[i].y, debris[i].a, debris[i].l1x, debris[i].l1y, S / 2, &x1, &y1);
            rot_pt(debris[i].x, debris[i].y, debris[i].a, debris[i].l2x, debris[i].l2y, S / 2, &x2, &y2);
            seg(G_WHITE, x1, y1, x2, y2);
        }
    }

    draw_hud();

    /* the text that stays put: into the layer, when it has changed */
    if (backbuf) {
        char key[64];

        snprintf(key, sizeof key, "%d %d %d %d %d %d %dx%d", state, over_for > 20 && !demo, paused,
                 level_in > 0 && level_in < 30 ? level + 1 : 0, demo && state == PLAY, hiscore, W, H);
        if (strcmp(key, ov_key) == 0)
            return;
        strcpy(ov_key, key);
        for (int g = 0; g < NGROUPS; g++)
            novs[g] = 0;
        ov_x0 = ov_y0 = 0x7fff;
        ov_x1 = ov_y1 = 0;
        ov_on = ov_dirty = 1;
    }
    if (state == TITLE) {
        text_center(G_WHITE, H / 3, u * 2, "XASTEROIDS");
        text_center(G_WHITE, H / 3 + 18 * u, u, "PRESS SPACE TO START");
        text_center(G_ROCK, H - 14 * u, u > 1 ? u - 1 : 1, "ARROWS TURN, THRUST  SPACE FIRE  DOWN HYPERSPACE");
    } else if (state == OVER) {
        text_center(G_WHITE, H / 2 - 6 * u, u * 2, "GAME OVER");
        if (over_for > 20 && !demo)
            text_center(G_WHITE, H / 2 + 12 * u, u, "PRESS SPACE TO PLAY AGAIN");
    } else if (paused) {
        text_center(G_WHITE, H / 2 - 3 * u, u * 2, "PAUSED");
    } else if (level_in > 0 && level_in < 30) {
        char b[24];

        snprintf(b, sizeof b, "LEVEL %d", level + 1);
        text_center(G_WHITE, H / 2 - 3 * u, u * 2, b);
    }
    if (demo && state == PLAY)
        text_center(G_ROCK, H - 10 * u, u > 1 ? u - 1 : 1, "DEMO");
    ov_on = 0;
}

static void draw_groups(short **v, const int *n)
{
    for (int g = 0; g < NGROUPS; g++)
        if (n[g] > 0) {
            x_color(group_px[g]);
            x_segments(v[g], n[g]);
        }
}

/* Erase the last frame, draw this one. */
static void show(void)
{
    int last = !cur;

    x_color(black);
    if (backbuf) {
        x_fill_rect(0, 0, W, H);
        if (ov_dirty) {
            x_target(layer);
            x_fill_rect(0, 0, W, H);
            draw_groups(ovs, novs);
            x_target(0);
            ov_dirty = 0;
        }
        draw_groups(segs[cur], nsegs[cur]);
        if (ov_x1 > ov_x0) {
            xi_change_gc(0x1, 7);   /* function: GXor (x11.h has no call for it) */
            x_blit(layer, ov_x0, ov_y0, ov_x1 - ov_x0, ov_y1 - ov_y0, ov_x0, ov_y0);
            xi_change_gc(0x1, 3);   /* GXcopy */
        }
    } else {
        /* the last frame's segments again, in black */
        for (int g = 0; g < NGROUPS; g++)
            x_segments(segs[last][g], nsegs[last][g]);
        draw_groups(segs[cur], nsegs[cur]);
    }
    x_present();
    cur = last;
}

static void layout(void)
{
    int old_wq = WQ, old_hq = HQ, m;

    W = x_width;
    H = x_height;
    m = W < H ? W : H;
    S = m * 256 / 480;
    if (S < 64)
        S = 64;
    WQ = W * Q;
    HQ = H * Q;
    if (old_wq != 0 && (old_wq != WQ || old_hq != HQ)) {
        /* keep everything where it was, as a part of the window */
        for (int i = 0; i < MAX_ROCKS; i++) {
            rocks[i].x = (int)((long long)rocks[i].x * WQ / old_wq);
            rocks[i].y = (int)((long long)rocks[i].y * HQ / old_hq);
        }
        ship.x = (int)((long long)ship.x * WQ / old_wq);
        ship.y = (int)((long long)ship.y * HQ / old_hq);
        ufo.on = 0;
        memset(shots, 0, sizeof shots);
        memset(ushots, 0, sizeof ushots);
        memset(parts, 0, sizeof parts);
    }
    if (backbuf) {
        x_free_canvas(layer);
        layer = x_canvas(W, H);
        ov_key[0] = 0;              /* draw the layer again */
    }
    /* all black, and nothing of the last frame left to erase */
    x_color(black);
    x_fill_rect(0, 0, W, H);
    for (int g = 0; g < NGROUPS; g++)
        nsegs[0][g] = nsegs[1][g] = 0;
}

static long long now_ms(void)
{
    struct timespec t;

    clock_gettime(CLOCK_MONOTONIC, &t);
    return (long long)t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

static void key(int down, int k)
{
    if (k >= 'A' && k <= 'Z')
        k += 32;
    switch (k) {
    case X_KEY_LEFT: case 'a': k_left = down; t_left |= down; break;
    case X_KEY_RIGHT: case 'd': k_right = down; t_right |= down; break;
    case X_KEY_UP: case 'w': k_thrust = down; t_thrust |= down; break;
    case ' ': case X_KEY_CONTROL_L: case X_KEY_CONTROL_R:
        if (down && !k_fire)
            k_fire_edge = 1;
        k_fire = down;
        break;
    case X_KEY_DOWN: case 's': case 'h':
        if (down)
            k_hyper_edge = 1;
        break;
    }
}

static int done;

static void events(void)
{
    struct x_event e;

    while (x_event(&e)) {
        switch (e.type) {
        case XE_CLOSE:
            done = 1;
            break;
        case XE_RESIZE:
            layout();
            break;
        case XE_KEY_DOWN:
            if (e.key == 'q' || e.key == 'Q' || e.key == X_KEY_ESCAPE)
                done = 1;
            else if ((e.key == 'p' || e.key == 'P') && state == PLAY)
                paused = !paused;
            else if ((e.key == ' ' || e.key == X_KEY_RETURN || e.key == X_KEY_KP_ENTER) &&
                     (state == TITLE || (state == OVER && over_for > 20))) {
                demo = 0;
                new_game();
                /* start with nothing held; this press (not passed on to
                 * key()) doesn't fire */
                k_left = k_right = k_thrust = k_fire = k_fire_edge = k_hyper_edge = 0;
                t_left = t_right = t_thrust = 0;
            } else
                key(1, e.key);
            break;
        case XE_KEY_UP:
            key(0, e.key);
            break;
        }
    }
}

int main(int argc, char **argv)
{
    unsigned int win;
    int frames = -1, f = 0, sw = 0, sh = 0, w = 640, h = 480;
    long long next, t0, busy = 0;
    const char *display = NULL;

    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "-demo") == 0)
            demo = 1;
        else if (strcmp(argv[i], "-frames") == 0 && i + 1 < argc)
            frames = atoi(argv[++i]);
        else if (argv[i][0] != '-')
            display = argv[i];
        else {
            fprintf(stderr, "usage: xasteroids [-demo] [-frames N] [DISPLAY]\n");
            return 2;
        }
    }
    for (int i = 0; i < 3; i++)
        for (int g = 0; g < NGROUPS; g++) {
            short *v = malloc((size_t)group_cap[g] * 4 * sizeof(short));

            if (v == NULL)
                return 1;
            if (i < 2)
                segs[i][g] = v;
            else
                ovs[g] = v;
        }
    rng ^= (unsigned int)now_ms() * 2654435761u;
    if (rng == 0)
        rng = 1;

    if (x_open(display) < 0)
        return 1;
    black = x_rgb(0, 0, 0);
    x_background(black);
    x_screen_size(&sw, &sh);
    if (sw > 0 && sh > 0 && (sw < w || sh < h)) {
        w = sw;
        h = sh;
    }
    win = x_window("xasteroids", w, h);
    backbuf = x_frame() != win;     /* glass: drawn in the window itself */
    group_px[G_ROCK] = x_rgb(170, 170, 170);
    group_px[G_UFO] = x_rgb(85, 255, 85);
    group_px[G_USHOT] = x_rgb(255, 85, 255);
    group_px[G_FLAME] = x_rgb(255, 85, 85);
    group_px[G_SPARK] = x_rgb(255, 255, 85);
    group_px[G_WHITE] = x_rgb(255, 255, 255);
    layout();

    /* the title screen: rocks drift and the computer flies */
    level = 1;
    start_level();
    place_ship();
    if (demo)
        new_game();

    t0 = next = now_ms();
    for (; !done && f != frames; f++) {
        long long t;

        events();
        if (done)
            break;
        t = now_ms();
        for (int i = 0; i < STEPS; i++)
            step();
        draw();
        show();
        x_fence();                  /* at most one frame ahead of the server */
        busy += now_ms() - t;

        /* wait for the next frame's time, taking events as they come */
        next += FRAME_MS;
        t = now_ms();
        if (t > next + 4 * FRAME_MS)
            next = t;               /* far behind: don't hurry to catch up */
        while (t < next && !done) {
            x_wait((int)(next - t));
            events();
            t = now_ms();
        }
    }
    if (frames > 0 && f > 0)
        fprintf(stderr, "xasteroids: %d frames in %lld ms, %lld ms a frame busy, %llu bytes a frame\n", f,
                now_ms() - t0, busy / f, x_sent / (unsigned long long)f);
    x_close();
    return 0;
}
