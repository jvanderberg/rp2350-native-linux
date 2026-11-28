/*
 * fmt_float.c: f32 and f64 as core::fmt prints them.
 *
 * Shortest digits: the fewest significant digits that read back as the
 * same float, and among those the closest to it, the upper one on an
 * exact tie (what Rust's Grisu/Dragon shortest mode gives). musl's printf
 * prints correctly rounded digits and its strtod/strtof round correctly,
 * so: print x once to 18 digits ("%.17e"); for a digit count p, round
 * that half up to get the closest p-digit decimal (looking at x's exact
 * expansion in the rare case the 18 digits can't tell); if it doesn't
 * read back, its neighbours one unit in the last place either way are the
 * only other candidates, and only at a power of two, where the rounding
 * interval is asymmetric. "Some p-digit decimal reads back" is monotone
 * in p, so p is found by binary search over 1..17 (1..9 for f32).
 *
 * With a precision, "%.*f" and "%.*e" give the exact layout: correctly
 * rounded, ties to even, as Rust's exact mode.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "rsrt_impl.h"

typedef struct {
	char d[20]; /* significant digits, no NUL */
	int n;      /* how many */
	int e;      /* decimal exponent of the first digit: d[0].d[1..] * 10^e */
} digits;

static int reads_back(const digits *g, double x, int f32)
{
	char b[40];
	int i, k = 0;
	b[k++] = g->d[0];
	b[k++] = '.';
	for (i = 1; i < g->n; i++)
		b[k++] = g->d[i];
	snprintf(b + k, sizeof b - (size_t)k, "e%d", g->e);
	if (f32) {
		float y = strtof(b, 0), xf = (float)x;
		return memcmp(&y, &xf, 4) == 0;
	} else {
		double y = strtod(b, 0);
		return memcmp(&y, &x, 8) == 0;
	}
}

/* g plus or minus one unit in its last digit, staying at g->n digits */
static void step(digits *g, int up)
{
	int i = g->n - 1;
	if (up) {
		while (i >= 0 && g->d[i] == '9')
			g->d[i--] = '0';
		if (i < 0) {
			g->d[0] = '1';	/* 9.99 -> 1.00, one power up */
			g->e++;
		} else {
			g->d[i]++;
		}
	} else {
		for (i = 1; i < g->n && g->d[i] == '0'; i++)
			;
		if (g->d[0] == '1' && i == g->n) {
			/* 1.00e5 -> 9.99e4: the grid below a power of ten is finer */
			memset(g->d, '9', (size_t)g->n);
			g->e--;
			return;
		}
		i = g->n - 1;
		while (g->d[i] == '0')
			g->d[i--] = '9';
		g->d[i]--;
	}
}

/* What shortest() knows about x: its first 18 significant digits,
 * correctly rounded, and whether its rounding interval is asymmetric. */
typedef struct {
	digits r;     /* "%.17e": 18 digits, rounded half to even */
	double x;
	int f32;
	int pow2;     /* mantissa bits all zero: the interval below is narrower */
	int exact_p;  /* the digit position exact_d is for, or -1 */
	char exact_d; /* x's exact digit at exact_p */
} sctx;

/* x's exact digit at position p (0-based), from its full expansion: a
 * double has at most 767 significant digits, an f32 at most 112, and
 * musl prints them exactly. Only needed in the rare case below. */
static char exact_digit(sctx *c, int p)
{
	char big[800];
	int i, k;
	if (c->exact_p == p)
		return c->exact_d;
	snprintf(big, sizeof big, "%.*e", c->f32 ? 119 : 766, c->x);
	for (i = 0, k = 0; big[i] != 'e'; i++) {
		if (big[i] == '.')
			continue;
		if (k++ == p)
			break;
	}
	c->exact_p = p;
	c->exact_d = big[i];
	return big[i];
}

/* Round x to p digits half up (closest, and on an exact tie the upper:
 * Rust's shortest mode). From the 18 rounded digits that is decided by
 * digit p, except when digits p.. read "5000..": then x itself may be
 * just below the half, and its exact digit p says so ('4' below). */
static int round_up(sctx *c, int p)
{
	int i;
	if (c->r.d[p] != '5')
		return c->r.d[p] > '5';
	for (i = p + 1; i < 18; i++)
		if (c->r.d[i] != '0')
			return 1;
	return exact_digit(c, p) != '4';
}

