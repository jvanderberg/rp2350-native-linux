/* dbg.rs, as rsc's generated Debug impls would call the runtime. */
#include <string.h>
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)
#define S(s) s, sizeof s - 1

typedef struct { int32_t x, y; } Point;
typedef struct { int64_t a; const char *s; size_t n; } Wrap;
enum { SH_EMPTY, SH_CIRCLE, SH_RECT, SH_PAIR };
typedef struct { uint32_t tag; double r; uint32_t w, h; Point p; uint32_t has; uint32_t c; } Shape;
typedef struct { const char *k; int32_t v; } KV;
typedef struct {
	const char *name; Point *pts; size_t npts; Shape s; int32_t t0; uint32_t t1; uint8_t one;
	KV *m; size_t nm; uint8_t *set; size_t nset; uint32_t has_none; int32_t none;
	int32_t *v; size_t nv;
} Nested;

static rs_formatter *g;

static int point_fmt(const void *self, rs_formatter *f)
{
	const Point *p = self;
	rs_dbg d;
	rs_dbg_struct_begin(&d, f, S("Point"));
	g = rs_dbg_field(&d, S("x")); rs_fmt_i32(g->out, g->spec, p->x);
	g = rs_dbg_field(&d, S("y")); rs_fmt_i32(g->out, g->spec, p->y);
	return rs_dbg_end(&d);
}

static int wrap_fmt(const void *self, rs_formatter *f)
{
	const Wrap *w = self;
	rs_dbg d;
	rs_dbg_tuple_begin(&d, f, S("Wrap"));
	g = rs_dbg_entry(&d); rs_fmt_i64(g->out, g->spec, w->a);
	g = rs_dbg_entry(&d); rs_fmt_str(g->out, g->spec, w->s, w->n);
	return rs_dbg_end(&d);
}

static int unit_fmt(const void *self, rs_formatter *f) { (void)self; return rs_write(f->out, S("Unit")); }
static int empty_fmt(const void *self, rs_formatter *f)
{
	rs_dbg d;
	(void)self;
	rs_dbg_struct_begin(&d, f, S("Empty"));
	return rs_dbg_end(&d);
}
static int unit_tuple_fmt(const void *self, rs_formatter *f) { (void)self; return rs_fmt_pad(f, S("()")); }

static int shape_fmt(const void *self, rs_formatter *f)
{
	const Shape *s = self;
	rs_dbg d, o;
	switch (s->tag) {
	case SH_EMPTY: return rs_write(f->out, S("Empty"));
	case SH_CIRCLE:
		rs_dbg_tuple_begin(&d, f, S("Circle"));
		g = rs_dbg_entry(&d); rs_fmt_f64(g->out, g->spec, s->r);
		return rs_dbg_end(&d);
	case SH_RECT:
		rs_dbg_struct_begin(&d, f, S("Rect"));
		g = rs_dbg_field(&d, S("w")); rs_fmt_u32(g->out, g->spec, s->w);
		g = rs_dbg_field(&d, S("h")); rs_fmt_u32(g->out, g->spec, s->h);
		return rs_dbg_end(&d);
	default:
		rs_dbg_tuple_begin(&d, f, S("Pair"));
		point_fmt(&s->p, rs_dbg_entry(&d));
		g = rs_dbg_entry(&d);
		if (!s->has) {
			rs_write(g->out, S("None"));
		} else {
			rs_dbg_tuple_begin(&o, g, S("Some"));
			g = rs_dbg_entry(&o); rs_fmt_char(g->out, g->spec, s->c);
			rs_dbg_end(&o);
		}
		return rs_dbg_end(&d);
	}
}

