/* panic_ext.c: the panics with Debug values, slices, str slices and
 * asserts, and main's Err. Apart from panic.c, since these pull in fmt.o
 * (and its escape table), which a program that never formats lacks. */
#include "rsrt_impl.h"

void rs__put_debug(rs_sink *w, const void *v, rs_fmt_fn dbg)
{
	rs_formatter f;
	f.out = w;
	f.spec = &rs_spec_debug;
	dbg(v, &f);
}

void rs_panic_unwrap_err(const void *err, rs_fmt_fn dbg, const rs_loc *loc)
{
	rs_sink *w = rs_panic_begin(loc);
	rs__puts(w, "called `Result::unwrap()` on an `Err` value: ");
	rs__put_debug(w, err, dbg);
	rs_panic_end();
}

void rs_panic_unwrap_err_ok(const void *ok, rs_fmt_fn dbg, const rs_loc *loc)
{
	rs_sink *w = rs_panic_begin(loc);
	rs__puts(w, "called `Result::unwrap_err()` on an `Ok` value: ");
	rs__put_debug(w, ok, dbg);
	rs_panic_end();
}

void rs_panic_expect_err(const char *p, size_t n, const void *err,
	rs_fmt_fn dbg, const rs_loc *loc)
{
	rs_sink *w = rs_panic_begin(loc);
	rs_write(w, p, n);
	rs__puts(w, ": ");
	rs__put_debug(w, err, dbg);
	rs_panic_end();
}

static RS_NORETURN void two(const rs_loc *loc, const char *a, size_t x,
	const char *b, size_t y)
{
	rs_sink *w = rs_panic_begin(loc);
	rs__puts(w, a);
	rs__put_u32(w, x);
	rs__puts(w, b);
	rs__put_u32(w, y);
	rs_panic_end();
}

void rs_panic_slice_order(size_t start, size_t end, const rs_loc *loc)
{
	two(loc, "slice index starts at ", start, " but ends at ", end);
}

void rs_panic_slice_end(size_t end, size_t len, const rs_loc *loc)
{
	two(loc, "range end index ", end, " out of range for slice of length ", len);
}

void rs_panic_slice_start(size_t start, size_t len, const rs_loc *loc)
{
	two(loc, "range start index ", start, " out of range for slice of length ", len);
}

static int boundary(const char *s, size_t n, size_t i)
{
	return i == 0 || i >= n || ((unsigned char)s[i] & 0xc0) != 0x80;
}

/* "start byte index 2 is not a char boundary; it is inside 'é' (bytes 1..3
 * of string)", for the char around byte i */
static RS_NORETURN void not_boundary(const char *what, const char *s, size_t n,
	size_t i, const rs_loc *loc)
{
	rs_sink *w = rs_panic_begin(loc);
	size_t a = i, b = i + 1, k;
	uint32_t c;
	unsigned char l;
	while (a > 0 && ((unsigned char)s[a] & 0xc0) == 0x80)
		a--;
	while (b < n && ((unsigned char)s[b] & 0xc0) == 0x80)
		b++;
	l = (unsigned char)s[a];
	c = l < 0xe0 ? l & 0x1f : l < 0xf0 ? l & 0x0f : l & 0x07;
	for (k = a + 1; k < b; k++)
		c = c << 6 | ((unsigned char)s[k] & 0x3f);
	rs__puts(w, what);
	rs__puts(w, " byte index ");
	rs__put_u32(w, i);
	rs__puts(w, " is not a char boundary; it is inside ");
	rs_fmt_char(w, &rs_spec_debug, c);
	rs__puts(w, " (bytes ");
	rs__put_u32(w, a);
	rs__puts(w, "..");
	rs__put_u32(w, b);
	rs__puts(w, " of string)");
	rs_panic_end();
}

void rs_panic_str_slice(const char *s, size_t n, size_t begin, size_t end,
	const rs_loc *loc)
{
	if (begin > n)
		two(loc, "start byte index ", begin, " is out of bounds for string of length ", n);
	if (end > n)
		two(loc, "end byte index ", end, " is out of bounds for string of length ", n);
	if (begin > end)
		two(loc, "byte range starts at ", begin, " but ends at ", end);
	if (!boundary(s, n, begin))
		not_boundary("start", s, n, begin, loc);
	not_boundary("end", s, n, end, loc);
}

static void assert_lr(rs_sink *w, const void *l, rs_fmt_fn lf, const void *r, rs_fmt_fn rf)
{
	rs__puts(w, "\n  left: ");
	rs__put_debug(w, l, lf);
	rs__puts(w, "\n right: ");
	rs__put_debug(w, r, rf);
}

void rs_panic_assert(uint32_t op, const void *l, rs_fmt_fn lf,
	const void *r, rs_fmt_fn rf, const rs_loc *loc)
{
	rs_sink *w = rs_panic_begin(loc);
	rs__puts(w, op ? "assertion `left != right` failed" : "assertion `left == right` failed");
	assert_lr(w, l, lf, r, rf);
	rs_panic_end();
}

void rs_panic_assert_end(const void *l, rs_fmt_fn lf, const void *r, rs_fmt_fn rf)
{
	assert_lr(&rs_stderr, l, lf, r, rf);
	rs_panic_end();
}

void rs_main_err(const void *err, rs_fmt_fn dbg)
{
	rs_formatter f;
	f.out = &rs_stderr;
	f.spec = &rs_spec_debug;
	rs__puts(&rs_stderr, "Error: ");
	dbg(err, &f);
	rs__puts(&rs_stderr, "\n");
	rs_exit(1);
}