/* The p-digit decimal that reads back as x, if any, into g. */
static int try_digits(sctx *c, int p, digits *g)
{
	digits t;
	g->n = p;
	g->e = c->r.e;
	memcpy(g->d, c->r.d, (size_t)p);
	if (round_up(c, p))
		step(g, 1);
	if (reads_back(g, c->x, c->f32))
		return 1;
	/* symmetric interval: if the closest doesn't read back, none does */
	if (!c->pow2)
		return 0;
	t = *g;
	step(&t, 1);
	if (reads_back(&t, c->x, c->f32)) {
		*g = t;
		return 1;
	}
	t = *g;
	step(&t, 0);
	if (reads_back(&t, c->x, c->f32)) {
		*g = t;
		return 1;
	}
	return 0;
}

/* shortest digits of x > 0, finite */
static void shortest(double x, int f32, digits *g)
{
	char b[40], *q;
	sctx c;
	int lo = 1, hi = f32 ? 9 : 17, mid, neg;
	digits t;
	uint64_t bits;
	float xf = (float)x;
	uint32_t fb;
	c.x = x;
	c.f32 = f32;
	c.exact_p = -1;
	if (f32) {
		memcpy(&fb, &xf, 4);
		c.pow2 = (fb & 0x7fffff) == 0;
	} else {
		memcpy(&bits, &x, 8);
		c.pow2 = (bits & 0xfffffffffffffull) == 0;
	}
	snprintf(b, sizeof b, "%.17e", x);
	c.r.n = 0;
	for (q = b; *q != 'e'; q++)
		if (*q != '.')
			c.r.d[c.r.n++] = *q;
	neg = q[1] == '-';
	c.r.e = 0;
	for (q += 2; *q; q++)
		c.r.e = c.r.e * 10 + (*q - '0');
	if (neg)
		c.r.e = -c.r.e;
	try_digits(&c, hi, g);
	while (lo < hi) {
		mid = (lo + hi) / 2;
		if (try_digits(&c, mid, &t)) {
			*g = t;
			hi = mid;
		} else {
			lo = mid + 1;
		}
	}
	while (g->n > 1 && g->d[g->n - 1] == '0')
		g->n--;
}

/* A growable buffer for the formatted body: a 64-byte stack array, or the
 * heap for long numbers (1e300 in Display, large precisions). */
typedef struct {
	char *p;
	size_t n, cap;
	char small[64];
} obuf;

static void ob_init(obuf *o, size_t need)
{
	o->n = 0;
	o->cap = sizeof o->small;
	o->p = o->small;
	if (need > o->cap) {
		o->p = rs_alloc(need, 1);
		o->cap = need;
	}
}

static void ob_put(obuf *o, const char *s, size_t n)
{
	memcpy(o->p + o->n, s, n);
	o->n += n;
}

static void ob_zeros(obuf *o, size_t n)
{
	memset(o->p + o->n, '0', n);
	o->n += n;
}

static void ob_free(obuf *o)
{
	if (o->p != o->small)
		rs_dealloc(o->p, o->cap, 1);
}

static int emit(rs_sink *w, const rs_spec *s, const char *sign, obuf *o)
{
	int r = rs__pad_parts(w, s, sign, o->p, o->n);
	ob_free(o);
	return r;
}

/* Shortest digits laid out without an exponent, with at least minfrac
 * fractional digits (0 for Display, 1 for Debug). */
static int decimal_shortest(rs_sink *w, const rs_spec *s, const char *sign,
	const digits *g, int minfrac)
{
	obuf o;
	int ip, frac;
	if (g->e >= 0) {
		ip = g->e + 1; /* integer digits */
		ob_init(&o, (size_t)ip + (size_t)g->n + 4);
		if (g->n <= ip) {
			ob_put(&o, g->d, (size_t)g->n);
			ob_zeros(&o, (size_t)(ip - g->n));
			frac = 0;
		} else {
			ob_put(&o, g->d, (size_t)ip);
			ob_put(&o, ".", 1);
			ob_put(&o, g->d + ip, (size_t)(g->n - ip));
			frac = g->n - ip;
		}
		if (frac < minfrac) {
			if (frac == 0)
				ob_put(&o, ".", 1);
			ob_zeros(&o, (size_t)(minfrac - frac));
		}
	} else {
		ob_init(&o, (size_t)(-g->e) + (size_t)g->n + 4);
		ob_put(&o, "0.", 2);
		ob_zeros(&o, (size_t)(-g->e - 1));
		ob_put(&o, g->d, (size_t)g->n);
	}
	return emit(w, s, sign, &o);
}

