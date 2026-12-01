/* env.c: std::env::var, var_os, set_var and remove_var (contract 3.5.1).
 * Its own object: only programs that use the environment link getenv. */
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include "rsrt_impl.h"

/* s (len bytes) as a C string: in buf when it fits, else on the heap */
static char *cstr(const uint8_t *s, size_t len, char *buf, size_t cap)
{
	char *c = len < cap ? buf : rs_alloc(len + 1, 1);
	memcpy(c, s, len);
	c[len] = 0;
	return c;
}

static void cfree(char *c, size_t len, char *buf)
{
	if (c != buf)
		rs_dealloc(c, len + 1, 1);
}

intptr_t rs_getenv(const uint8_t *name, size_t len, const uint8_t **out)
{
	char buf[256], *s;
	const char *v;
	/* a NUL can't be in a C name; musl finds none with '=' or empty */
	if (memchr(name, 0, len))
		return -1;
	s = cstr(name, len, buf, sizeof buf);
	v = getenv(s);
	cfree(s, len, buf);
	if (!v)
		return -1;
	*out = (const uint8_t *)v;
	return (intptr_t)strlen(v);
}

/* a key that is empty or holds '=' or a NUL, or a value with a NUL: EINVAL
 * (std panics on these before calling) */
int32_t rs_setenv(const uint8_t *k, size_t klen, const uint8_t *v, size_t vlen)
{
	char kb[128], vb[128], *ks, *vs;
	int r;
	if (!klen || memchr(k, '=', klen) || memchr(k, 0, klen) || memchr(v, 0, vlen))
		return -EINVAL;
	ks = cstr(k, klen, kb, sizeof kb);
	vs = cstr(v, vlen, vb, sizeof vb);
	r = setenv(ks, vs, 1) < 0 ? -errno : 0;
	cfree(vs, vlen, vb);
	cfree(ks, klen, kb);
	return r;
}

int32_t rs_unsetenv(const uint8_t *k, size_t klen)
{
	char kb[128], *ks;
	int r;
	if (!klen || memchr(k, '=', klen) || memchr(k, 0, klen))
		return -EINVAL;
	ks = cstr(k, klen, kb, sizeof kb);
	r = unsetenv(ks) < 0 ? -errno : 0;
	cfree(ks, klen, kb);
	return r;
}
