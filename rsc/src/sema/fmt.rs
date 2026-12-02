//! Format strings (`println!` and friends), split at compile time into
//! literal pieces and argument specs, as `format_args!` does.

use alloc::vec::Vec;

/// Which argument a `{}` or a `$` count refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgRef {
    /// The next positional argument.
    Next,
    Index(u32),
    /// `{name}`: the bytes of the name, as a range of the format string.
    Name(u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    None,
    Is(u32),
    /// From a `usize` argument (`{:w$}`, `{:1$}`, `{:.*}`).
    Arg(ArgRef),
}

/// One spec, `{arg:fill align sign # 0 width .prec type}`, as rsrt.h's
/// `rs_spec` has it (flags RS_F_*, align RS_ALIGN_*).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub fill: u32,
    pub align: u8,
    pub flags: u8,
    pub width: Count,
    pub prec: Count,
    /// 0 (Display), b'?', b'x', b'X', b'o', b'b', b'e', b'E'
    pub ty: u8,
}

pub const F_PLUS: u8 = 0x01;
pub const F_MINUS: u8 = 0x02;
pub const F_ALT: u8 = 0x04;
pub const F_ZERO: u8 = 0x08;
pub const F_DBG_LHEX: u8 = 0x10;
pub const F_DBG_UHEX: u8 = 0x20;
pub const F_WIDTH: u8 = 0x40;
pub const F_PREC: u8 = 0x80;

impl Spec {
    pub const DISPLAY: Spec = Spec { fill: b' ' as u32, align: 0, flags: 0, width: Count::None, prec: Count::None, ty: 0 };

    /// Whether this is plain `{}` or `{:?}` (the runtime's shared specs).
    pub fn is_plain(&self) -> bool {
        self.fill == b' ' as u32
            && self.align == 0
            && self.flags == 0
            && self.width == Count::None
            && self.prec == Count::None
            && (self.ty == 0 || self.ty == b'?')
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Lit(Vec<u8>),
    Arg(ArgRef, Spec),
}

/// Splits `s` (the decoded string) into pieces. Err: a message.
pub fn parse(s: &[u8]) -> Result<Vec<Piece>, &'static str> {
    let mut out = Vec::new();
    let mut lit = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c == b'{' {
            if s.get(i + 1) == Some(&b'{') {
                lit.push(b'{');
                i += 2;
                continue;
            }
            if !lit.is_empty() {
                out.push(Piece::Lit(core::mem::take(&mut lit)));
            }
            i += 1;
            let (arg, spec, n) = parse_arg(s, i)?;
            out.push(Piece::Arg(arg, spec));
            i = n;
        } else if c == b'}' {
            if s.get(i + 1) == Some(&b'}') {
                lit.push(b'}');
                i += 2;
                continue;
            }
            return Err("invalid format string: unmatched `}` found");
        } else {
            lit.push(c);
            i += 1;
        }
    }
    if !lit.is_empty() {
        out.push(Piece::Lit(lit));
    }
    Ok(out)
}

fn is_ident_start(c: u8) -> bool {
    c == b'_' || c.is_ascii_alphabetic() || c >= 0x80
}

fn is_ident(c: u8) -> bool {
    is_ident_start(c) || c.is_ascii_digit()
}

fn skip_ws(s: &[u8], mut i: usize) -> usize {
    while i < s.len() && matches!(s[i], b' ' | b'\t' | b'\n' | b'\r') {
        i += 1;
    }
    i
}

/// An argument reference at `s[i]`: digits, a name or nothing.
fn arg_ref(s: &[u8], i: usize) -> (Option<ArgRef>, usize) {
    if i < s.len() && s[i].is_ascii_digit() {
        let mut j = i;
        let mut v: u32 = 0;
        while j < s.len() && s[j].is_ascii_digit() {
            v = v.saturating_mul(10).saturating_add((s[j] - b'0') as u32);
            j += 1;
        }
        return (Some(ArgRef::Index(v)), j);
    }
    if i < s.len() && is_ident_start(s[i]) {
        let mut j = i;
        while j < s.len() && is_ident(s[j]) {
            j += 1;
        }
        return (Some(ArgRef::Name(i as u32, j as u32)), j);
    }
    (None, i)
}