static int nested_fmt(const void *self, rs_formatter *f)
{
	const Nested *n = self;
	rs_dbg d, l;
	size_t i;
	rs_formatter *h;
	rs_dbg_struct_begin(&d, f, S("Nested"));
	g = rs_dbg_field(&d, S("name")); rs_fmt_str(g->out, g->spec, n->name, strlen(n->name));
	h = rs_dbg_field(&d, S("pts"));
	rs_dbg_list_begin(&l, h);
	for (i = 0; i < n->npts; i++)
		point_fmt(&n->pts[i], rs_dbg_entry(&l));
	rs_dbg_end(&l);
	shape_fmt(&n->s, rs_dbg_field(&d, S("s")));
	h = rs_dbg_field(&d, S("t"));
	rs_dbg_tuple_begin(&l, h, S(""));
	g = rs_dbg_entry(&l); rs_fmt_i32(g->out, g->spec, n->t0);
	g = rs_dbg_entry(&l); rs_fmt_bool(g->out, g->spec, n->t1);
	rs_dbg_end(&l);
	h = rs_dbg_field(&d, S("one"));
	rs_dbg_tuple_begin(&l, h, S(""));
	g = rs_dbg_entry(&l); rs_fmt_u32(g->out, g->spec, n->one);
	rs_dbg_end(&l);
	unit_tuple_fmt(0, rs_dbg_field(&d, S("unit")));
	unit_fmt(0, rs_dbg_field(&d, S("u")));
	h = rs_dbg_field(&d, S("m"));
	rs_dbg_map_begin(&l, h);
	for (i = 0; i < n->nm; i++) {
		g = rs_dbg_key(&l); rs_fmt_str(g->out, g->spec, n->m[i].k, strlen(n->m[i].k));
		g = rs_dbg_value(&l); rs_fmt_i32(g->out, g->spec, n->m[i].v);
	}
	rs_dbg_end(&l);
	h = rs_dbg_field(&d, S("set"));
	rs_dbg_set_begin(&l, h);
	for (i = 0; i < n->nset; i++) {
		g = rs_dbg_entry(&l); rs_fmt_u32(g->out, g->spec, n->set[i]);
	}
	rs_dbg_end(&l);
	g = rs_dbg_field(&d, S("none")); rs_write(g->out, S("None"));
	h = rs_dbg_field(&d, S("v"));
	rs_dbg_list_begin(&l, h);
	rs_dbg_end(&l);
	empty_fmt(0, rs_dbg_field(&d, S("e")));
	return rs_dbg_end(&d);
}

static const rs_spec D5 = { ' ', 5, 0, RS_F_WIDTH, 0, '?', 0 };
static const rs_spec DL4 = { ' ', 4, 0, RS_F_WIDTH, RS_ALIGN_LEFT, '?', 0 };
static const rs_spec DX = { ' ', 0, 0, RS_F_DBG_LHEX, 0, '?', 0 };
static const rs_spec DPX = { ' ', 0, 0, RS_F_DBG_LHEX | RS_F_ALT, 0, '?', 0 };
static const rs_spec DPUX = { ' ', 0, 0, RS_F_DBG_UHEX | RS_F_ALT, 0, '?', 0 };
static const rs_spec DP = { ' ', 0, 0, RS_F_ALT, 0, '?', 0 };
static const rs_spec D6 = { ' ', 6, 0, RS_F_WIDTH, 0, '?', 0 };

static void show(rs_fmt_fn fn, const void *v, const rs_spec *s)
{
	rs_formatter f;
	f.out = &rs_stdout;
	f.spec = s;
	fn(v, &f);
}

static int tuple1_fmt(const void *self, rs_formatter *f)
{
	rs_dbg d;
	(void)self;
	rs_dbg_tuple_begin(&d, f, S(""));
	g = rs_dbg_entry(&d); rs_fmt_i32(g->out, g->spec, 1);
	return rs_dbg_end(&d);
}

static int tuple3_fmt(const void *self, rs_formatter *f)
{
	rs_dbg d;
	(void)self;
	rs_dbg_tuple_begin(&d, f, S(""));
	g = rs_dbg_entry(&d); rs_fmt_i32(g->out, g->spec, 1);
	g = rs_dbg_entry(&d); rs_fmt_str(g->out, g->spec, S("two"));
	g = rs_dbg_entry(&d); rs_fmt_f64(g->out, g->spec, 3.5);
	return rs_dbg_end(&d);
}

/* ((), ((),)) */
static int units_fmt(const void *self, rs_formatter *f)
{
	rs_dbg d, e;
	(void)self;
	rs_dbg_tuple_begin(&d, f, S(""));
	unit_tuple_fmt(0, rs_dbg_entry(&d));
	rs_dbg_tuple_begin(&e, rs_dbg_entry(&d), S(""));
	unit_tuple_fmt(0, rs_dbg_entry(&e));
	rs_dbg_end(&e);
	return rs_dbg_end(&d);
}

