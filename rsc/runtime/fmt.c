/* fmt.c: padding, integers, bool, char and str, as core::fmt does them. */
#include <string.h>
#include "rsrt_impl.h"

const rs_spec rs_spec_display = { ' ', 0, 0, 0, RS_ALIGN_UNKNOWN, 0, 0 };
const rs_spec rs_spec_debug = { ' ', 0, 0, 0, RS_ALIGN_UNKNOWN, '?', 0 };

size_t rs__utf8(char *b, uint32_t c)
{
	if (c < 0x80) {
		b[0] = (char)c;
		return 1;
	}
	if (c < 0x800) {
		b[0] = (char)(0xc0 | c >> 6);
		b[1] = (char)(0x80 | (c & 0x3f));
		return 2;
	}
	if (c < 0x10000) {
		b[0] = (char)(0xe0 | c >> 12);
		b[1] = (char)(0x80 | (c >> 6 & 0x3f));
		b[2] = (char)(0x80 | (c & 0x3f));
		return 3;
	}
	b[0] = (char)(0xf0 | c >> 18);
	b[1] = (char)(0x80 | (c >> 12 & 0x3f));
	b[2] = (char)(0x80 | (c >> 6 & 0x3f));
	b[3] = (char)(0x80 | (c & 0x3f));
	return 4;
}

size_t rs__chars(const char *p, size_t n)
{
	size_t k = 0, i;
	for (i = 0; i < n; i++)
		k += ((unsigned char)p[i] & 0xc0) != 0x80;
	return k;
}

int rs__fill(rs_sink *w, uint32_t c, size_t count)
{
	char b[64];
	size_t k = rs__utf8(b, c), per = sizeof b / k, i, m;
	for (i = 1; i < per && i < count; i++)
		memcpy(b + i * k, b, k);
	while (count) {
		m = count < per ? count : per;
		if (w->write(w, b, m * k))
			return 1;
		count -= m;
	}
	return 0;
}

int rs__pre_pad(rs_sink *w, uint32_t fill, int align, int dflt, size_t pad,
	size_t *post)
{
	size_t pre;
	if (align == RS_ALIGN_UNKNOWN)
		align = dflt;
	switch (align) {
	case RS_ALIGN_LEFT: pre = 0; break;
	case RS_ALIGN_CENTER: pre = pad / 2; break;
	default: pre = pad; break;
	}
	*post = pad - pre;
	return rs__fill(w, fill, pre);
}

static int write_prefix(rs_sink *w, const char *sign, const char *prefix)
{
	if (sign && w->write(w, sign, 1))
		return 1;
	if (prefix && w->write(w, prefix, strlen(prefix)))
		return 1;
	return 0;
}

int rs__pad_integral(rs_sink *w, const rs_spec *s, int nonneg,
	const char *prefix, const char *buf, size_t n)
{
	size_t width = n, post;
	const char *sign = 0;
	if (!nonneg) {
		sign = "-";
		width++;
	} else if (s->flags & RS_F_PLUS) {
		sign = "+";
		width++;
	}
	if (s->flags & RS_F_ALT)
		width += strlen(prefix);
	else
		prefix = 0;
	if (!(s->flags & RS_F_WIDTH) || width >= s->width)
		return write_prefix(w, sign, prefix) || w->write(w, buf, n);
	if (s->flags & RS_F_ZERO)
		return write_prefix(w, sign, prefix) ||
			rs__pre_pad(w, '0', RS_ALIGN_RIGHT, RS_ALIGN_RIGHT, s->width - width, &post) ||
			w->write(w, buf, n) || rs__fill(w, '0', post);
	return rs__pre_pad(w, s->fill, s->align, RS_ALIGN_RIGHT, s->width - width, &post) ||
		write_prefix(w, sign, prefix) || w->write(w, buf, n) ||
		rs__fill(w, s->fill, post);
}

int rs__pad_parts(rs_sink *w, const rs_spec *s, const char *sign,
	const char *body, size_t n)
{
	size_t sl = strlen(sign), width, len, post;
	uint32_t fill = s->fill;
	int align = s->align;
	if (!(s->flags & RS_F_WIDTH))
		return w->write(w, sign, sl) || w->write(w, body, n);
	width = s->width;
	if (s->flags & RS_F_ZERO) {
		if (w->write(w, sign, sl))
			return 1;
		width = width > sl ? width - sl : 0;
		sl = 0;
		fill = '0';
		align = RS_ALIGN_RIGHT;
	}
	len = sl + n;
	if (width <= len)
		return w->write(w, sign, sl) || w->write(w, body, n);
	return rs__pre_pad(w, fill, align, RS_ALIGN_RIGHT, width - len, &post) ||
		w->write(w, sign, sl) || w->write(w, body, n) || rs__fill(w, fill, post);
}

/* ---- integers ---- */

