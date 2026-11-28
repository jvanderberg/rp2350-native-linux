/* alloc.rs */
#include <string.h>
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)
#define O &rs_stdout

static const rs_spec R3000 = { ' ', 3000, 0, RS_F_WIDTH, RS_ALIGN_RIGHT, 0, 0 };

int rs_user_main(void)
{
	static const size_t aligns[] = { 1, 2, 4, 8, 16, 32, 64, 256, 4096 };
	size_t k, i;
	rs_string s = { (char *)1, 0, 0 }, t = { (char *)1, 0, 0 };
	rs_string_sink ss, ts;
	for (k = 0; k < sizeof aligns / sizeof *aligns; k++) {
		size_t align = aligns[k];
		unsigned char *p = rs_alloc(100, align), *q, *r, *z;
		int kept = 1, kept2 = 1, zero = 1;
		uintptr_t pa = (uintptr_t)p;
		for (i = 0; i < 100; i++) p[i] = (unsigned char)i;
		q = rs_realloc(p, 100, align, 5000);
		for (i = 0; i < 100; i++) kept &= q[i] == i;
		r = rs_realloc(q, 5000, align, 50);
		for (i = 0; i < 50; i++) kept2 &= r[i] == i;
		W("align "); rs_fmt_u32(O, &rs_spec_display, align);
		W(" aligned "); rs_fmt_bool(O, &rs_spec_display, pa % align == 0);
		W(" "); rs_fmt_bool(O, &rs_spec_display, (uintptr_t)q % align == 0);
		W(" "); rs_fmt_bool(O, &rs_spec_display, (uintptr_t)r % align == 0);
		W(" kept "); rs_fmt_bool(O, &rs_spec_display, kept);
		W(" "); rs_fmt_bool(O, &rs_spec_display, kept2); W("\n");
		rs_dealloc(r, 50, align);
		z = rs_alloc_zeroed(333, align);
		for (i = 0; i < 333; i++) zero &= z[i] == 0;
		W("zeroed "); rs_fmt_bool(O, &rs_spec_display, zero);
		W(" aligned "); rs_fmt_bool(O, &rs_spec_display, (uintptr_t)z % align == 0); W("\n");
		rs_dealloc(z, 333, align);
	}
	rs_string_sink_init(&ss, &s);
	rs_fmt_str(&ss.base, &R3000, "x", 1); rs_write(&ss.base, "|", 1);
	rs_fmt_i32(&ss.base, &rs_spec_display, 12345);
	rs_fmt_u32(O, &rs_spec_display, s.len); W(" ");
	rs_fmt_str(O, &rs_spec_display, s.ptr + 2990, s.len - 2990); W("\n");
	rs_string_sink_init(&ts, &t);
	for (i = 0; i < 2000; i++) {
		rs_fmt_u32(&ts.base, &rs_spec_display, i);
		rs_write(&ts.base, ",", 1);
	}
	rs_fmt_u32(O, &rs_spec_display, t.len); W(" ");
	rs_fmt_str(O, &rs_spec_display, t.ptr + t.len - 10, 10); W("\n");
	return 0;
}
