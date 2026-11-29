/* io.c: stdout (line-buffered), stderr (unbuffered), the String sink. */
#include <errno.h>
#include <string.h>
#include <unistd.h>
#include "rsrt_impl.h"

int rs__write_fd(int fd, const char *p, size_t n)
{
	while (n) {
		ssize_t k = write(fd, p, n);
		if (k < 0) {
			if (errno == EINTR)
				continue;
			return errno;
		}
		if (k == 0)
			return EIO; /* Rust's WriteZero; any error will do */
		p += k;
		n -= (size_t)k;
	}
	return 0;
}

/* Decimal digits of v, ending at end. No 64-bit division: while v needs
 * more than 32 bits, divide by 10^4 in 16-bit chunks. In io.c so that the
 * panic and stdout paths don't pull in all of fmt.o. */
char *rs__dec64(char *end, uint64_t v)
{
	uint32_t lo, r, q, c, i;
	while (v >> 32) {
		uint32_t part[4] = { (uint32_t)(v >> 48), (uint32_t)(v >> 32) & 0xffff,
			(uint32_t)v >> 16, (uint32_t)v & 0xffff };
		r = 0;
		for (i = 0; i < 4; i++) {
			c = r << 16 | part[i];
			q = c / 10000;
			r = c - q * 10000;
			part[i] = q;
		}
		v = (uint64_t)(part[0] << 16 | part[1]) << 32 | (part[2] << 16 | part[3]);
		for (i = 0; i < 4; i++) {
			*--end = (char)('0' + r % 10);
			r /= 10;
		}
	}
	lo = (uint32_t)v;
	do {
		*--end = (char)('0' + lo % 10);
		lo /= 10;
	} while (lo);
	return end;
}

int rs_write(rs_sink *w, const char *p, size_t n)
{
	return w->write(w, p, n);
}

void rs__puts(rs_sink *w, const char *s)
{
	w->write(w, s, strlen(s));
}

void rs__put_u32(rs_sink *w, uint32_t v)
{
	char b[12], *e = b + sizeof b, *d = rs__dec64(e, v);
	w->write(w, d, (size_t)(e - d));
}

/* ---- stderr ---- */

static int stderr_write(rs_sink *self, const char *p, size_t n)
{
	(void)self;
	rs__write_fd(2, p, n);
	return 0;
}

rs_sink rs_stderr = { stderr_write };

/* ---- stdout: Rust's LineWriter(StdoutRaw), capacity 1024 ---- */

#define OUT_CAP 1024
static char out_buf[OUT_CAP];
static size_t out_len;

static const rs_loc stdio_loc = { "library/std/src/io/stdio.rs", 27, 1166, 9 };

static const char *err_text(int e)
{
	switch (e) {
	case EPIPE: return "Broken pipe";
	case EIO: return "I/O error";
	case ENOSPC: return "No space left on device";
	case EAGAIN: return "Resource temporarily unavailable";
	default: return "Unknown error";
	}
}

/* print! fails: panic as std's print_to does. The buffer is dropped first,
 * so the panic's own flush doesn't fail again. */
RS_NORETURN static void stdout_failed(int e)
{
	rs_sink *w;
	out_len = 0;
	w = rs_panic_begin(&stdio_loc);
	rs__puts(w, "failed printing to stdout: ");
	rs__puts(w, err_text(e));
	rs__puts(w, " (os error ");
	rs__put_u32(w, (uint32_t)e);
	rs__puts(w, ")");
	rs_panic_end();
}

/* StdoutRaw: EBADF (stdout closed) counts as success, as in std. */
static int raw_out(const char *p, size_t n)
{
	int e = rs__write_fd(1, p, n);
	return e == EBADF ? 0 : e;
}

static int flush_buf(void)
{
	int e = 0;
	if (out_len) {
		e = raw_out(out_buf, out_len);
		out_len = 0;
	}
	return e;
}

/* BufWriter::write_all */
static int buf_write(const char *p, size_t n)
{
	int e;
	if (n > OUT_CAP - out_len && (e = flush_buf()))
		return e;
	if (n >= OUT_CAP)
		return raw_out(p, n);
	memcpy(out_buf + out_len, p, n);
	out_len += n;
	return 0;
}

/* LineWriterShim::write_all: 0 or the errno */
static int line_write(const char *p, size_t n)
{
	size_t i = n;
	int e;
	while (i && p[i - 1] != '\n')
		i--;
	if (i == 0) {
		/* no newline: flush a completed line first, then buffer */
		if (out_len && out_buf[out_len - 1] == '\n' && (e = flush_buf()))
			return e;
		return buf_write(p, n);
	}
	if (out_len == 0) {
		e = raw_out(p, i);
	} else {
		e = buf_write(p, i);
		if (!e)
			e = flush_buf();
	}
	if (!e)
		e = buf_write(p + i, n - i);
	return e;
}

/* print!: a failure panics */
static int stdout_write(rs_sink *self, const char *p, size_t n)
{
	int e = line_write(p, n);
	(void)self;
	if (e)
		stdout_failed(e);
	return 0;
}

/* io::Stdout's write_all and flush: the same buffer, errors returned */
int32_t rs_stdout_write(const uint8_t *p, size_t n)
{
	int e = line_write((const char *)p, n);
	return e ? -e : (int32_t)n;
}

int32_t rs_stdout_try_flush(void)
{
	return -flush_buf();
}

rs_sink rs_stdout = { stdout_write };

void rs_stdout_flush(void)
{
	int e = flush_buf();
	if (e)
		stdout_failed(e);
}

void rs__stdout_flush_quiet(void)
{
	flush_buf();
}

/* ---- String ---- */

void rs_string_reserve(rs_string *s, size_t extra)
{
	size_t need = s->len + extra, cap;
	if (need < s->len)
		rs_oom((size_t)-1, 1);
	if (need <= s->cap)
		return;
	cap = s->cap * 2;
	if (cap < need)
		cap = need;
	if (cap < 8)
		cap = 8;
	s->ptr = rs_realloc(s->ptr, s->cap, 1, cap);
	s->cap = cap;
}

void rs_string_push(rs_string *s, const char *p, size_t n)
{
	rs_string_reserve(s, n);
	memcpy(s->ptr + s->len, p, n);
	s->len += n;
}

static int string_write(rs_sink *self, const char *p, size_t n)
{
	rs_string_push(((rs_string_sink *)self)->s, p, n);
	return 0;
}

void rs_string_sink_init(rs_string_sink *k, rs_string *s)
{
	k->base.write = string_write;
	k->s = s;
}
