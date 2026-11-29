//! Literal values, read from a literal's source text. The lexer has
//! checked every literal, so these only fail on integer overflow.

use alloc::vec::Vec;

use super::ast::Suffix;

/// The text of the suffix of an integer or float literal.
pub fn suffix_len(s: Suffix) -> usize {
    match s {
        Suffix::None => 0,
        Suffix::U8 | Suffix::I8 => 2,
        Suffix::U16 | Suffix::U32 | Suffix::U64 | Suffix::I16 | Suffix::I32 | Suffix::I64 | Suffix::F32 | Suffix::F64 => 3,
        Suffix::U128 | Suffix::I128 => 4,
        Suffix::Usize | Suffix::Isize => 5,
    }
}

/// The value of an integer literal (`0x1F_u8`, `1_000`, `0b101`). None if
/// it doesn't fit in a u128.
pub fn int_value(text: &[u8]) -> Option<u128> {
    let (base, digits) = match text {
        [b'0', b'x', rest @ ..] => (16u32, rest),
        [b'0', b'o', rest @ ..] => (8, rest),
        [b'0', b'b', rest @ ..] => (2, rest),
        _ => (10, text),
    };
    let mut v: u128 = 0;
    for &c in digits {
        if c == b'_' {
            continue;
        }
        let d = match (c as char).to_digit(base) {
            Some(d) => d,
            None => break, // the suffix
        };
        v = v.checked_mul(base as u128)?.checked_add(d as u128)?;
    }
    Some(v)
}

/// The value of a float literal (`1.5e3`, `2.`, `1f32`), as an f64.
pub fn float_value(text: &[u8], suffix: Suffix) -> f64 {
    f64::from_bits(float_bits(text, suffix, false))
}

/// The value of a float literal as an f32, rounded once (an f32 rounded
/// from the f64 can differ, for a literal very near an f32 halfway point).
pub fn float_value_f32(text: &[u8], suffix: Suffix) -> f32 {
    f32::from_bits(float_bits(text, suffix, true) as u32)
}

/// The bits of a float literal's value, 0 if malformed. This is the one
/// place a float literal is parsed: core's parser (`s.parse::<f64>()`)
/// agrees bit for bit (syntax::flt's tests) and could stand in here, at
/// about 12 KiB more of the board's text.
fn float_bits(text: &[u8], suffix: Suffix, single: bool) -> u64 {
    let body = &text[..text.len() - suffix_len(suffix)];
    let mut buf: Vec<u8> = Vec::with_capacity(body.len());
    for &c in body {
        if c != b'_' {
            buf.push(c);
        }
    }
    super::flt::parse(&buf, single).unwrap_or(0)
}

fn hex(c: u8) -> u32 {
    (c as char).to_digit(16).unwrap_or(0)
}

/// Decodes one escape at `s[i]` (the `\`); returns the code point (or
/// byte) and the index after it. A line continuation returns None and
/// skips the whitespace after the newline.
fn escape(s: &[u8], i: usize) -> (Option<u32>, usize) {
    let c = s[i + 1];
    match c {
        b'n' => (Some(10), i + 2),
        b'r' => (Some(13), i + 2),
        b't' => (Some(9), i + 2),
        b'\\' => (Some(92), i + 2),
        b'0' => (Some(0), i + 2),
        b'\'' => (Some(39), i + 2),
        b'"' => (Some(34), i + 2),
        b'x' => (Some(hex(s[i + 2]) * 16 + hex(s[i + 3])), i + 4),
        b'u' => {
            let mut j = i + 3;
            let mut v = 0u32;
            while s[j] != b'}' {
                if s[j] != b'_' {
                    v = v * 16 + hex(s[j]);
                }
                j += 1;
            }
            (Some(v), j + 1)
        }
        _ => {
            // `\` newline: skip the newline and the whitespace after it
            let mut j = i + 1;
            while j < s.len() && matches!(s[j], b' ' | b'\t' | b'\n' | b'\r') {
                j += 1;
            }
            (None, j)
        }
    }
}

fn push_utf8(out: &mut Vec<u8>, cp: u32) {
    let mut b = [0u8; 4];
    let ch = char::from_u32(cp).unwrap_or('\u{fffd}');
    out.extend_from_slice(ch.encode_utf8(&mut b).as_bytes());
}

/// The value of a char literal (`'a'`, `'\n'`, `'\u{1F600}'`) or of a byte
/// literal (`b'a'`).
pub fn char_value(text: &[u8]) -> u32 {
    let s = if text[0] == b'b' { &text[1..] } else { text };
    let body = &s[1..];
    if body[0] == b'\\' {
        let mut tmp = Vec::with_capacity(body.len() + 1);
        tmp.extend_from_slice(body);
        tmp.push(0);
        return escape(&tmp, 0).0.unwrap_or(0);
    }
    // one UTF-8 character
    let end = body.iter().position(|&c| c == b'\'').unwrap_or(body.len());
    match core::str::from_utf8(&body[..end]) {
        Ok(st) => st.chars().next().map(|c| c as u32).unwrap_or(0),
        Err(_) => 0,
    }
}

/// Appends the bytes of a string literal of any form (`"..."`, `r#"..."#`,
/// `b"..."`, `br"..."`, `c"..."`) to `out`: UTF-8 for strings, raw bytes
/// for byte strings. A C string's terminating NUL is not added.
pub fn str_value(text: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    let mut bytes = false;
    let mut raw = false;
    while text[i] != b'"' && text[i] != b'#' {
        match text[i] {
            b'b' => bytes = true,
            b'r' => raw = true,
            _ => {}
        }
        i += 1;
    }
    if raw {
        let first = text.iter().position(|&c| c == b'"').unwrap_or(0);
        let last = text.iter().rposition(|&c| c == b'"').unwrap_or(0);
        if last > first {
            out.extend_from_slice(&text[first + 1..last]);
        }
        return;
    }
    let last = text.iter().rposition(|&c| c == b'"').unwrap_or(0);
    let s = &text[..last + 1];
    let mut j = i + 1;
    while j < last {
        let c = s[j];
        if c == b'\\' {
            let (v, n) = escape(s, j);
            if let Some(v) = v {
                if bytes || s[j + 1] == b'x' {
                    out.push(v as u8);
                } else {
                    push_utf8(out, v);
                }
            }
            j = n;
        } else if c == b'\r' && j + 1 < last && s[j + 1] == b'\n' {
            // CRLF in a string literal is LF
            j += 1;
        } else {
            out.push(c);
            j += 1;
        }
    }
}
