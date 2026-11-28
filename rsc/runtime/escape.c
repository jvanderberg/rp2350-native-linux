/* escape.c: which chars `{:?}` prints as \u{...}, from rustc's own answer
 * (escape_table.h, made by gen/escape_table.rs). */
#include "rsrt_impl.h"
#include "escape_table.h"

int rs__needs_unicode_escape(uint32_t c)
{
	const unsigned char *p = rs_escape_runs, *end = p + sizeof rs_escape_runs;
	uint32_t at = 0, run;
	int escaped = 0, sh;
	if (c < 0x80)
		return c < 0x20 || c == 0x7f;
	while (p < end) {
		run = 0;
		sh = 0;
		do
			run |= (uint32_t)(*p & 0x7f) << sh, sh += 7;
		while (*p++ & 0x80);
		at += run;
		if (c < at)
			return escaped;
		escaped = !escaped;
	}
	return 1;
}
