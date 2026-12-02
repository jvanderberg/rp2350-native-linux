/* floats.rs, calling the runtime directly. */
#include <string.h>
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)
#define O &rs_stdout

static double f64b(uint64_t b) { double x; memcpy(&x, &b, 8); return x; }
static float f32b(uint32_t b) { float x; memcpy(&x, &b, 4); return x; }

static uint64_t rng(uint64_t *s)
{
	*s ^= *s >> 12; *s ^= *s << 25; *s ^= *s >> 27;
	return *s * 0x2545F4914F6CDD1Dull;
}

static const rs_spec D = { ' ', 0, 0, 0, 0, '?', 0 }, E = { ' ', 0, 0, 0, 0, 'e', 0 };
static const rs_spec X16 = { '0', 16, 0, RS_F_WIDTH | RS_F_ZERO, 0, 'x', 0 };
static const rs_spec X8 = { '0', 8, 0, RS_F_WIDTH | RS_F_ZERO, 0, 'x', 0 };
static const rs_spec P3 = { ' ', 0, 3, RS_F_PREC, 0, 0, 0 }, E2 = { ' ', 0, 2, RS_F_PREC, 0, 'e', 0 };
static const rs_spec P0 = { ' ', 0, 0, RS_F_PREC, 0, 0, 0 }, P1 = { ' ', 0, 1, RS_F_PREC, 0, 0, 0 };
static const rs_spec P2 = { ' ', 0, 2, RS_F_PREC, 0, 0, 0 }, E0 = { ' ', 0, 0, RS_F_PREC, 0, 'e', 0 };
static const rs_spec E1 = { ' ', 0, 1, RS_F_PREC, 0, 'e', 0 }, E17 = { ' ', 0, 17, RS_F_PREC, 0, 'e', 0 };
static const rs_spec P40 = { ' ', 0, 40, RS_F_PREC, 0, 0, 0 }, P10 = { ' ', 0, 10, RS_F_PREC, 0, 0, 0 };
static const rs_spec E12 = { ' ', 0, 12, RS_F_PREC, 0, 'e', 0 }, P400 = { ' ', 0, 400, RS_F_PREC, 0, 0, 0 };
static const rs_spec *DISP = &rs_spec_display;

int rs_user_main(void)
{
	int k, i;
	uint64_t s = 0x9E3779B97F4A7C15ull;
	static const double ties[] = { 0.5, 1.5, 2.5, 0.125, 0.375, 0.05, 0.15, 0.25, 0.35, 1.005, 2.675, 1e23, 8.5, 9.5, 0.0625 };
	static const float t32[] = { 0.1f, 0.2f, 1.0f / 3.0f, 16777216.0f, 16777217.0f, 3.4028235e38f, 1e-45f, 7e-45f };
	for (k = -1074; k <= 1023; k++) {
		uint64_t b = k < -1022 ? (uint64_t)1 << (k + 1074) : (uint64_t)(k + 1023) << 52;
		double x = f64b(b);
		W("p64 "); rs_fmt_i32(O, DISP, k); W(" "); rs_fmt_f64(O, &D, x);
		W("\n");
	}
	for (k = -149; k <= 127; k++) {
		uint32_t b = k < -126 ? 1u << (k + 149) : (uint32_t)(k + 127) << 23;
		float x = f32b(b);
		W("p32 "); rs_fmt_i32(O, DISP, k); W(" "); rs_fmt_f32(O, &D, x); W(" "); rs_fmt_f32(O, &E, x);
		W(" "); rs_fmt_f32(O, &D, f32b(b - 1)); W(" "); rs_fmt_f32(O, &D, f32b(b + 1)); W("\n");
	}
	for (i = 0; i < 800; i++) {
		uint64_t b = rng(&s), e = b >> 52 & 0x7ff;
		double x = f64b(b);
		W("r64 "); rs_fmt_u64(O, &X16, b); W(" "); rs_fmt_f64(O, &D, x); W(" "); rs_fmt_f64(O, &E, x); W("\n");
		if (e > 1023 - 60 && e < 1023 + 60) {
			W("d64 "); rs_fmt_f64(O, DISP, x); W(" "); rs_fmt_f64(O, &P3, x); W(" "); rs_fmt_f64(O, &E2, x); W("\n");
		}
	}
	for (i = 0; i < 800; i++) {
		uint32_t b = (uint32_t)(rng(&s) >> 32), e = b >> 23 & 0xff;
		float x = f32b(b);
		W("r32 "); rs_fmt_u32(O, &X8, b); W(" "); rs_fmt_f32(O, &D, x); W(" "); rs_fmt_f32(O, &E, x); W("\n");
		if (e > 127 - 40 && e < 127 + 40) {
			W("d32 "); rs_fmt_f32(O, DISP, x); W(" "); rs_fmt_f32(O, &P3, x); W(" "); rs_fmt_f32(O, &E2, x); W("\n");
		}
	}
	for (i = 0; i < (int)(sizeof ties / sizeof *ties); i++) {
		double t = ties[i];
		W("t "); rs_fmt_f64(O, &D, t); W(" "); rs_fmt_f64(O, &P0, t); W(" "); rs_fmt_f64(O, &P1, t);
		W(" "); rs_fmt_f64(O, &P2, t); W(" "); rs_fmt_f64(O, &E0, t); W(" "); rs_fmt_f64(O, &E1, t);
		W(" "); rs_fmt_f64(O, &E17, t); W(" "); rs_fmt_f64(O, &P40, t); W("\n");
	}
	for (i = 0; i < (int)(sizeof t32 / sizeof *t32); i++) {
		float t = t32[i];
		W("t32 "); rs_fmt_f32(O, &D, t); W(" "); rs_fmt_f32(O, DISP, t); W(" "); rs_fmt_f32(O, &P10, t);
		W(" "); rs_fmt_f32(O, &E, t); W(" "); rs_fmt_f32(O, &E12, t); W("\n");
	}
	W("big "); rs_fmt_f64(O, DISP, f64b(0x7fefffffffffffffull)); W(" ");
	rs_fmt_f64(O, DISP, f64b(0x8010000000000000ull)); W("\n");
	W("prec "); rs_fmt_f64(O, &P400, f64b(1)); W("\n");
	return 0;
}
