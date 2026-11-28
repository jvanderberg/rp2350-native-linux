/* escape_all.rs: formats into Strings through rs_string_sink. */
#include <string.h>
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)

static void fnv(uint32_t *h, const rs_string *s)
{
	size_t i;
	for (i = 0; i < s->len; i++) {
		*h ^= (unsigned char)s->ptr[i];
		*h *= 16777619u;
	}
}

static const rs_spec X8 = { '0', 8, 0, RS_F_WIDTH | RS_F_ZERO, 0, 'x', 0 };

int rs_user_main(void)
{
	uint32_t plane, c;
	for (plane = 0; plane < 17; plane++) {
		uint32_t hc = 2166136261u, hs = 2166136261u, esc = 0;
		rs_string block = { (char *)1, 0, 0 }, s = { (char *)1, 0, 0 };
		rs_string_sink bk, sk;
		rs_string_sink_init(&bk, &block);
		rs_string_sink_init(&sk, &s);
		for (c = plane * 0x10000; c < (plane + 1) * 0x10000; c++) {
			if (c < 0xd800 || c > 0xdfff) {
				s.len = 0;
				rs_fmt_char(&sk.base, &rs_spec_debug, c);
				if (s.len >= 3 && memmem(s.ptr, s.len, "\\u{", 3))
					esc++;
				fnv(&hc, &s);
				rs_fmt_char(&bk.base, &rs_spec_display, c);
			}
			if (c % 64 == 63) {
				s.len = 0;
				rs_fmt_str(&sk.base, &rs_spec_debug, block.ptr, block.len);
				fnv(&hs, &s);
				block.len = 0;
			}
		}
		rs_dealloc(block.ptr, block.cap, 1);
		rs_dealloc(s.ptr, s.cap, 1);
		W("plane "); rs_fmt_u32(&rs_stdout, &rs_spec_display, plane);
		W(" char "); rs_fmt_u32(&rs_stdout, &X8, hc);
		W(" str "); rs_fmt_u32(&rs_stdout, &X8, hs);
		W(" escaped "); rs_fmt_u32(&rs_stdout, &rs_spec_display, esc); W("\n");
	}
	return 0;
}