/// After `{`: the argument, the spec and the index after `}`.
fn parse_arg(s: &[u8], i: usize) -> Result<(ArgRef, Spec, usize), &'static str> {
    let mut i = skip_ws(s, i);
    let (a, j) = arg_ref(s, i);
    let arg = a.unwrap_or(ArgRef::Next);
    i = skip_ws(s, j);
    let mut spec = Spec::DISPLAY;
    if i < s.len() && s[i] == b':' {
        i += 1;
        // fill and align: a char followed by an align char
        let ch_len = utf8_len(s.get(i).copied().unwrap_or(0));
        if i + ch_len < s.len() && align_of(s[i + ch_len]).is_some() && s[i] != b'}' {
            spec.fill = decode_char(&s[i..i + ch_len]);
            spec.align = align_of(s[i + ch_len]).unwrap_or(0);
            i += ch_len + 1;
        } else if i < s.len() && align_of(s[i]).is_some() {
            spec.align = align_of(s[i]).unwrap_or(0);
            i += 1;
        }
        if i < s.len() && s[i] == b'+' {
            spec.flags |= F_PLUS;
            i += 1;
        } else if i < s.len() && s[i] == b'-' {
            spec.flags |= F_MINUS;
            i += 1;
        }
        if i < s.len() && s[i] == b'#' {
            spec.flags |= F_ALT;
            i += 1;
        }
        if i < s.len() && s[i] == b'0' && !(s.get(i + 1) == Some(&b'$')) {
            spec.flags |= F_ZERO;
            i += 1;
        }
        // width: digits, or arg$
        let (w, j) = arg_ref(s, i);
        if let Some(w) = w {
            if s.get(j) == Some(&b'$') {
                spec.width = Count::Arg(w);
                spec.flags |= F_WIDTH;
                i = j + 1;
            } else if let ArgRef::Index(v) = w {
                spec.width = Count::Is(v);
                spec.flags |= F_WIDTH;
                i = j;
            }
            // a name without `$` is the type (`x`, `e`): leave it
        }
        if i < s.len() && s[i] == b'.' {
            i += 1;
            if s.get(i) == Some(&b'*') {
                spec.prec = Count::Arg(ArgRef::Next);
                i += 1;
            } else {
                let (p, j) = arg_ref(s, i);
                match p {
                    Some(p) if s.get(j) == Some(&b'$') => {
                        spec.prec = Count::Arg(p);
                        i = j + 1;
                    }
                    Some(ArgRef::Index(v)) => {
                        spec.prec = Count::Is(v);
                        i = j;
                    }
                    _ => return Err("invalid format string: expected a precision"),
                }
            }
            spec.flags |= F_PREC;
        }
        // type
        if i < s.len() && s[i] != b'}' {
            match s[i] {
                b'?' => {
                    spec.ty = b'?';
                    i += 1;
                }
                b'x' | b'X' if s.get(i + 1) == Some(&b'?') => {
                    spec.ty = b'?';
                    spec.flags |= if s[i] == b'x' { F_DBG_LHEX } else { F_DBG_UHEX };
                    i += 2;
                }
                b'x' | b'X' | b'o' | b'b' | b'e' | b'E' => {
                    spec.ty = s[i];
                    i += 1;
                }
                _ => return Err("invalid format string: unknown format trait"),
            }
        }
        i = skip_ws(s, i);
    }
    if i < s.len() && s[i] == b'}' {
        Ok((arg, spec, i + 1))
    } else {
        Err("invalid format string: expected `}`")
    }
}

fn align_of(c: u8) -> Option<u8> {
    match c {
        b'<' => Some(1),
        b'>' => Some(2),
        b'^' => Some(3),
        _ => None,
    }
}

fn utf8_len(b: u8) -> usize {
    if b < 0x80 {
        1
    } else if b >> 5 == 0b110 {
        2
    } else if b >> 4 == 0b1110 {
        3
    } else {
        4
    }
}

fn decode_char(s: &[u8]) -> u32 {
    match core::str::from_utf8(s) {
        Ok(t) => t.chars().next().map(|c| c as u32).unwrap_or(b' ' as u32),
        Err(_) => b' ' as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces() {
        let p = parse(b"a {} b {:?} {{}} {x:>4} {0:#x} {:.*} {:w$.2e}").unwrap();
        assert_eq!(p[0], Piece::Lit(b"a ".to_vec()));
        assert_eq!(p[1], Piece::Arg(ArgRef::Next, Spec::DISPLAY));
        let Piece::Arg(_, s) = p[3] else { panic!() };
        assert_eq!(s.ty, b'?');
        assert_eq!(p[4], Piece::Lit(b" {} ".to_vec()));
        let Piece::Arg(a, s) = p[5] else { panic!() };
        assert_eq!((a, s.align, s.width), (ArgRef::Name(18, 19), 2, Count::Is(4)));
        let Piece::Arg(a, s) = p[7] else { panic!() };
        assert_eq!((a, s.flags, s.ty), (ArgRef::Index(0), F_ALT, b'x'));
        let Piece::Arg(_, s) = p[9] else { panic!() };
        assert_eq!(s.prec, Count::Arg(ArgRef::Next));
        let Piece::Arg(_, s) = p[11] else { panic!() };
        assert_eq!((s.width, s.prec, s.ty), (Count::Arg(ArgRef::Name(39, 40)), Count::Is(2), b'e'));
        let p = parse(b"{:*^9} {:08.3} {:+}").unwrap();
        let Piece::Arg(_, s) = p[0] else { panic!() };
        assert_eq!((s.fill, s.align, s.width), (b'*' as u32, 3, Count::Is(9)));
        let Piece::Arg(_, s) = p[2] else { panic!() };
        assert_eq!((s.flags & F_ZERO, s.width, s.prec), (F_ZERO, Count::Is(8), Count::Is(3)));
        assert!(parse(b"}").is_err());
        assert!(parse(b"{").is_err());
        assert!(parse(b"{:q}").is_err());
    }
}
