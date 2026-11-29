/* cg_io.rs through the runtime's I/O functions (contract 3.5.1), as std's
 * io, fs and env will call them. */
#include <string.h>
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)
#define S(s) (const uint8_t *)s, sizeof s - 1

static void num(uint32_t v)
{
	rs_fmt_u32(&rs_stdout, &rs_spec_display, v);
}

/* io::Error's Display of an OS error: "TEXT (os error N)" */
static void os_err(int32_t code)
{
	size_t n;
	const uint8_t *m = rs_strerror(code, &n);
	rs_write(&rs_stdout, (const char *)m, n);
	W(" (os error "); num((uint32_t)code); W(")");
}

/* `PREFIX: {}` of a Result<usize, io::Error> from the runtime */
static void res(const char *prefix, int32_t r)
{
	rs_write(&rs_stdout, prefix, strlen(prefix));
	W(": ");
	if (r < 0)
		os_err(-r);
	else
		num((uint32_t)r);
	W("\n");
}

static void must(int32_t r)
{
	if (r < 0) {
		W("unexpected: "); os_err(-r); W("\n");
		rs_exit(1);
	}
}

/* BufRead::read_line over rs_stdin_fill and rs_stdin_consume: the bytes
 * read (0 at EOF) */
static size_t read_line(rs_string *s)
{
	size_t total = 0, n, i;
	for (;;) {
		const uint8_t *p = rs_stdin_fill(&n);
		if (!p) {
			W("read error\n");
			rs_exit(1);
		}
		if (n == 0)
			return total;
		for (i = 0; i < n && p[i] != '\n'; i++)
			;
		if (i < n) {
			rs_string_push(s, (const char *)p, i + 1);
			rs_stdin_consume(i + 1);
			return total + i + 1;
		}
		rs_string_push(s, (const char *)p, n);
		rs_stdin_consume(n);
		total += n;
	}
}

/* fs::read_to_string, through rs_open and rs_read */
static void read_file(const uint8_t *path, size_t len, rs_string *s)
{
	uint8_t b[16];
	int32_t fd = rs_open(path, len, 0), k;
	must(fd);
	while ((k = rs_read(fd, b, sizeof b)) > 0)
		rs_string_push(s, (const char *)b, (size_t)k);
	must(k);
	must(rs_close(fd));
}

static void write_file(uint32_t mode, const uint8_t *p, size_t n)
{
	int32_t fd = rs_open(S("t.txt"), mode);
	must(fd);
	must(rs_write_fd(fd, p, n));
	must(rs_close(fd));
}

int rs_user_main(void)
{
	size_t an;
	const char *a = (const char *)rs_arg(1, &an);
	rs_string s = { (char *)1, 0, 0 };
#define IS(x) (an == sizeof x - 1 && !memcmp(a, x, an))
	if (IS("lines")) {
		uint32_t n = 0;
		size_t k;
		for (;;) {
			s.len = 0;
			if (!(k = read_line(&s)))
				break;
			n++;
			num(n); W(" "); num((uint32_t)k); W(": ");
			if (k > 40) {
				rs_write(&rs_stdout, s.ptr, 10); W("...\n");
			} else {
				rs_write(&rs_stdout, s.ptr, s.len);
			}
		}
		W("lines: "); num(n); W("\n");
	} else if (IS("bytes")) {
		size_t total = 0, n, k, i;
		uint32_t sum = 0;
		for (;;) {
			const uint8_t *p = rs_stdin_fill(&n);
			if (!p || n == 0)
				break;
			k = n < 100 ? n : 100;
			for (i = 0; i < k; i++)
				sum += p[i];
			total += k;
			rs_stdin_consume(k);
		}
		W("bytes: "); num((uint32_t)total); W(" sum: "); num(sum); W("\n");
	} else if (IS("files")) {
		uint8_t long_path[606], b[4];
		size_t i;
		write_file(1, S("one\n"));
		write_file(2, S("two\n"));
		read_file(S("t.txt"), &s);
		rs_write(&rs_stdout, s.ptr, s.len);
		write_file(1, S("three\n"));
		s.len = 0;
		read_file(S("t.txt"), &s);
		rs_fmt_str(&rs_stdout, &rs_spec_debug, s.ptr, s.len); W("\n");
		for (i = 0; i < 600; i += 2)
			memcpy(long_path + i, "./", 2);
		memcpy(long_path + 600, "t.txt", 5);
		s.len = 0;
		read_file(long_path, 605, &s);
		W("long: "); rs_fmt_str(&rs_stdout, &rs_spec_debug, s.ptr, s.len); W("\n");
		must(rs_unlink(S("t.txt")));
		res("open", rs_open(S("t.txt"), 0));
		W("unlink: "); os_err(-rs_unlink(S("t.txt"))); W("\n");
		res("read", rs_read(99, b, sizeof b));
		res("write", rs_write_fd(99, S("x")));
	} else if (IS("order")) {
		W("a");
		must(rs_stdout_write(S("b\nc")));
		rs_write(&rs_stderr, "E1 ", 3);
		must(rs_stderr_write(S("E2 ")));
		W("d\n");
		must(rs_stdout_write(S("e")));
		must(rs_stdout_try_flush());
		rs_write(&rs_stderr, "E3\n", 3);
		must(rs_stdout_write(S("f\n")));
		W("g");
	} else if (IS("errors")) {
		static const int32_t codes[] = { 1, 2, 9, 13, 17, 21, 22 };
		size_t i;
		for (i = 0; i < sizeof codes / sizeof codes[0]; i++) {
			os_err(codes[i]); W("\n");
		}
	}
	if (s.cap)
		rs_dealloc(s.ptr, s.cap, 1);
	return 0;
}
