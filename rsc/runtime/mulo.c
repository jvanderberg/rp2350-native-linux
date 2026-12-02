/* mulo.c: whether a 64-bit multiply overflows (checked `*` on u64 and
 * i64). The code generator computes the wrapping product itself (umull and
 * two mla); this answers only the overflow. Integer code, no libgcc. */
#include "rsrt_impl.h"

uint32_t rs_mulo_u64(uint64_t a, uint64_t b)
{
	uint32_t ah = a >> 32, al = a, bh = b >> 32, bl = b;
	if (ah && bh)
		return 1;
	/* one of the cross terms is zero, and the other must fit in 32 bits */
	uint64_t c = (uint64_t)ah * bl + (uint64_t)al * bh;
	if (c >> 32)
		return 1;
	return (((uint64_t)al * bl >> 32) + c) >> 32 != 0;
}

uint32_t rs_mulo_i64(int64_t a, int64_t b)
{
	uint64_t ua = a < 0 ? -(uint64_t)a : (uint64_t)a;
	uint64_t ub = b < 0 ? -(uint64_t)b : (uint64_t)b;
	if (rs_mulo_u64(ua, ub))
		return 1;
	/* |a| * |b| < 2^64: it fits below 2^63, or at 2^63 when negative */
	uint32_t ah = ua >> 32, al = ua, bh = ub >> 32, bl = ub;
	uint64_t p = (uint64_t)al * bl + ((uint64_t)(ah * bl + al * bh) << 32);
	if ((a < 0) != (b < 0))
		return p > (uint64_t)1 << 63;
	return p >> 63;
}
