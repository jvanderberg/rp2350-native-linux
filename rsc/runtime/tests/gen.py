#!/usr/bin/env python3
"""gen.py: write the generated test pairs into cases/:

  fmt_matrix.rs / fmt_matrix.c   every (type, value, spec) below, formatted
  casts.rs / casts.c             float-to-int `as` for every value and type

Each .c calls the runtime the way rsc's generated code will: a static
rs_spec per format spec, rs_write for the literal pieces. Run it after
changing the tables, then tests/gen-expected.sh.
"""
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))
CASES = os.path.join(HERE, "cases")

# ---- format specs: parse Rust's mini-language into an rs_spec initializer

def parse_spec(spec):
    """'*^+#010.3x' -> (fill, width, prec, flags, align, type)"""
    s = spec
    fill, align = ord(' '), 0
    aligns = {'<': 1, '>': 2, '^': 3}
    if len(s) >= 2 and s[1] in aligns:
        fill, align, s = ord(s[0]), aligns[s[1]], s[2:]
    elif s and s[0] in aligns:
        align, s = aligns[s[0]], s[1:]
    flags = 0
    if s.startswith('+'):
        flags |= 0x01; s = s[1:]
    elif s.startswith('-'):
        flags |= 0x02; s = s[1:]
    if s.startswith('#'):
        flags |= 0x04; s = s[1:]
    if s.startswith('0') and not s.startswith('0?') and s != '0':
        flags |= 0x08; s = s[1:]
    elif s == '0':
        flags |= 0x08; s = ''
    width = prec = 0
    w = ''
    while s and s[0].isdigit():
        w += s[0]; s = s[1:]
    if w:
        width = int(w); flags |= 0x40
    if s.startswith('.'):
        s = s[1:]
        p = ''
        while s and s[0].isdigit():
            p += s[0]; s = s[1:]
        prec = int(p); flags |= 0x80
    typ = 0
    if s in ('x?', 'X?'):
        flags |= 0x10 if s == 'x?' else 0x20
        typ = ord('?')
    elif s:
        assert s in ('?', 'x', 'X', 'o', 'b', 'e', 'E'), spec
        typ = ord(s)
    return fill, width, prec, flags, align, typ


def c_str(b):
    """bytes -> a C string literal (escaped, with its length)"""
    out = '"'
    for ch in b:
        if 0x20 <= ch < 0x7f and ch not in (0x22, 0x5c, 0x3f):
            out += chr(ch)
        else:
            out += '\\%03o' % ch
    return out + '"', len(b)


def rs_str(s):
    """a Rust string literal"""
    out = '"'
    for ch in s:
        o = ord(ch)
        if ch in '"\\':
            out += '\\' + ch
        elif 0x20 <= o < 0x7f:
            out += ch
        else:
            out += '\\u{%x}' % o
    return out + '"'


def rs_char(c):
    o = ord(c)
    if c in "'\\":
        return "'\\" + c + "'"
    if 0x20 <= o < 0x7f:
        return "'" + c + "'"
    return "'\\u{%x}'" % o


def f64bits(x):
    return struct.unpack('<Q', struct.pack('<d', x))[0]


def f32bits(x):
    return struct.unpack('<I', struct.pack('<f', x))[0]


INT_TYPES = {
    # name: (bits, signed, C entry)
    'u8': (8, False, 'u32'), 'i8': (8, True, 'i8'),
    'u16': (16, False, 'u32'), 'i16': (16, True, 'i16'),
    'u32': (32, False, 'u32'), 'i32': (32, True, 'i32'),
    'u64': (64, False, 'u64'), 'i64': (64, True, 'i64'),
}

INT_VALUES = [0, 1, -1, 7, 42, 95, 100, 255, 999, 1295, 1500, 12345, 12501,
              -1200, 'min', 'max', 1000000, 99999, 25]

INT_SPECS = ['', '?', '5', '<5', '^7', '>6', '*^9', '+', '05', '+08', '-5',
             'x', 'X', '#x', '#X', '#010x', '+x', 'o', '#o', 'b', '#b', '#12b',
             'e', 'E', '.0e', '.1e', '.2e', '.5e', '12.2e', '+e', '010.1e', '<9e',
             'x?', 'X?', '#x?', '#X?', '5?', '.3', 'é<6', '^8', '#?', '08?']

# floats as values Python can name; bit patterns go into both files
F_SPECIAL = ['nan', 'inf', '-inf']
FLOAT_VALUES = [0.0, -0.0, 1.0, -1.0, 1.5, 0.1, 0.2, 0.3, 1 / 3, 2 / 3, 100.0,
                1e7, 123456.789, 1e15, 9999999999999998.0, 1e16, 1e17, 1e21,
                1e-4, 9.9e-5, 1e-5, 1e-7, 0.5, 2.5, 0.125, 0.25, 0.375, 1.0005,
                5e-324, 2.2250738585072014e-308, 1.7976931348623157e308, 1e300,
                -123.456, 3.0e10, 6.02214076e23, 299792458.0] + F_SPECIAL