/* Rust's exp_u64: LowerExp/UpperExp for integers, on the decimal digits. */
static int int_exp(rs_sink *w, const rs_spec *s, int nonneg, uint64_t v, int upper)
{
	char dig[26], buf[32], eb[12], *d = rs__dec64(dig + sizeof dig, v), *o = buf, *e;
	uint32_t nd = (uint32_t)(dig + sizeof dig - d), exponent = 0, added = 0, sub = 0, i;
	size_t el, total, sl, post = 0, width = 0;
	const char *sign = !nonneg ? "-" : (s->flags & RS_F_PLUS) ? "+" : "";
	uint32_t fill = s->fill;
	int align = s->align;
	while (nd > 1 && d[nd - 1] == '0') {	/* trailing zeros go to the exponent */
		nd--;
		exponent++;
	}
	if (s->flags & RS_F_PREC) {
		uint32_t prec = nd - 1;
		added = s->precision > prec ? s->precision - prec : 0;
		sub = prec > s->precision ? prec - s->precision : 0;
	}
	if (sub) {
		/* drop sub digits, rounding as rustc does: up past 5, and on a tie
		 * when the kept digit is odd or more than one digit was dropped */
		uint32_t keep = nd - sub, rem = (uint32_t)(d[keep] - '0');
		exponent += sub;
		nd = keep;
		if (rem > 5 || (rem == 5 && (((d[keep - 1] - '0') & 1) || sub > 1))) {
			i = keep;
			while (i > 0 && d[i - 1] == '9')
				d[--i] = '0';
			if (i == 0) {
				*--d = '1';	/* 99 -> 10: the same digit count, one more power */
				exponent++;
			} else {
				d[i - 1]++;
			}
		}
	}
	exponent += nd - 1;
	*o++ = d[0];
	if (nd > 1 || added) {
		*o++ = '.';
		memcpy(o, d + 1, nd - 1);
		o += nd - 1;
	}
	e = rs__dec64(eb + sizeof eb, exponent);
	el = (size_t)(eb + sizeof eb - e);
	total = (size_t)(o - buf) + added + 1 + el;
	sl = strlen(sign);
	/* pad_formatted_parts, inline: the added zeros are not in buf */
	if (s->flags & RS_F_WIDTH) {
		width = s->width;
		if (s->flags & RS_F_ZERO) {
			if (w->write(w, sign, sl))
				return 1;
			width = width > sl ? width - sl : 0;
			sl = 0;
			fill = '0';
			align = RS_ALIGN_RIGHT;
		}
	}
	if (width > total + sl &&
	    rs__pre_pad(w, fill, align, RS_ALIGN_RIGHT, width - total - sl, &post))
		return 1;
	return w->write(w, sign, sl) || w->write(w, buf, (size_t)(o - buf)) ||
		rs__fill(w, '0', added) || w->write(w, upper ? "E" : "e", 1) ||
		w->write(w, e, el) || rs__fill(w, fill, post);
}

/* bits: the type's width, for two's complement in x/o/b. */
static int fmt_int(rs_sink *w, const rs_spec *s, uint64_t raw, int is_signed, int bits)
{
	char buf[72], *e = buf + sizeof buf, *p = e;
	int t = s->type, nonneg = 1;
	uint64_t mag = raw;
	const char *prefix = "";
	if (is_signed && (int64_t)raw < 0) {
		nonneg = 0;
		mag = 0 - raw;
	}
	if (t == '?')
		t = (s->flags & RS_F_DBG_LHEX) ? 'x' : (s->flags & RS_F_DBG_UHEX) ? 'X' : 0;
	switch (t) {
	case 'x': case 'X': case 'o': case 'b': {
		int sh = t == 'o' ? 3 : t == 'b' ? 1 : 4;
		uint32_t m = (1u << sh) - 1;
		const char *dg = t == 'X' ? "0123456789ABCDEF" : "0123456789abcdef";
		if (bits < 64)
			raw &= ((uint64_t)1 << bits) - 1;
		do {
			*--p = dg[(uint32_t)raw & m];
			raw >>= sh;
		} while (raw);
		prefix = t == 'o' ? "0o" : t == 'b' ? "0b" : "0x";
		return rs__pad_integral(w, s, 1, prefix, p, (size_t)(e - p));
	}
	case 'e': case 'E':
		return int_exp(w, s, nonneg, mag, t == 'E');
	default:
		p = rs__dec64(e, mag);
		return rs__pad_integral(w, s, nonneg, prefix, p, (size_t)(e - p));
	}
}

int rs_fmt_u32(rs_sink *w, const rs_spec *s, uint32_t v)
{
	return fmt_int(w, s, v, 0, 32);
}

int rs_fmt_i8(rs_sink *w, const rs_spec *s, int32_t v)
{
	return fmt_int(w, s, (uint64_t)(int64_t)v, 1, 8);
}

int rs_fmt_i16(rs_sink *w, const rs_spec *s, int32_t v)
{
	return fmt_int(w, s, (uint64_t)(int64_t)v, 1, 16);
}

int rs_fmt_i32(rs_sink *w, const rs_spec *s, int32_t v)
{
	return fmt_int(w, s, (uint64_t)(int64_t)v, 1, 32);
}