/* Some(Point { x: 10, y: 11 }) */
static int some_point_fmt(const void *self, rs_formatter *f)
{
	rs_dbg d;
	rs_dbg_tuple_begin(&d, f, S("Some"));
	point_fmt(self, rs_dbg_entry(&d));
	return rs_dbg_end(&d);
}

/* vec![vec![1, 2], vec![]] */
static int vecvec_fmt(const void *self, rs_formatter *f)
{
	rs_dbg d, e;
	(void)self;
	rs_dbg_list_begin(&d, f);
	rs_dbg_list_begin(&e, rs_dbg_entry(&d));
	g = rs_dbg_entry(&e); rs_fmt_i32(g->out, g->spec, 1);
	g = rs_dbg_entry(&e); rs_fmt_i32(g->out, g->spec, 2);
	rs_dbg_end(&e);
	rs_dbg_list_begin(&e, rs_dbg_entry(&d));
	rs_dbg_end(&e);
	return rs_dbg_end(&d);
}

static int emptymap_fmt(const void *self, rs_formatter *f)
{
	rs_dbg d;
	(void)self;
	rs_dbg_map_begin(&d, f);
	return rs_dbg_end(&d);
}

int rs_user_main(void)
{
	Point p = { 1, -2 }, q = { 255, 16 }, z = { 0, 0 }, pts[2] = { { 1, 2 }, { 3, 4 } }, t = { 10, 11 };
	Wrap w1 = { -1, S("q\n") }, w2 = { 7, S("a\"b") }, w3 = { 1, S("multi\nline") };
	Shape s0 = { SH_EMPTY }, s1 = { SH_CIRCLE, 1.0 }, s2 = { SH_RECT, 0, 3, 4 }, s3 = { SH_PAIR };
	Shape sc = { SH_CIRCLE, -0.5 };
	KV m[2] = { { "a", 1 }, { "b", 2 } };
	uint8_t set[3] = { 1, 2, 3 };
	Nested n;
	s3.p = z; s3.has = 1; s3.c = 'z';
	memset(&n, 0, sizeof n);
	n.name = "n"; n.pts = pts; n.npts = 2; n.s.tag = SH_RECT; n.s.w = 5; n.s.h = 6;
	n.t0 = -7; n.t1 = 1; n.one = 8; n.m = m; n.nm = 2; n.set = set; n.nset = 3;

	show(point_fmt, &p, &rs_spec_debug); W("\n");
	show(point_fmt, &p, &D5); W("|"); show(point_fmt, &p, &DL4); W("|");
	show(point_fmt, &q, &DX); W("|"); show(wrap_fmt, &w1, &DPX); W("\n");
	show(wrap_fmt, &w2, &rs_spec_debug); W(" "); show(unit_fmt, 0, &rs_spec_debug); W(" ");
	show(empty_fmt, 0, &rs_spec_debug); W(" "); show(unit_tuple_fmt, 0, &rs_spec_debug); W("\n");
	show(shape_fmt, &s0, &rs_spec_debug); W(" "); show(shape_fmt, &s1, &rs_spec_debug); W(" ");
	show(shape_fmt, &s2, &rs_spec_debug); W(" "); show(shape_fmt, &s3, &rs_spec_debug); W("\n");
	show(tuple1_fmt, 0, &rs_spec_debug); W(" "); show(tuple3_fmt, 0, &rs_spec_debug); W(" ");
	show(units_fmt, 0, &rs_spec_debug); W(" "); show(unit_tuple_fmt, 0, &D6); W("|\n");
	show(nested_fmt, &n, &rs_spec_debug); W("\n");
	show(nested_fmt, &n, &DP); W("\n");
	show(tuple1_fmt, 0, &DP); W("\n");
	show(unit_fmt, 0, &DP); W(" "); show(shape_fmt, &sc, &DP); W(" "); show(wrap_fmt, &w3, &DP); W("\n");
	show(some_point_fmt, &t, &DPUX); W("\n");
	show(vecvec_fmt, 0, &DP); W("\n");
	show(emptymap_fmt, 0, &DP); W("\n");
	return 0;
}
