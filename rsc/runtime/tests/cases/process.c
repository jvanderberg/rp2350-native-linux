/* process.rs, with the entry wrapper rsc emits for `fn main() -> Result`. */
#include <string.h>
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)
#define EW(s) rs_write(&rs_stderr, s, sizeof s - 1)
#define S(s) s, sizeof s - 1

typedef struct { int32_t code; } Bad;

static int bad_debug(const void *self, rs_formatter *f)
{
	rs_dbg d;
	rs_formatter *g;
	rs_dbg_struct_begin(&d, f, S("Bad"));
	g = rs_dbg_field(&d, S("code")); rs_fmt_i32(g->out, g->spec, ((const Bad *)self)->code);
	return rs_dbg_end(&d);
}

static void repeat(char c, size_t n)
{
	rs_string s = { (char *)1, 0, 0 };
	size_t i;
	for (i = 0; i < n; i++)
		rs_string_push(&s, &c, 1);
	rs_fmt_str(&rs_stdout, &rs_spec_display, s.ptr, s.len);
	rs_dealloc(s.ptr, s.cap, 1);
}

/* the program's fn main() -> Result<(), Bad>, returning 1 for Err */
static int user_main(Bad *err)
{
	uint64_t a = rs_arg(1);
	const char *m = (const char *)(uintptr_t)(uint32_t)a;
	size_t n = (size_t)(a >> 32);
	uint32_t i;
#define IS(s) (n == sizeof s - 1 && !memcmp(m, s, n))
	if (IS("args")) {
		for (i = 1; i < rs_args_len(); i++) {
			uint64_t b = rs_arg(i);
			rs_fmt_u32(&rs_stdout, &rs_spec_display, i); W(" [");
			rs_fmt_str(&rs_stdout, &rs_spec_display, (const char *)(uintptr_t)(uint32_t)b, (size_t)(b >> 32));
			W("] "); rs_fmt_u32(&rs_stdout, &rs_spec_display, (uint32_t)(b >> 32)); W("\n");
		}
	} else if (IS("exit")) {
		W("line\n"); W("partial"); rs_exit(3);
	} else if (IS("exit0")) {
		W("partial"); rs_exit(0);
	} else if (IS("err")) {
		W("line\n"); W("partial"); err->code = 7; return 1;
	} else if (IS("ok")) {
		W("no newline at exit");
	} else if (IS("pipe")) {
		for (;;)
			W("yyyy\n");
	} else if (IS("order")) {
		W("a"); EW("E1 "); W("b\n"); EW("E2 ");
		W("c\nd"); EW("E3 ");
		repeat('x', 1500); EW("E4 ");
		W("tail"); EW("E5 ");
		repeat('y', 1022); EW("E6 ");
		W("zz"); EW("E7 ");
		rs_stdout_flush(); EW("E8 ");
		W("one\ntwo\nthree"); EW("E9 ");
		W("end"); EW("E10\n");
	}
	return 0;
}

int rs_user_main(void)
{
	Bad e;
	if (user_main(&e))
		rs_main_err(&e, bad_debug);
	return 0;
}
