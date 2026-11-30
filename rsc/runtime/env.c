/* env.c: std::env::var and var_os (contract 3.5.1). Its own object: only
 * programs that read the environment link getenv. */
#include <stdlib.h>
#include <string.h>
#include "rsrt_impl.h"

intptr_t rs_getenv(const uint8_t *name, size_t len, const uint8_t **out)
{
	char buf[256], *s;
	const char *v;
	/* a NUL can't be in a C name; musl finds none with '=' or empty */
	if (memchr(name, 0, len))
		return -1;
	s = len < sizeof buf ? buf : rs_alloc(len + 1, 1);
	memcpy(s, name, len);
	s[len] = 0;
	v = getenv(s);
	if (s != buf)
		rs_dealloc(s, len + 1, 1);
	if (!v)
		return -1;
	*out = (const uint8_t *)v;
	return (intptr_t)strlen(v);
}
