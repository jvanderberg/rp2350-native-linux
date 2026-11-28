/* panics.rs: the panic calls rsc's generated code makes. The locations are
 * the ones rustc reports for panics.rs. */
#include <string.h>
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)
#define S(s) s, sizeof s - 1
#define L(n, c) static const rs_loc L##n = { "cases/panics.rs", 15, 13 + n, c }

L(1, 24); L(2, 24); L(3, 24); L(4, 24); L(5, 24); L(6, 24); L(7, 24); L(8, 24);
L(9, 24); L(10, 25); L(11, 25); L(12, 33); L(13, 69); L(14, 33); L(15, 41);
L(16, 38); L(17, 27); L(18, 27); L(19, 27); L(20, 27); L(21, 27); L(22, 27);
L(23, 27); L(24, 27); L(25, 17); L(26, 17); L(27, 17); L(28, 17); L(29, 17);
L(30, 17); L(31, 32); L(32, 17);

typedef struct { int32_t code; const char *why; size_t n; } E;

static int e_debug(const void *self, rs_formatter *f)
{
	const E *e = self;
	rs_dbg d;
	rs_formatter *g;
	rs_dbg_struct_begin(&d, f, S("E"));
	g = rs_dbg_field(&d, S("code")); rs_fmt_i32(g->out, g->spec, e->code);
	g = rs_dbg_field(&d, S("why")); rs_fmt_str(g->out, g->spec, e->why, e->n);
	return rs_dbg_end(&d);
}

static int i32_debug(const void *v, rs_formatter *f) { return rs_fmt_i32(f->out, f->spec, *(const int32_t *)v); }
static int u8_debug(const void *v, rs_formatter *f) { return rs_fmt_u32(f->out, f->spec, *(const uint8_t *)v); }
static int f64_debug(const void *v, rs_formatter *f) { return rs_fmt_f64(f->out, f->spec, *(const double *)v); }
typedef struct { const char *p; size_t n; } Str;
static int str_debug(const void *v, rs_formatter *f) { const Str *s = v; return rs_fmt_str(f->out, f->spec, s->p, s->n); }

static uint32_t parse(const char *p, size_t n)
{
	uint32_t v = 0;
	while (n--)
		v = v * 10 + (uint32_t)(*p++ - '0');
	return v;
}

static const rs_spec R4 = { ' ', 4, 0, RS_F_WIDTH, RS_ALIGN_RIGHT, 0, 0 };

int rs_user_main(void)
{
	uint64_t a = rs_arg(1);
	uint32_t which = parse((const char *)(uintptr_t)(uint32_t)a, (size_t)(a >> 32));
	const char *s = "h\303\251llo";
	rs_sink *w;
	W("before "); rs_fmt_u32(&rs_stdout, &rs_spec_display, which); W("\n");
	W("partial");
	switch (which) {
	case 1: rs_panic_bounds(3, 3, &L1);
	case 2: rs_panic_overflow(RS_OV_ADD, &L2);
	case 3: rs_panic_overflow(RS_OV_SUB, &L3);
	case 4: rs_panic_overflow(RS_OV_MUL, &L4);
	case 5: rs_panic_overflow(RS_OV_NEG, &L5);
	case 6: rs_panic_overflow(RS_OV_SHL, &L6);
	case 7: rs_panic_overflow(RS_OV_SHR, &L7);
	case 8: rs_panic_overflow(RS_OV_DIV_ZERO, &L8);
	case 9: rs_panic_overflow(RS_OV_REM_ZERO, &L9);
	case 10: rs_panic_overflow(RS_OV_DIV, &L10);
	case 11: rs_panic_overflow(RS_OV_REM, &L11);
	case 12: rs_panic_unwrap_none(&L12);
	case 13: { E e = { 5, S("bad\tthing") }; rs_panic_unwrap_err(&e, e_debug, &L13); }
	case 14: rs_panic_str(S("needed a value"), &L14);
	case 15: { int32_t e = -3; rs_panic_expect_err(S("wanted ok"), &e, i32_debug, &L15); }
	case 16: { uint8_t ok = 9; rs_panic_unwrap_err_ok(&ok, u8_debug, &L16); }
	case 17: rs_panic_slice_order(2, 1, &L17);
	case 18: rs_panic_slice_end(4, 3, &L18);
	case 19: rs_panic_slice_start(5, 3, &L19);
	case 20: rs_panic_str_slice(s, 6, 7, 6, &L20);
	case 21: rs_panic_str_slice(s, 6, 0, 8, &L21);
	case 22: rs_panic_str_slice(s, 6, 4, 3, &L22);
	case 23: rs_panic_str_slice(s, 6, 2, 6, &L23);
	case 24: rs_panic_str_slice(s, 6, 0, 2, &L24);
	case 25: { int32_t l = 1, r = 2; rs_panic_assert(0, &l, i32_debug, &r, i32_debug, &L25); }
	case 26: { Str l = { S("a") }, r = { S("a") }; rs_panic_assert(1, &l, str_debug, &r, str_debug, &L26); }
	case 27: {
		double l = 1.5, r = 2.0;
		w = rs_panic_begin(&L27);
		rs_write(w, S("assertion `left == right` failed: "));
		rs_write(w, S("values ")); rs_fmt_i32(w, &rs_spec_display, 1);
		rs_write(w, S(" and ")); rs_fmt_str(w, &rs_spec_debug, S("x"));
		rs_panic_assert_end(&l, f64_debug, &r, f64_debug);
	}
	case 28: rs_panic_str(S("plain message"), &L28);
	case 29:
		w = rs_panic_begin(&L29);
		rs_write(w, S("formatted ")); rs_fmt_i32(w, &rs_spec_display, 5);
		rs_write(w, S(" ")); rs_fmt_str(w, &rs_spec_debug, S("q"));
		rs_write(w, S(" ")); rs_fmt_char(w, &R4, 'c'); rs_write(w, S("|"));
		rs_panic_end();
	case 30: rs_panic_str(S("internal error: entered unreachable code"), &L30);
	case 31: rs_panic_str(S("assertion failed: x > 5"), &L31);
	case 32: rs_panic_str(S("not yet implemented"), &L32);
	case 33: W("done\n"); break;
	}
	return 0;
}
