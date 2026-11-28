/* cast.c: Rust's float-to-int `as`: truncate toward zero, saturate at the
 * target's range, NaN to 0. Integer code on the float's bits only. */
#include <string.h>
#include "rsrt_impl.h"

#define NAN_ 2
#define BIG 1 /* |x| >= 2^64 */

/* trunc(|x|) of sign * 1.mant * 2^(exp) with mbits mantissa bits; the
 * value is (mant | 1 << mbits) << exp >> mbits. */
static int mag(uint64_t mant, int mbits, int exp, uint64_t *out)
{
	if (exp < 0) {
		*out = 0;
		return 0;
	}
	if (exp >= 64)
		return BIG;
	mant |= (uint64_t)1 << mbits;
	*out = exp >= mbits ? mant << (exp - mbits) : mant >> (mbits - exp);
	return 0;
}

static int dec32(float x, int *neg, uint64_t *m)
{
	uint32_t b;
	int e;
	memcpy(&b, &x, 4);
	*neg = b >> 31;
	e = (int)(b >> 23 & 0xff);
	if (e == 0xff)
		return (b & 0x7fffff) ? NAN_ : BIG;
	if (e == 0) {
		*m = 0;	/* zero or subnormal: |x| < 1 */
		return 0;
	}
	return mag(b & 0x7fffff, 23, e - 127, m);
}

static int dec64(double x, int *neg, uint64_t *m)
{
	uint64_t b;
	int e;
	memcpy(&b, &x, 8);
	*neg = (int)(b >> 63);
	e = (int)(b >> 52 & 0x7ff);
	if (e == 0x7ff)
		return (b & 0xfffffffffffffull) ? NAN_ : BIG;
	if (e == 0) {
		*m = 0;
		return 0;
	}
	return mag(b & 0xfffffffffffffull, 52, e - 1023, m);
}

/* clamp to [-2^(bits-1), 2^(bits-1)-1] */
static int64_t sat_s(int k, int neg, uint64_t m, int bits)
{
	uint64_t lim = (uint64_t)1 << (bits - 1);
	if (k == NAN_)
		return 0;
	if (neg)
		return (k == BIG || m >= lim) ? (int64_t)(0 - lim) : -(int64_t)m;
	return (k == BIG || m >= lim) ? (int64_t)(lim - 1) : (int64_t)m;
}

/* clamp to [0, 2^bits-1] */
static uint64_t sat_u(int k, int neg, uint64_t m, int bits)
{
	uint64_t max = bits == 64 ? ~(uint64_t)0 : ((uint64_t)1 << bits) - 1;
	if (k == NAN_ || neg)
		return 0; /* negatives saturate to 0 (and -0.5 truncates to 0) */
	return (k == BIG || m > max) ? max : m;
}

#define CASTS(F, D) \
int32_t rs_##F##_to_i8(F##_t x) { int n; uint64_t m = 0; int k = D(x, &n, &m); return (int32_t)sat_s(k, n, m, 8); } \
int32_t rs_##F##_to_i16(F##_t x) { int n; uint64_t m = 0; int k = D(x, &n, &m); return (int32_t)sat_s(k, n, m, 16); } \
int32_t rs_##F##_to_i32(F##_t x) { int n; uint64_t m = 0; int k = D(x, &n, &m); return (int32_t)sat_s(k, n, m, 32); } \
int64_t rs_##F##_to_i64(F##_t x) { int n; uint64_t m = 0; int k = D(x, &n, &m); return sat_s(k, n, m, 64); } \
uint32_t rs_##F##_to_u8(F##_t x) { int n; uint64_t m = 0; int k = D(x, &n, &m); return (uint32_t)sat_u(k, n, m, 8); } \
uint32_t rs_##F##_to_u16(F##_t x) { int n; uint64_t m = 0; int k = D(x, &n, &m); return (uint32_t)sat_u(k, n, m, 16); } \
uint32_t rs_##F##_to_u32(F##_t x) { int n; uint64_t m = 0; int k = D(x, &n, &m); return (uint32_t)sat_u(k, n, m, 32); } \
uint64_t rs_##F##_to_u64(F##_t x) { int n; uint64_t m = 0; int k = D(x, &n, &m); return sat_u(k, n, m, 64); }

typedef float f32_t;
typedef double f64_t;
CASTS(f32, dec32)
CASTS(f64, dec64)
