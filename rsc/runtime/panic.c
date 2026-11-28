/* panic.c: the panic header and end, in rustc 1.97's layout, and the
 * panics nearly every program can reach (bounds, overflow, unwrap). The
 * rest are in panic_ext.c, so a small program doesn't carry them. */
#include <stdlib.h>
#include <unistd.h>
#include "rsrt_impl.h"

static int panicking;

rs_sink *rs_panic_begin(const rs_loc *loc)
{
	rs_sink *w = &rs_stderr;
	if (panicking++) {
		rs__puts(w, "\nthread 'main' panicked while processing panic. aborting.\n");
		abort();
	}
	rs__puts(w, "\nthread 'main' (");
	rs__put_u32(w, (uint32_t)getpid());
	rs__puts(w, ") panicked at ");
	rs_write(w, loc->file, loc->file_len);
	rs__puts(w, ":");
	rs__put_u32(w, loc->line);
	rs__puts(w, ":");
	rs__put_u32(w, loc->col);
	rs__puts(w, ":\n");
	return w;
}

void rs_panic_end(void)
{
	rs__puts(&rs_stderr, "\nnote: run with `RUST_BACKTRACE=1` environment variable"
		" to display a backtrace\n");
	rs__stdout_flush_quiet();
	_exit(101);
}

void rs_panic_str(const char *p, size_t n, const rs_loc *loc)
{
	rs_write(rs_panic_begin(loc), p, n);
	rs_panic_end();
}

void rs_panic_bounds(size_t index, size_t len, const rs_loc *loc)
{
	rs_sink *w = rs_panic_begin(loc);
	rs__puts(w, "index out of bounds: the len is ");
	rs__put_u32(w, len);
	rs__puts(w, " but the index is ");
	rs__put_u32(w, index);
	rs_panic_end();
}

static const char *const overflow_msg[] = {
	"attempt to add with overflow",
	"attempt to subtract with overflow",
	"attempt to multiply with overflow",
	"attempt to negate with overflow",
	"attempt to shift left with overflow",
	"attempt to shift right with overflow",
	"attempt to divide with overflow",
	"attempt to calculate the remainder with overflow",
	"attempt to divide by zero",
	"attempt to calculate the remainder with a divisor of zero",
};

void rs_panic_overflow(uint32_t kind, const rs_loc *loc)
{
	rs_sink *w = rs_panic_begin(loc);
	rs__puts(w, kind < sizeof overflow_msg / sizeof *overflow_msg ?
		overflow_msg[kind] : "arithmetic overflow");
	rs_panic_end();
}

void rs_panic_unwrap_none(const rs_loc *loc)
{
	rs__puts(rs_panic_begin(loc), "called `Option::unwrap()` on a `None` value");
	rs_panic_end();
}

