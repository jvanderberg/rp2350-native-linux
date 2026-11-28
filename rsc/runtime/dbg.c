/*
 * dbg.c: the Debug builders (core::fmt::builders): DebugStruct,
 * DebugTuple, DebugList, DebugSet, DebugMap, compact and pretty ({:#?}).
 *
 * Rust writes each pretty field as "name: value,\n" through a PadAdapter
 * that indents every line. Here the ",\n" after a field is written when
 * the next field (or the end) comes, since the value is written by the
 * caller between the calls. The adapter's state carries over, which gives
 * the same output as Rust's fresh adapter per field.
 */
#include <string.h>
#include "rsrt_impl.h"

enum { K_STRUCT, K_TUPLE, K_LIST, K_SET, K_MAP };

/* PadAdapter: "    " at the start of every line */
static int pad_write(rs_sink *self, const char *p, size_t n)
{
	rs_pad *a = (rs_pad *)self;
	while (n) {
		const char *nl = memchr(p, '\n', n);
		size_t k = nl ? (size_t)(nl - p) + 1 : n;
		if (a->on_newline && a->out->write(a->out, "    ", 4))
			return 1;
		a->on_newline = nl != 0;
		if (a->out->write(a->out, p, k))
			return 1;
		p += k;
		n -= k;
	}
	return 0;
}

static void put(rs_dbg *d, rs_sink *w, const char *s, size_t n)
{
	if (!d->err && w->write(w, s, n))
		d->err = 1;
}

static void begin(rs_dbg *d, rs_formatter *f, int kind, const char *name, size_t n)
{
	d->f = f;
	d->kind = (uint8_t)kind;
	d->pretty = (f->spec->flags & RS_F_ALT) != 0;
	d->err = 0;
	d->empty_name = n == 0;
	d->fields = 0;
	d->pad.base.write = pad_write;
	d->pad.out = f->out;
	d->pad.on_newline = 1;
	d->inner.out = &d->pad.base;
	d->inner.spec = f->spec;
	put(d, f->out, name, n);
	if (kind == K_LIST)
		put(d, f->out, "[", 1);
	else if (kind == K_SET || kind == K_MAP)
		put(d, f->out, "{", 1);
}

void rs_dbg_struct_begin(rs_dbg *d, rs_formatter *f, const char *name, size_t n)
{
	begin(d, f, K_STRUCT, name, n);
}

void rs_dbg_tuple_begin(rs_dbg *d, rs_formatter *f, const char *name, size_t n)
{
	begin(d, f, K_TUPLE, name, n);
}

void rs_dbg_list_begin(rs_dbg *d, rs_formatter *f)
{
	begin(d, f, K_LIST, "", 0);
}

void rs_dbg_set_begin(rs_dbg *d, rs_formatter *f)
{
	begin(d, f, K_SET, "", 0);
}

void rs_dbg_map_begin(rs_dbg *d, rs_formatter *f)
{
	begin(d, f, K_MAP, "", 0);
}

/* Start the next field or entry: the opener or the separator. Returns the
 * formatter for what follows. */
static rs_formatter *next(rs_dbg *d)
{
	rs_sink *w = d->f->out;
	if (d->pretty) {
		if (d->fields == 0) {
			switch (d->kind) {
			case K_STRUCT: put(d, w, " {\n", 3); break;
			case K_TUPLE: put(d, w, "(\n", 2); break;
			default: put(d, w, "\n", 1); break;
			}
		} else {
			put(d, &d->pad.base, ",\n", 2);
		}
		d->fields++;
		return &d->inner;
	}
	if (d->fields == 0) {
		if (d->kind == K_STRUCT)
			put(d, w, " { ", 3);
		else if (d->kind == K_TUPLE)
			put(d, w, "(", 1);
	} else {
		put(d, w, ", ", 2);
	}
	d->fields++;
	return d->f;
}

rs_formatter *rs_dbg_field(rs_dbg *d, const char *name, size_t n)
{
	rs_formatter *g = next(d);
	put(d, g->out, name, n);
	put(d, g->out, ": ", 2);
	return g;
}

rs_formatter *rs_dbg_entry(rs_dbg *d)
{
	return next(d);
}

rs_formatter *rs_dbg_key(rs_dbg *d)
{
	return next(d);
}

rs_formatter *rs_dbg_value(rs_dbg *d)
{
	rs_formatter *g = d->pretty ? &d->inner : d->f;
	put(d, g->out, ": ", 2);
	return g;
}

int rs_dbg_end(rs_dbg *d)
{
	rs_sink *w = d->f->out;
	if (d->fields && d->pretty)
		put(d, &d->pad.base, ",\n", 2);
	switch (d->kind) {
	case K_STRUCT:
		if (d->fields)
			put(d, w, d->pretty ? "}" : " }", d->pretty ? 1 : 2);
		break;
	case K_TUPLE:
		if (d->fields) {
			if (d->fields == 1 && d->empty_name && !d->pretty)
				put(d, w, ",", 1);
			put(d, w, ")", 1);
		}
		break;
	case K_LIST:
		put(d, w, "]", 1);
		break;
	default:
		put(d, w, "}", 1);
		break;
	}
	return d->err;
}
