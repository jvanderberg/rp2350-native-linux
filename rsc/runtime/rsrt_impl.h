/* rsrt_impl.h: the runtime's internal interfaces. Not for rsc. */
#ifndef RSRT_IMPL_H
#define RSRT_IMPL_H

#include "rsrt.h"

/* Write the whole buffer to fd, retrying EINTR and short writes. Returns 0
 * or the errno. */
int rs__write_fd(int fd, const char *p, size_t n);

/* Write without checking (panic paths). */
void rs__puts(rs_sink *w, const char *s);

/* Write v in decimal (panic paths). */
void rs__put_u32(rs_sink *w, uint32_t v);

/* Format v as {:?} with its Debug fmt function into w. */
void rs__put_debug(rs_sink *w, const void *v, rs_fmt_fn dbg);

/* Encode c as UTF-8 into b (4 bytes); returns the length. */
size_t rs__utf8(char *b, uint32_t c);

/* Number of chars in valid UTF-8. */
size_t rs__chars(const char *p, size_t n);

/* Write count copies of the char c. */
int rs__fill(rs_sink *w, uint32_t c, size_t count);

/*
 * Formatter::padding: from the spec's alignment (or dflt when unknown),
 * write the fill before the value and return how many to write after it
 * in *post. fill is passed in, since pad_integral overrides it.
 */
int rs__pre_pad(rs_sink *w, uint32_t fill, int align, int dflt, size_t pad,
	size_t *post);

/* Formatter::pad_integral. */
int rs__pad_integral(rs_sink *w, const rs_spec *s, int nonneg,
	const char *prefix, const char *buf, size_t n);

/* Formatter::pad_formatted_parts for an all-ASCII number: sign then body. */
int rs__pad_parts(rs_sink *w, const rs_spec *s, const char *sign,
	const char *body, size_t n);

/* Flush stdout, ignoring errors (exit and panic paths). */
void rs__stdout_flush_quiet(void);

/* Does `{:?}` of c print it as \u{...}? (Not counting \0 \t \r \n \\ and
 * the quotes.) */
int rs__needs_unicode_escape(uint32_t c);

/* Format the unsigned value v in decimal at the end of buf (at least 20
 * bytes before end); returns the first digit. */
char *rs__dec64(char *end, uint64_t v);

#endif