static void put_exp(obuf *o, int e, int upper)
{
	char b[8], *end = b + sizeof b, *d;
	ob_put(o, upper ? "E" : "e", 1);
	if (e < 0) {
		ob_put(o, "-", 1);
		e = -e;
	}
	d = rs__dec64(end, (uint64_t)e);
	ob_put(o, d, (size_t)(end - d));
}

static int exp_shortest(rs_sink *w, const rs_spec *s, const char *sign,
	const digits *g, int upper)
{
	obuf o;
	ob_init(&o, 32);
	ob_put(&o, g->d, 1);
	if (g->n > 1) {
		ob_put(&o, ".", 1);
		ob_put(&o, g->d + 1, (size_t)(g->n - 1));
	}
	put_exp(&o, g->e, upper);
	return emit(w, s, sign, &o);
}

/* {:.N} */
static int decimal_exact(rs_sink *w, const rs_spec *s, const char *sign,
	double x, uint32_t prec)
{
	obuf o;
	ob_init(&o, 320 + (size_t)prec);
	o.n = (size_t)snprintf(o.p, o.cap, "%.*f", (int)prec, x);
	return emit(w, s, sign, &o);
}

/* {:.Ne} */
static int exp_exact(rs_sink *w, const rs_spec *s, const char *sign,
	double x, uint32_t prec, int upper)
{
	obuf o;
	char *e;
	int ev = 0, neg = 0;
	ob_init(&o, 16 + (size_t)prec);
	o.n = (size_t)snprintf(o.p, o.cap, "%.*e", (int)prec, x);
	e = memchr(o.p, 'e', o.n);
	o.n = (size_t)(e - o.p);
	if (e[1] == '-')
		neg = 1;
	for (e += 2; *e; e++)
		ev = ev * 10 + (*e - '0');
	put_exp(&o, neg ? -ev : ev, upper);
	return emit(w, s, sign, &o);
}

static int fmt_float(rs_sink *w, const rs_spec *s, double x, uint64_t bits, int f32)
{
	int neg = (int)(bits >> 63), t = s->type;
	int is_nan = (bits & 0x7fffffffffffffffull) > 0x7ff0000000000000ull;
	int is_inf = (bits & 0x7fffffffffffffffull) == 0x7ff0000000000000ull;
	int is_zero = (bits & 0x7fffffffffffffffull) == 0;
	const char *sign = neg ? "-" : (s->flags & RS_F_PLUS) ? "+" : "";
	digits g;
	obuf o;
	if (neg) {
		bits &= 0x7fffffffffffffffull;
		memcpy(&x, &bits, 8);
	}
	if (is_nan || is_inf) {
		ob_init(&o, 4);
		if (is_nan) {
			sign = "";
			ob_put(&o, "NaN", 3);
		} else {
			ob_put(&o, "inf", 3);
		}
		return emit(w, s, sign, &o);
	}
	if (t == 'e' || t == 'E') {
		if (s->flags & RS_F_PREC)
			return exp_exact(w, s, sign, x, s->precision, t == 'E');
		if (is_zero) {
			g.d[0] = '0';
			g.n = 1;
			g.e = 0;
		} else {
			shortest(x, f32, &g);
		}
		return exp_shortest(w, s, sign, &g, t == 'E');
	}
	if (s->flags & RS_F_PREC)
		return decimal_exact(w, s, sign, x, s->precision);
	if (is_zero) {
		g.d[0] = '0';
		g.n = 1;
		g.e = 0;
		return decimal_shortest(w, s, sign, &g, t == '?');
	}
	shortest(x, f32, &g);
	if (t == '?' && (g.e >= 16 || g.e < -4))	/* 1e16 <= |x| or |x| < 1e-4 */
		return exp_shortest(w, s, sign, &g, 0);
	return decimal_shortest(w, s, sign, &g, t == '?');
}

int rs_fmt_f64(rs_sink *w, const rs_spec *s, double v)
{
	uint64_t b;
	memcpy(&b, &v, 8);
	return fmt_float(w, s, v, b, 0);
}

int rs_fmt_f32(rs_sink *w, const rs_spec *s, float v)
{
	double x = v; /* exact */
	uint64_t b;
	memcpy(&b, &x, 8);
	return fmt_float(w, s, x, b, 1);
}