int rs_fmt_u64(rs_sink *w, const rs_spec *s, uint64_t v)
{
	return fmt_int(w, s, v, 0, 64);
}

int rs_fmt_i64(rs_sink *w, const rs_spec *s, int64_t v)
{
	return fmt_int(w, s, (uint64_t)v, 1, 64);
}

/* ---- str, char, bool ---- */

/* Formatter::pad */
static int pad_str(rs_sink *w, const rs_spec *s, const char *p, size_t n)
{
	size_t chars, post;
	if (!(s->flags & (RS_F_WIDTH | RS_F_PREC)))
		return w->write(w, p, n);
	if (s->flags & RS_F_PREC) {
		/* truncate to precision chars */
		size_t i = 0, k = 0;
		while (i < n) {
			if (((unsigned char)p[i] & 0xc0) != 0x80) {
				if (k == s->precision)
					break;
				k++;
			}
			i++;
		}
		n = i;
	}
	if (!(s->flags & RS_F_WIDTH))
		return w->write(w, p, n);
	chars = rs__chars(p, n);
	if (chars >= s->width)
		return w->write(w, p, n);
	return rs__pre_pad(w, s->fill, s->align, RS_ALIGN_LEFT, s->width - chars, &post) ||
		w->write(w, p, n) || rs__fill(w, s->fill, post);
}

int rs_fmt_pad(rs_formatter *f, const char *p, size_t n)
{
	return pad_str(f->out, f->spec, p, n);
}

int rs_fmt_bool(rs_sink *w, const rs_spec *s, uint32_t b)
{
	return b ? pad_str(w, s, "true", 4) : pad_str(w, s, "false", 5);
}

/* Decode one char of valid UTF-8 at p; returns its length. */
static size_t utf8_dec(const unsigned char *p, uint32_t *c)
{
	if (p[0] < 0x80) {
		*c = p[0];
		return 1;
	}
	if (p[0] < 0xe0) {
		*c = (uint32_t)(p[0] & 0x1f) << 6 | (p[1] & 0x3f);
		return 2;
	}
	if (p[0] < 0xf0) {
		*c = (uint32_t)(p[0] & 0x0f) << 12 | (uint32_t)(p[1] & 0x3f) << 6 | (p[2] & 0x3f);
		return 3;
	}
	*c = (uint32_t)(p[0] & 0x07) << 18 | (uint32_t)(p[1] & 0x3f) << 12 |
		(uint32_t)(p[2] & 0x3f) << 6 | (p[3] & 0x3f);
	return 4;
}

/* The escape for c in `{:?}`, or 0 when it prints as itself. quote is
 * the delimiter being escaped ('"' for str, '\'' for char). */
static size_t escape(char *b, uint32_t c, uint32_t quote)
{
	const char *hex = "0123456789abcdef";
	size_t n = 0;
	int sh;
	switch (c) {
	case 0: b[1] = '0'; break;
	case '\t': b[1] = 't'; break;
	case '\r': b[1] = 'r'; break;
	case '\n': b[1] = 'n'; break;
	case '\\': b[1] = '\\'; break;
	default:
		if (c == quote) {
			b[1] = (char)c;
			break;
		}
		if (!rs__needs_unicode_escape(c))
			return 0;
		memcpy(b, "\\u{", 3);
		n = 3;
		for (sh = 20; sh > 0 && !(c >> sh); sh -= 4)
			;
		for (; sh >= 0; sh -= 4)
			b[n++] = hex[c >> sh & 15];
		b[n++] = '}';
		return n;
	}
	b[0] = '\\';
	return 2;
}

static int str_debug(rs_sink *w, const char *p, size_t n)
{
	const char *run = p, *end = p + n;
	char b[12];
	if (w->write(w, "\"", 1))
		return 1;
	while (p < end) {
		uint32_t c;
		size_t k = utf8_dec((const unsigned char *)p, &c), e = escape(b, c, '"');
		if (e) {
			if (w->write(w, run, (size_t)(p - run)) || w->write(w, b, e))
				return 1;
			run = p + k;
		}
		p += k;
	}
	return w->write(w, run, (size_t)(p - run)) || w->write(w, "\"", 1);
}

int rs_fmt_str(rs_sink *w, const rs_spec *s, const char *p, size_t n)
{
	if (s->type == '?')
		return str_debug(w, p, n);
	return pad_str(w, s, p, n);
}

int rs_fmt_str_dbg(rs_formatter *f, const char *p, size_t n)
{
	return str_debug(f->out, p, n);
}

int rs_fmt_char(rs_sink *w, const rs_spec *s, uint32_t c)
{
	char b[12];
	size_t e;
	if (s->type == '?') {
		e = escape(b + 1, c, '\'');
		if (!e)
			e = rs__utf8(b + 1, c);
		b[0] = '\'';
		b[e + 1] = '\'';
		return w->write(w, b, e + 2);
	}
	return rs_fmt_char_pad(w, s, c);
}

int rs_fmt_char_pad(rs_sink *w, const rs_spec *s, uint32_t c)
{
	char b[4];
	return pad_str(w, s, b, rs__utf8(b, c));
}
