/* alloc.c: rs_alloc and friends over musl malloc. */
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "rsrt_impl.h"

/* musl's malloc returns 16-byte aligned blocks; rsc's contract promises 8 */
#define MALLOC_ALIGN 8

void *rs_alloc(size_t size, size_t align)
{
	void *p;
	if (size == 0)
		return (void *)align;
	if (align <= MALLOC_ALIGN)
		p = malloc(size);
	else if (posix_memalign(&p, align, size))
		p = 0;
	if (!p)
		rs_oom(size, align);
	return p;
}

void *rs_alloc_zeroed(size_t size, size_t align)
{
	void *p;
	if (size == 0)
		return (void *)align;
	if (align <= MALLOC_ALIGN) {
		p = calloc(1, size);
		if (!p)
			rs_oom(size, align);
		return p;
	}
	p = rs_alloc(size, align);
	memset(p, 0, size);
	return p;
}

void rs_dealloc(void *p, size_t size, size_t align)
{
	(void)align;
	if (size)
		free(p);
}

void *rs_realloc(void *p, size_t old_size, size_t align, size_t new_size)
{
	void *q;
	if (old_size == 0)
		return rs_alloc(new_size, align);
	if (new_size == 0) {
		free(p);
		return (void *)align;
	}
	if (align <= MALLOC_ALIGN) {
		q = realloc(p, new_size);
		if (!q)
			rs_oom(new_size, align);
		return q;
	}
	q = rs_alloc(new_size, align);
	memcpy(q, p, old_size < new_size ? old_size : new_size);
	free(p);
	return q;
}

void rs_oom(size_t size, size_t align)
{
	char b[24], *e = b + sizeof b, *d = rs__dec64(e, size);
	(void)align;
	rs__puts(&rs_stderr, "memory allocation of ");
	rs_write(&rs_stderr, d, (size_t)(e - d));
	rs__puts(&rs_stderr, " bytes failed\n"
		"note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n");
	abort();
}