FLOAT_SPECS = ['', '?', '.0', '.1', '.2', '.3', '.10', '.20', 'e', 'E', '.2e',
               '.0e', '.4E', '10', '<10', '^10', '010', '+', '+010', '+.2',
               '*>12.3', '08.2', '10?', '+?', '010?', '.1?', '+e', '012e',
               '-010.3', '#?', '^12?']

STR_VALUES = ['', 'a', 'hello', 'héllo', 'tab\there', 'q"\'\\',
              '\u0000\u007f́ ​\U0001f600 ', 'line\nbreak\r',
              '\u0007\u001b[0m', '́start']

STR_SPECS = ['', '?', '5', '<5', '>5', '^5', '*^6', '.2', '8.3', '^8.1',
             'é>7', '10?', '.2?', '05', '+', '#?', '.0']

CHAR_VALUES = ['a', 'é', '\n', '\'', '"', '́', '\U0001f600', '\u0000',
               '\\', '\t', '\u007f', ' ', '​', '\U000e0001', ' ']

CHAR_SPECS = ['', '?', '5', '<5', '>5', '^5', '*^6', '.0', '10?', '#?']

BOOL_SPECS = ['', '?', '6', '^7', '<6?', '.2', '>8']


def int_value(t, v):
    bits, signed, _ = INT_TYPES[t]
    lo = -(1 << (bits - 1)) if signed else 0
    hi = (1 << (bits - 1)) - 1 if signed else (1 << bits) - 1
    if v == 'min':
        v = lo
    elif v == 'max':
        v = hi
    if v < lo or v > hi:
        return None
    return v


def write_pair(name, rs_lines, c_lines, rs_pre='', c_pre=''):
    with open(os.path.join(CASES, name + '.rs'), 'w') as f:
        f.write('// Generated by tests/gen.py; do not edit.\n')
        f.write('#![allow(overflowing_literals, unused)]\n')
        f.write(rs_pre)
        f.write('fn main() {\n')
        f.writelines('    ' + l + '\n' for l in rs_lines)
        f.write('}\n')
    with open(os.path.join(CASES, name + '.c'), 'w') as f:
        f.write('/* Generated by tests/gen.py; do not edit. */\n')
        f.write('#include <string.h>\n#include "rsrt.h"\n')
        f.write('#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)\n')
        f.write('static double f64b(uint64_t b) { double x; memcpy(&x, &b, 8); return x; }\n')
        f.write('static float f32b(uint32_t b) { float x; memcpy(&x, &b, 4); return x; }\n')
        f.write(c_pre)
        f.write('int rs_user_main(void)\n{\n')
        f.writelines('\t' + l + '\n' for l in c_lines)
        f.write('\treturn 0;\n}\n')


def gen_fmt():
    rs, c, specs = [], [], {}

    def spec_ref(sp):
        if sp not in specs:
            specs[sp] = 'S%d' % len(specs)
        return '&' + specs[sp]

    def case(label, sp, rs_val, c_call):
        lab = '%s {:%s}' % (label, sp)
        rlab = lab.replace('{', '{{').replace('}', '}}')
        rs.append('println!(%s, %s);' % (rs_str(rlab + ' [{:' + sp + '}]'), rs_val))
        lit, _ = c_str((lab + ' [').encode())
        c.append('W(%s); %s; W("]\\n");' % (lit, c_call))

    for t in INT_TYPES:
        for v in INT_VALUES:
            v = int_value(t, v)
            if v is None:
                continue
            for sp in INT_SPECS:
                entry = INT_TYPES[t][2]
                if INT_TYPES[t][0] == 64:
                    cv = '(%s)%dll' % ('int64_t' if INT_TYPES[t][1] else 'uint64_t', v) \
                        if v != -(1 << 63) else '(int64_t)0x8000000000000000ull'
                    if not INT_TYPES[t][1]:
                        cv = '%dull' % v
                else:
                    cv = '%d' % v if v != -(1 << 31) else '(int32_t)0x80000000u'
                case('%s %d' % (t, v), sp, '%d%s' % (v, t) if v >= 0 else '(%d%s)' % (v, t),
                     'rs_fmt_%s(&rs_stdout, %s, %s)' % (entry, spec_ref(sp), cv))

    def fbits(v, f32):
        if v == 'nan':
            return 0x7fc00000 if f32 else 0x7ff8000000000000
        if v == 'inf':
            return 0x7f800000 if f32 else 0x7ff0000000000000
        if v == '-inf':
            return 0xff800000 if f32 else 0xfff0000000000000
        return f32bits(v) if f32 else f64bits(v)

    for f32 in (False, True):
        t = 'f32' if f32 else 'f64'
        seen = set()
        for v in FLOAT_VALUES:
            try:
                b = fbits(v, f32)
            except OverflowError:
                continue    # too large for f32
            if b in seen or (f32 and v not in F_SPECIAL and b & 0x7fffffff == 0 and v != 0):
                continue    # the same f32 twice, or underflowed to 0
            seen.add(b)
            for sp in FLOAT_SPECS:
                rv = '%s::from_bits(0x%x)' % (t, b)
                cv = '%s(0x%xu%s)' % ('f32b' if f32 else 'f64b', b, '' if f32 else 'll')
                case('%s %s' % (t, ('%08x' if f32 else '%016x') % b), sp, rv,
                     'rs_fmt_%s(&rs_stdout, %s, %s)' % (t, spec_ref(sp), cv))

    for v in STR_VALUES:
        lit, n = c_str(v.encode())
        for sp in STR_SPECS:
            case('str %d' % STR_VALUES.index(v), sp, rs_str(v),
                 'rs_fmt_str(&rs_stdout, %s, %s, %d)' % (spec_ref(sp), lit, n))

    for v in CHAR_VALUES:
        for sp in CHAR_SPECS:
            case('char %x' % ord(v), sp, rs_char(v),
                 'rs_fmt_char(&rs_stdout, %s, 0x%x)' % (spec_ref(sp), ord(v)))

    for v in (True, False):
        for sp in BOOL_SPECS:
            case('bool', sp, 'true' if v else 'false',
                 'rs_fmt_bool(&rs_stdout, %s, %d)' % (spec_ref(sp), v))

    pre = ''.join('static const rs_spec %s = { %d, %d, %d, 0x%02x, %d, %d, 0 };\n'
                  % ((name,) + parse_spec(sp)) for sp, name in specs.items())
    write_pair('fmt_matrix', rs, c, c_pre=pre)


