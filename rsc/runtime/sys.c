/* sys.c: stdin, files, stderr and errno text for std's io, fs and env
 * (contract 3.5.1). Each result is >= 0 for success or -errno; EINTR is
 * retried. Its own object: only programs that do I/O link it. */
#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "rsrt_impl.h"

int32_t rs_read(int32_t fd, uint8_t *p, size_t n)
{
	ssize_t k;
	do
		k = read(fd, p, n);
	while (k < 0 && errno == EINTR);
	return k < 0 ? -errno : (int32_t)k;
}

int32_t rs_write_fd(int32_t fd, const uint8_t *p, size_t n)
{
	int e = rs__write_fd(fd, (const char *)p, n);
	return e ? -e : (int32_t)n;
}

/* path (no NUL, any length) as a C string: in buf when it fits, else on
 * the heap (freed by the caller when it isn't buf) */
static char *cpath(const uint8_t *path, size_t len, char *buf, size_t cap)
{
	char *s = len < cap ? buf : rs_alloc(len + 1, 1);
	memcpy(s, path, len);
	s[len] = 0;
	return s;
}

/* mode 0x100 | OpenOptions' bits (read 1, write 2, append 4, truncate 8,
 * create 16, create_new 32) as open(2) flags, or -1 for a combination
 * std rejects (EINVAL): std's unix fs.rs, get_access_mode and
 * get_creation_mode */
static int open_flags(uint32_t b)
{
	int rd = b & 1, wr = b & 2, ap = b & 4, tr = b & 8, cr = b & 16, cn = b & 32, f;
	if (ap)
		f = (rd ? O_RDWR : O_WRONLY) | O_APPEND;
	else if (wr)
		f = rd ? O_RDWR : O_WRONLY;
	else if (rd)
		f = O_RDONLY;
	else
		return -1;
	if (!wr && !ap ? tr || cr || cn : ap && tr && !cn)
		return -1;
	if (cn)
		return f | O_CREAT | O_EXCL;
	return f | (cr ? O_CREAT : 0) | (tr ? O_TRUNC : 0);
}

int32_t rs_open(const uint8_t *path, size_t len, uint32_t mode)
{
	static const int flags[3] = { O_RDONLY, O_WRONLY | O_CREAT | O_TRUNC, O_WRONLY | O_CREAT | O_APPEND };
	char buf[256], *s;
	int fd, f = mode < 3 ? flags[mode] : (mode & ~0x3fu) == 0x100 ? open_flags(mode) : -1;
	if (f < 0)
		return -EINVAL;
	s = cpath(path, len, buf, sizeof buf);
	do
		fd = open(s, f | O_CLOEXEC, 0666);
	while (fd < 0 && errno == EINTR);
	if (fd < 0)
		fd = -errno;
	if (s != buf)
		rs_dealloc(s, len + 1, 1);
	return fd;
}

/* Linux frees the fd even when close fails with EINTR: not retried (a
 * retry could close another thread's new fd), and counted as success. */
int32_t rs_close(int32_t fd)
{
	if (close(fd) < 0 && errno != EINTR)
		return -errno;
	return 0;
}

int32_t rs_unlink(const uint8_t *path, size_t len)
{
	char buf[256], *s = cpath(path, len, buf, sizeof buf);
	int r;
	do
		r = unlink(s);
	while (r < 0 && errno == EINTR);
	r = r < 0 ? -errno : 0;
	if (s != buf)
		rs_dealloc(s, len + 1, 1);
	return r;
}

/* ---- stdin: std's BufReader<StdinRaw> (fill_buf, consume) ---- */

#define IN_CAP 4096
static uint8_t in_buf[IN_CAP];
static size_t in_pos, in_end;

const uint8_t *rs_stdin_fill(size_t *len)
{
	if (in_pos == in_end) {
		int32_t k = rs_read(0, in_buf, IN_CAP);
		in_pos = in_end = 0;
		if (k == -EBADF) /* stdin closed: EOF, as std's StdinRaw */
			k = 0;
		if (k < 0) {
			*len = (size_t)-k;
			return NULL;
		}
		in_end = (size_t)k;
	}
	*len = in_end - in_pos;
	return in_buf + in_pos;
}

void rs_stdin_consume(size_t n)
{
	size_t have = in_end - in_pos;
	in_pos += n < have ? n : have;
}

/* stderr is unbuffered; EBADF (closed) counts as success, as in std */
int32_t rs_stderr_write(const uint8_t *p, size_t n)
{
	int e = rs__write_fd(2, (const char *)p, n);
	return e && e != EBADF ? -e : (int32_t)n;
}

const uint8_t *rs_strerror(int32_t code, size_t *len)
{
	const char *s = strerror(code);
	*len = strlen(s);
	return (const uint8_t *)s;
}
