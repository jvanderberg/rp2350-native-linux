/* mulo.rs: rs_mulo_u64 and rs_mulo_i64 against overflowing_mul's flag,
 * for every pair of edge values and their negations. */
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)
static const uint64_t E[] = {
	0, 1, 2, 3, 0x7fffffff, 0x80000000, 0xffffffff, 0x100000000ull,
	0x100000001ull, 3037000499ull, 3037000500ull, 0xb504f334ull,
	0x5555555555555555ull, 0x7fffffffffffffffull,
};
int rs_user_main(void)
{
	uint32_t n = sizeof E / sizeof E[0];
	for (uint32_t i = 0; i < 2 * n; i++)
		for (uint32_t j = 0; j < 2 * n; j++) {
			uint64_t a = i < n ? E[i] : -E[i - n], b = j < n ? E[j] : -E[j - n];
			rs_fmt_u64(&rs_stdout, &rs_spec_display, a);
			W(" ");
			rs_fmt_u64(&rs_stdout, &rs_spec_display, b);
			W(" ");
			rs_fmt_u32(&rs_stdout, &rs_spec_display, rs_mulo_u64(a, b));
			W(" ");
			rs_fmt_u32(&rs_stdout, &rs_spec_display, rs_mulo_i64((int64_t)a, (int64_t)b));
			W("\n");
		}
	return 0;
}