CAST_VALUES = [float('nan'), float('inf'), float('-inf'), 0.0, -0.0, 0.5, -0.5,
               0.999, -0.999, 1.0, -1.0, 1.5, -1.5, 127.9, 128.0, -128.0, -128.9,
               -129.0, 255.9, 256.0, 32767.5, 32768.0, -32768.9, -32769.0,
               65535.9, 65536.0, 2147483647.0, 2147483647.5, 2147483648.0,
               -2147483648.0, -2147483648.9, -2147483649.0, 4294967295.0,
               4294967295.5, 4294967296.0, 9007199254740993.0,
               9223372036854775807.0, 9223372036854774784.0, -9223372036854775808.0,
               -9223372036854777856.0, 18446744073709549568.0,
               18446744073709551616.0, 1e30, -1e30, 5e-324, -5e-324, 1e-40,
               3.4028234663852886e38, 1.7976931348623157e308, 123456789.987,
               -987654321.123, 16777217.0, 0.1]

CAST_TYPES = ['i8', 'i16', 'i32', 'i64', 'u8', 'u16', 'u32', 'u64']


def gen_casts():
    rs, c = [], []
    for f32 in (False, True):
        t = 'f32' if f32 else 'f64'
        seen = set()
        for v in CAST_VALUES:
            if f32:
                try:
                    b = f32bits(v)
                except OverflowError:
                    b = 0x7f800000 if v > 0 else 0xff800000
            else:
                b = f64bits(v)
            if b in seen:
                continue
            seen.add(b)
            rv = '%s::from_bits(0x%x)' % (t, b)
            cv = '%s(0x%xu%s)' % ('f32b' if f32 else 'f64b', b, '' if f32 else 'll')
            parts_rs = ' '.join('{}' for _ in CAST_TYPES)
            args = ', '.join('x as %s' % ty for ty in CAST_TYPES)
            rs.append('{ let x = %s; println!("%s %s => %s", %s); }'
                      % (rv, t, '%x' % b, parts_rs, args))
            line = ['W("%s %x => ");' % (t, b)]
            for i, ty in enumerate(CAST_TYPES):
                fn = 'rs_%s_to_%s(%s)' % (t, ty, cv)
                if ty in ('i64',):
                    line.append('rs_fmt_i64(&rs_stdout, &rs_spec_display, %s);' % fn)
                elif ty == 'u64':
                    line.append('rs_fmt_u64(&rs_stdout, &rs_spec_display, %s);' % fn)
                elif ty.startswith('i'):
                    line.append('rs_fmt_i32(&rs_stdout, &rs_spec_display, %s);' % fn)
                else:
                    line.append('rs_fmt_u32(&rs_stdout, &rs_spec_display, %s);' % fn)
                line.append('W(" ");' if i + 1 < len(CAST_TYPES) else 'W("\\n");')
            c.append(' '.join(line))
    write_pair('casts', rs, c)


if __name__ == '__main__':
    os.makedirs(CASES, exist_ok=True)
    gen_fmt()
    gen_casts()
