/* bench.c: microseconds per formatting call (under qemu-arm, the board
 * is 10-17x slower: docs/rust-compiler-plan.md, spike 5). Not a test. */
#include <string.h>
#include <time.h>
#include "rsrt.h"
static double f64b(uint64_t b) { double x; memcpy(&x, &b, 8); return x; }
int rs_user_main(void)
{
	rs_string s = { (char *)1, 0, 0 };
	rs_string_sink k;
	uint64_t st = 0x9E3779B97F4A7C15ull;
	struct timespec a, b;
	int i, n = 20000;
	double ms;
	rs_string_sink_init(&k, &s);
	clock_gettime(CLOCK_MONOTONIC, &a);
	for (i = 0; i < n; i++) {
		st ^= st >> 12; st ^= st << 25; st ^= st >> 27;
		s.len = 0;
		rs_fmt_f64(&k.base, &rs_spec_debug, f64b(st * 0x2545F4914F6CDD1Dull));
	}
	clock_gettime(CLOCK_MONOTONIC, &b);
	ms = (b.tv_sec - a.tv_sec) * 1e3 + (b.tv_nsec - a.tv_nsec) / 1e6;
	rs_write(&rs_stdout, "random f64 {:?}: us/call ", 25);
	rs_fmt_f64(&rs_stdout, &rs_spec_display, ms * 1000 / n); rs_write(&rs_stdout, "\n", 1);
	clock_gettime(CLOCK_MONOTONIC, &a);
	for (i = 0; i < n; i++) {
		s.len = 0;
		rs_fmt_f64(&k.base, &rs_spec_display, i * 0.37);
	}
	clock_gettime(CLOCK_MONOTONIC, &b);
	ms = (b.tv_sec - a.tv_sec) * 1e3 + (b.tv_nsec - a.tv_nsec) / 1e6;
	rs_write(&rs_stdout, "i*0.37 {}: us/call ", 19);
	rs_fmt_f64(&rs_stdout, &rs_spec_display, ms * 1000 / n); rs_write(&rs_stdout, "\n", 1);
	clock_gettime(CLOCK_MONOTONIC, &a);
	for (i = 0; i < n; i++) {
		s.len = 0;
		rs_fmt_i32(&k.base, &rs_spec_display, i * 37);
	}
	clock_gettime(CLOCK_MONOTONIC, &b);
	ms = (b.tv_sec - a.tv_sec) * 1e3 + (b.tv_nsec - a.tv_nsec) / 1e6;
	rs_write(&rs_stdout, "i32 {}: us/call ", 16);
	rs_fmt_f64(&rs_stdout, &rs_spec_display, ms * 1000 / n); rs_write(&rs_stdout, "\n", 1);
	return 0;
}
