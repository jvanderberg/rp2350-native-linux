//! `std::num`: the error of parsing an integer (`str::parse`,
//! `FromStr::from_str`), and FromStr for the integer types, through one
//! digit loop.

use super::cmp::{Ord, Ordering};
use super::fmt;
use super::intrinsics::ptr_read;
use super::option::Option::{self, None, Some};
use super::result::Result::{self, Err, Ok};
use super::str::FromStr;

/// Why an integer didn't parse (rustc's variants).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IntErrorKind {
    Empty,
    InvalidDigit,
    PosOverflow,
    NegOverflow,
    Zero,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParseIntError {
    kind: IntErrorKind,
}

impl ParseIntError {
    pub fn kind(&self) -> &IntErrorKind {
        &self.kind
    }
}

impl fmt::Display for ParseIntError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.pad(match self.kind {
            IntErrorKind::Empty => "cannot parse integer from empty string",
            IntErrorKind::InvalidDigit => "invalid digit found in string",
            IntErrorKind::PosOverflow => "number too large to fit in target type",
            IntErrorKind::NegOverflow => "number too small to fit in target type",
            IntErrorKind::Zero => "number would be zero for non-zero type",
        })
    }
}

fn err(kind: IntErrorKind) -> ParseIntError {
    ParseIntError { kind }
}

/// `s` in `radix`, as the bits of an integer type whose largest value is
/// `max` (and smallest `-(max + 1)` when `signed`), two's complement. As
/// rustc's: a sign alone is an invalid digit, `-` only when `signed`, and
/// the digits left to right, the first bad digit or overflow reported.
fn parse_int(s: &str, signed: bool, max: u64, radix: u32) -> Result<u64, ParseIntError> {
    let b = s.as_bytes();
    if b.len() == 0 {
        return Err(err(IntErrorKind::Empty));
    }
    let neg = signed && b[0] == b'-';
    let start = if neg || b[0] == b'+' { 1 } else { 0 };
    if start == b.len() {
        return Err(err(IntErrorKind::InvalidDigit));
    }
    let limit = if neg { max + 1 } else { max };
    let mut acc: u64 = 0;
    for i in start..b.len() {
        let c = b[i];
        let d = if c >= b'0' && c <= b'9' {
            (c - b'0') as u64
        } else if (c | 0x20) >= b'a' && (c | 0x20) <= b'z' {
            ((c | 0x20) - b'a') as u64 + 10
        } else {
            99
        };
        if d >= radix as u64 {
            return Err(err(IntErrorKind::InvalidDigit));
        }
        if acc > (limit - d) / radix as u64 {
            return Err(err(if neg { IntErrorKind::NegOverflow } else { IntErrorKind::PosOverflow }));
        }
        acc = acc * radix as u64 + d;
    }
    Ok(if neg && acc != 0 { !acc + 1 } else { acc })
}

impl FromStr for i8 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<i8, ParseIntError> {
        match parse_int(s, true, i8::MAX as u64, 10) {
            Ok(v) => Ok(v as i8),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for i16 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<i16, ParseIntError> {
        match parse_int(s, true, i16::MAX as u64, 10) {
            Ok(v) => Ok(v as i16),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for i32 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<i32, ParseIntError> {
        match parse_int(s, true, i32::MAX as u64, 10) {
            Ok(v) => Ok(v as i32),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for i64 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<i64, ParseIntError> {
        match parse_int(s, true, i64::MAX as u64, 10) {
            Ok(v) => Ok(v as i64),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for isize {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<isize, ParseIntError> {
        match parse_int(s, true, isize::MAX as u64, 10) {
            Ok(v) => Ok(v as isize),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for u8 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<u8, ParseIntError> {
        match parse_int(s, false, u8::MAX as u64, 10) {
            Ok(v) => Ok(v as u8),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for u16 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<u16, ParseIntError> {
        match parse_int(s, false, u16::MAX as u64, 10) {
            Ok(v) => Ok(v as u16),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for u32 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<u32, ParseIntError> {
        match parse_int(s, false, u32::MAX as u64, 10) {
            Ok(v) => Ok(v as u32),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for u64 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<u64, ParseIntError> {
        parse_int(s, false, u64::MAX, 10)
    }
}

impl FromStr for usize {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<usize, ParseIntError> {
        match parse_int(s, false, usize::MAX as u64, 10) {
            Ok(v) => Ok(v as usize),
            Err(e) => Err(e),
        }
    }
}

// ---- 3.6: the integer methods (G4: as prelude traits) ----
//
// Every method body is a default of IntExt, SignedExt or UnsignedExt,
// written once over a value's "raw" form: its bits in a u64, sign-extended
// for a signed type, with the type's shape (its width, plus 256 when
// signed). Each type supplies only the conversions. The 64-bit wrapping
// arithmetic is done in 32-bit halves (rsc has no wrapping_* to build on).

fn mask(w: u32) -> u64 {
    if w >= 64 { 0xFFFF_FFFF_FFFF_FFFF } else { (1u64 << w) - 1 }
}

/// `x` cut to the shape's width, then sign- or zero-extended.
fn norm(x: u64, sh: u32) -> u64 {
    let w = sh & 255;
    if w >= 64 {
        return x;
    }
    let t = x & mask(w);
    if sh >= 256 && (t >> (w - 1)) & 1 == 1 { t | !mask(w) } else { t }
}

fn neg(x: u64) -> bool {
    x >> 63 == 1
}

pub(crate) fn wadd(a: u64, b: u64) -> u64 {
    let lo = (a & 0xFFFF_FFFF) + (b & 0xFFFF_FFFF);
    let hi = (a >> 32) + (b >> 32) + (lo >> 32);
    ((hi & 0xFFFF_FFFF) << 32) | (lo & 0xFFFF_FFFF)
}

fn wneg(a: u64) -> u64 {
    wadd(!a, 1)
}

/// The full product, (high, low) words.
fn mul_wide(a: u64, b: u64) -> (u64, u64) {
    let (a0, a1, b0, b1) = (a & 0xFFFF_FFFF, a >> 32, b & 0xFFFF_FFFF, b >> 32);
    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let mid = (p00 >> 32) + (p01 & 0xFFFF_FFFF) + (p10 & 0xFFFF_FFFF);
    let lo = ((mid & 0xFFFF_FFFF) << 32) | (p00 & 0xFFFF_FFFF);
    let hi = a1 * b1 + (p01 >> 32) + (p10 >> 32) + (mid >> 32);
    (hi, lo)
}

fn max_raw(sh: u32) -> u64 {
    if sh >= 256 { mask(sh & 255) >> 1 } else { mask(sh & 255) }
}

fn min_raw(sh: u32) -> u64 {
    if sh >= 256 { !(mask(sh & 255) >> 1) } else { 0 }
}

/// `a < b` in the shape's order.
fn less(a: u64, b: u64, sh: u32) -> bool {
    if sh >= 256 { (a ^ 0x8000_0000_0000_0000) < (b ^ 0x8000_0000_0000_0000) } else { a < b }
}

/// overflowing_add (op 0), _sub (1), _mul (2): the wrapped result and
/// whether it overflowed.
fn arith(a: u64, b: u64, sh: u32, op: u32) -> (u64, bool) {
    let signed = sh >= 256;
    if op == 0 {
        let s = wadd(a, b);
        let r = norm(s, sh);
        let o = if signed { neg(a) == neg(b) && neg(r) != neg(a) } else { r != s || s < a };
        (r, o)
    } else if op == 1 {
        let r = norm(wadd(a, wneg(b)), sh);
        let o = if signed { neg(a) != neg(b) && neg(r) != neg(a) } else { b > a };
        (r, o)
    } else if signed {
        let n = neg(a) != neg(b);
        let (hi, lo) = mul_wide(if neg(a) { wneg(a) } else { a }, if neg(b) { wneg(b) } else { b });
        let limit = if n { (mask(sh & 255) >> 1) + 1 } else { mask(sh & 255) >> 1 };
        (norm(if n { wneg(lo) } else { lo }, sh), hi != 0 || lo > limit)
    } else {
        let (hi, lo) = mul_wide(a, b);
        let r = norm(lo, sh);
        (r, hi != 0 || r != lo)
    }
}

/// saturating_add/_sub/_mul: the bound the true result passed.
fn saturate(a: u64, b: u64, sh: u32, op: u32) -> u64 {
    let (r, o) = arith(a, b, sh, op);
    if !o {
        return r;
    }
    let low = if sh < 256 { op == 1 } else if op == 2 { neg(a) != neg(b) } else { neg(a) };
    if low { min_raw(sh) } else { max_raw(sh) }
}

/// Whether a division (or remainder) overflows or divides by zero.
fn bad_div(a: u64, b: u64, sh: u32) -> bool {
    b == 0 || (sh >= 256 && a == min_raw(sh) && b == 0xFFFF_FFFF_FFFF_FFFF)
}

fn div_raw(a: u64, b: u64, sh: u32, rem: bool) -> u64 {
    let r = if sh >= 256 {
        let (x, y) = (a as i64, b as i64);
        (if rem { x % y } else { x / y }) as u64
    } else if rem {
        a % b
    } else {
        a / b
    };
    norm(r, sh)
}

/// rustc's panics for `/` and `%` (its overflow checks, in core).
#[track_caller]
fn check_div(a: u64, b: u64, sh: u32, rem: bool) {
    if b == 0 {
        if rem {
            panic!("attempt to calculate the remainder with a divisor of zero")
        }
        panic!("attempt to divide by zero")
    }
    if bad_div(a, b, sh) {
        if rem {
            panic!("attempt to calculate the remainder with overflow")
        }
        panic!("attempt to divide with overflow")
    }
}

fn some_raw<T: IntExt>(ok: bool, r: u64) -> Option<T> {
    if ok { Some(T::__rsc_from_raw(r)) } else { None }
}

/// The integer methods every integer type has.
pub trait IntExt: Sized {
    type Unsigned;
    /// G96: `[u8; size]`, what to_le_bytes and the like give.
    type Bytes: IntBytes;
    fn __rsc_raw(self) -> u64;
    fn __rsc_from_raw(r: u64) -> Self;
    fn __rsc_unsigned(r: u64) -> Self::Unsigned;
    fn __rsc_shape() -> u32;

    // ---- G68: core's bit methods, on the raw form ----

    fn count_zeros(self) -> u32 {
        (Self::__rsc_shape() & 255) - self.count_ones()
    }

    fn leading_ones(self) -> u32 {
        Self::__rsc_from_raw(!self.__rsc_raw()).leading_zeros()
    }

    fn trailing_ones(self) -> u32 {
        Self::__rsc_from_raw(!self.__rsc_raw()).trailing_zeros()
    }

    fn rotate_left(self, n: u32) -> Self {
        let w = Self::__rsc_shape() & 255;
        let x = self.__rsc_raw() & mask(w);
        let k = n % w;
        if k == 0 {
            return Self::__rsc_from_raw(x);
        }
        Self::__rsc_from_raw(((x << k) | (x >> (w - k))) & mask(w))
    }

    fn rotate_right(self, n: u32) -> Self {
        let w = Self::__rsc_shape() & 255;
        self.rotate_left(w - n % w)
    }

    fn swap_bytes(self) -> Self {
        let w = Self::__rsc_shape() & 255;
        let x = self.__rsc_raw() & mask(w);
        let mut r = 0;
        let mut i = 0;
        while i < w / 8 {
            r = r << 8 | ((x >> (8 * i)) & 0xFF);
            i += 1;
        }
        Self::__rsc_from_raw(r)
    }

    fn reverse_bits(self) -> Self {
        let w = Self::__rsc_shape() & 255;
        let x = self.__rsc_raw();
        let mut r = 0;
        let mut i = 0;
        while i < w {
            r = r << 1 | ((x >> i) & 1);
            i += 1;
        }
        Self::__rsc_from_raw(r)
    }

    /// `self << (n mod bits)`.
    fn wrapping_shl(self, n: u32) -> Self {
        let w = Self::__rsc_shape() & 255;
        Self::__rsc_from_raw(self.__rsc_raw() << (n & (w - 1)))
    }

    /// `self >> (n mod bits)`, arithmetic for the signed types.
    fn wrapping_shr(self, n: u32) -> Self {
        let sh = Self::__rsc_shape();
        let k = n & ((sh & 255) - 1);
        let x = self.__rsc_raw();
        Self::__rsc_from_raw(if sh >= 256 { ((x as i64) >> k) as u64 } else { (x & mask(sh & 255)) >> k })
    }

    fn checked_shl(self, n: u32) -> Option<Self> {
        if n < Self::__rsc_shape() & 255 { Some(self.wrapping_shl(n)) } else { None }
    }

    fn checked_shr(self, n: u32) -> Option<Self> {
        if n < Self::__rsc_shape() & 255 { Some(self.wrapping_shr(n)) } else { None }
    }

    fn wrapping_neg(self) -> Self {
        Self::__rsc_from_raw(wneg(self.__rsc_raw()))
    }

    /// None for the signed MIN; for the unsigned types, Some only for 0.
    fn checked_neg(self) -> Option<Self> {
        let sh = Self::__rsc_shape();
        let x = self.__rsc_raw();
        let ok = if sh >= 256 { x != min_raw(sh) } else { x & mask(sh & 255) == 0 };
        some_raw(ok, wneg(x))
    }

    /// None for 0 and the negatives, else the floor of log2.
    fn checked_ilog2(self) -> Option<u32> {
        let sh = Self::__rsc_shape();
        let a = self.__rsc_raw();
        let x = a & mask(sh & 255);
        if x == 0 || (sh >= 256 && neg(a)) {
            return None;
        }
        Some((sh & 255) - 1 - Self::__rsc_from_raw(a).leading_zeros())
    }

    fn checked_ilog10(self) -> Option<u32> {
        let sh = Self::__rsc_shape();
        let a = self.__rsc_raw();
        let mut x = a & mask(sh & 255);
        if x == 0 || (sh >= 256 && neg(a)) {
            return None;
        }
        let mut n = 0;
        while x >= 10 {
            x /= 10;
            n += 1;
        }
        Some(n)
    }

    /// core's panic for 0 and the negatives (at std-lite's location).
    fn ilog2(self) -> u32 {
        match self.checked_ilog2() {
            Some(n) => n,
            None => panic!("argument of integer logarithm must be positive"),
        }
    }

    fn ilog10(self) -> u32 {
        match self.checked_ilog10() {
            Some(n) => n,
            None => panic!("argument of integer logarithm must be positive"),
        }
    }

    /// The floor of the square root (core's panic for a negative).
    fn isqrt(self) -> Self {
        let sh = Self::__rsc_shape();
        let x = self.__rsc_raw();
        if sh >= 256 && neg(x) {
            panic!("argument of integer square root cannot be negative")
        }
        let x = x & mask(sh & 255);
        // bit by bit, from the highest even bit down
        let mut r: u64 = 0;
        let mut rem = x;
        let mut bit: u64 = 1 << 62;
        while bit > x {
            bit >>= 2;
        }
        while bit != 0 {
            if rem >= r + bit {
                rem -= r + bit;
                r = (r >> 1) + bit;
            } else {
                r >>= 1;
            }
            bit >>= 2;
        }
        Self::__rsc_from_raw(r)
    }

    // ---- G96: the byte forms (little-endian, as the board and host) ----

    fn to_le_bytes(self) -> Self::Bytes {
        <Self::Bytes as IntBytes>::__rsc_le(self.__rsc_raw())
    }

    fn to_be_bytes(self) -> Self::Bytes {
        <Self::Bytes as IntBytes>::__rsc_le(self.__rsc_raw()).__rsc_rev()
    }

    fn to_ne_bytes(self) -> Self::Bytes {
        self.to_le_bytes()
    }

    fn from_le_bytes(bytes: Self::Bytes) -> Self {
        Self::__rsc_from_raw(bytes.__rsc_raw_le())
    }

    fn from_be_bytes(bytes: Self::Bytes) -> Self {
        Self::__rsc_from_raw(bytes.__rsc_rev().__rsc_raw_le())
    }

    fn from_ne_bytes(bytes: Self::Bytes) -> Self {
        Self::from_le_bytes(bytes)
    }

    /// G54: `i32::from_str_radix("ff", 16)`, as core's (digits 0-9, a-z,
    /// A-Z; `-` only for the signed types; its radix panic).
    fn from_str_radix(src: &str, radix: u32) -> Result<Self, ParseIntError> {
        if radix < 2 || radix > 36 {
            panic!("from_ascii_radix: radix must lie in the range `[2, 36]` - found {}", radix);
        }
        let sh = Self::__rsc_shape();
        match parse_int(src, sh >= 256, max_raw(sh), radix) {
            Ok(v) => Ok(Self::__rsc_from_raw(v)),
            Err(e) => Err(e),
        }
    }

    /// rustc's square-and-multiply, overflow panicking where its does.
    fn pow(self, exp: u32) -> Self {
        let sh = Self::__rsc_shape();
        if exp == 0 {
            return Self::__rsc_from_raw(1);
        }
        let mut e = exp;
        let mut base = self.__rsc_raw();
        let mut acc = 1;
        loop {
            if e & 1 == 1 {
                let (r, o) = arith(acc, base, sh, 2);
                if o {
                    panic!("attempt to multiply with overflow")
                }
                acc = r;
                if e == 1 {
                    return Self::__rsc_from_raw(acc);
                }
            }
            e /= 2;
            let (r, o) = arith(base, base, sh, 2);
            if o {
                panic!("attempt to multiply with overflow")
            }
            base = r;
        }
    }

    fn abs_diff(self, other: Self) -> Self::Unsigned {
        let sh = Self::__rsc_shape();
        let (a, b) = (self.__rsc_raw(), other.__rsc_raw());
        let d = if less(a, b, sh) { wadd(b, wneg(a)) } else { wadd(a, wneg(b)) };
        Self::__rsc_unsigned(d & mask(sh & 255))
    }

    fn checked_add(self, rhs: Self) -> Option<Self> {
        let (r, o) = arith(self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape(), 0);
        some_raw(!o, r)
    }

    fn checked_sub(self, rhs: Self) -> Option<Self> {
        let (r, o) = arith(self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape(), 1);
        some_raw(!o, r)
    }

    fn checked_mul(self, rhs: Self) -> Option<Self> {
        let (r, o) = arith(self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape(), 2);
        some_raw(!o, r)
    }

    fn checked_div(self, rhs: Self) -> Option<Self> {
        let (a, b, sh) = (self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape());
        if bad_div(a, b, sh) { None } else { some_raw(true, div_raw(a, b, sh, false)) }
    }

    fn checked_rem(self, rhs: Self) -> Option<Self> {
        let (a, b, sh) = (self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape());
        if bad_div(a, b, sh) { None } else { some_raw(true, div_raw(a, b, sh, true)) }
    }

    fn wrapping_add(self, rhs: Self) -> Self {
        Self::__rsc_from_raw(arith(self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape(), 0).0)
    }

    fn wrapping_sub(self, rhs: Self) -> Self {
        Self::__rsc_from_raw(arith(self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape(), 1).0)
    }

    fn wrapping_mul(self, rhs: Self) -> Self {
        Self::__rsc_from_raw(arith(self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape(), 2).0)
    }

    fn saturating_add(self, rhs: Self) -> Self {
        Self::__rsc_from_raw(saturate(self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape(), 0))
    }

    fn saturating_sub(self, rhs: Self) -> Self {
        Self::__rsc_from_raw(saturate(self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape(), 1))
    }

    fn saturating_mul(self, rhs: Self) -> Self {
        Self::__rsc_from_raw(saturate(self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape(), 2))
    }

    fn overflowing_add(self, rhs: Self) -> (Self, bool) {
        let (r, o) = arith(self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape(), 0);
        (Self::__rsc_from_raw(r), o)
    }

    fn overflowing_sub(self, rhs: Self) -> (Self, bool) {
        let (r, o) = arith(self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape(), 1);
        (Self::__rsc_from_raw(r), o)
    }

    fn overflowing_mul(self, rhs: Self) -> (Self, bool) {
        let (r, o) = arith(self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape(), 2);
        (Self::__rsc_from_raw(r), o)
    }

    /// rustc's: `self / rhs`, rounded so the remainder is non-negative.
    /// #[track_caller] as core's, down to check_div's panic.
    #[track_caller]
    fn div_euclid(self, rhs: Self) -> Self {
        let (a, b, sh) = (self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape());
        check_div(a, b, sh, false);
        let q = div_raw(a, b, sh, false);
        if sh >= 256 && neg(div_raw(a, b, sh, true)) {
            let one = if neg(b) { 1 } else { 0xFFFF_FFFF_FFFF_FFFF };
            return Self::__rsc_from_raw(norm(wadd(q, one), sh));
        }
        Self::__rsc_from_raw(q)
    }

    #[track_caller]
    fn rem_euclid(self, rhs: Self) -> Self {
        let (a, b, sh) = (self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape());
        check_div(a, b, sh, true);
        let r = div_raw(a, b, sh, true);
        if sh >= 256 && neg(r) {
            return Self::__rsc_from_raw(norm(wadd(r, if neg(b) { wneg(b) } else { b }), sh));
        }
        Self::__rsc_from_raw(r)
    }

    fn count_ones(self) -> u32 {
        let mut x = self.__rsc_raw() & mask(Self::__rsc_shape() & 255);
        let mut n = 0;
        while x != 0 {
            n += (x & 1) as u32;
            x >>= 1;
        }
        n
    }

    fn leading_zeros(self) -> u32 {
        let w = Self::__rsc_shape() & 255;
        let x = self.__rsc_raw() & mask(w);
        let mut n = 0;
        while n < w && (x >> (w - 1 - n)) & 1 == 0 {
            n += 1;
        }
        n
    }

    fn trailing_zeros(self) -> u32 {
        let w = Self::__rsc_shape() & 255;
        let x = self.__rsc_raw() & mask(w);
        let mut n = 0;
        while n < w && (x >> n) & 1 == 0 {
            n += 1;
        }
        n
    }
}

/// The signed types' own.
pub trait SignedExt: IntExt {
    fn abs(self) -> Self {
        let (a, sh) = (self.__rsc_raw(), Self::__rsc_shape());
        if a == min_raw(sh) {
            panic!("attempt to negate with overflow")
        }
        Self::__rsc_from_raw(if neg(a) { wneg(a) } else { a })
    }

    fn signum(self) -> Self {
        let a = self.__rsc_raw();
        Self::__rsc_from_raw(if a == 0 { 0 } else if neg(a) { 0xFFFF_FFFF_FFFF_FFFF } else { 1 })
    }

    fn is_positive(self) -> bool {
        let a = self.__rsc_raw();
        a != 0 && !neg(a)
    }

    fn is_negative(self) -> bool {
        neg(self.__rsc_raw())
    }

    /// G68: |self| as the unsigned type (MIN's too).
    fn unsigned_abs(self) -> Self::Unsigned {
        let a = self.__rsc_raw();
        Self::__rsc_unsigned(if neg(a) { wneg(a) } else { a })
    }
}

/// The unsigned types' own.
pub trait UnsignedExt: IntExt {
    fn is_power_of_two(self) -> bool {
        let x = self.__rsc_raw();
        x != 0 && x & (x - 1) == 0
    }

    /// Core's `one_less_than_next_power_of_two() + 1`, its add's overflow
    /// panic too (at std-lite's location, README's Known differences).
    fn next_power_of_two(self) -> Self {
        let r = one_less_pow2(self.__rsc_raw());
        if r == mask(Self::__rsc_shape() & 255) {
            panic!("attempt to add with overflow")
        }
        Self::__rsc_from_raw(r + 1)
    }

    fn checked_next_power_of_two(self) -> Option<Self> {
        let r = one_less_pow2(self.__rsc_raw());
        if r == mask(Self::__rsc_shape() & 255) {
            return None;
        }
        Some(Self::__rsc_from_raw(r + 1))
    }

    /// G143: core's `self / rhs`, one more when there's a remainder (no
    /// overflow: a remainder means `rhs` > 1). #[track_caller] as core's,
    /// down to check_div's panic.
    #[track_caller]
    fn div_ceil(self, rhs: Self) -> Self {
        let (a, b) = (self.__rsc_raw(), rhs.__rsc_raw());
        check_div(a, b, Self::__rsc_shape(), false);
        Self::__rsc_from_raw(if a % b > 0 { a / b + 1 } else { a / b })
    }

    /// G143: core's `match self % rhs { 0 => self, r => self + (rhs - r) }`,
    /// its `%` and add panics (at std-lite's location: core's isn't
    /// #[track_caller], so it reports its own).
    fn next_multiple_of(self, rhs: Self) -> Self {
        let (a, b, sh) = (self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape());
        check_div(a, b, sh, true);
        let r = a % b;
        if r == 0 {
            return Self::__rsc_from_raw(a);
        }
        let (s, o) = arith(a, b - r, sh, 0);
        if o {
            panic!("attempt to add with overflow")
        }
        Self::__rsc_from_raw(s)
    }

    /// G143: None for a zero `rhs` or past MAX.
    fn checked_next_multiple_of(self, rhs: Self) -> Option<Self> {
        let (a, b, sh) = (self.__rsc_raw(), rhs.__rsc_raw(), Self::__rsc_shape());
        if b == 0 {
            return None;
        }
        let r = a % b;
        if r == 0 {
            return Some(Self::__rsc_from_raw(a));
        }
        let (s, o) = arith(a, b - r, sh, 0);
        some_raw(!o, s)
    }
}

/// core's one_less_than_next_power_of_two: 0 for 0 and 1, else every
/// bit up to `x - 1`'s highest.
fn one_less_pow2(x: u64) -> u64 {
    if x <= 1 {
        return 0;
    }
    let mut p = x - 1;
    p |= p >> 1;
    p |= p >> 2;
    p |= p >> 4;
    p |= p >> 8;
    p |= p >> 16;
    p | p >> 32
}

fn bits_of<T>() -> u32 {
    (super::intrinsics::size_of::<T>() * 8) as u32
}

/// G96: the integers' byte arrays, by size.
pub trait IntBytes: Sized {
    /// `r`'s low bytes, least significant first.
    fn __rsc_le(r: u64) -> Self;
    /// The bytes as a little-endian number.
    fn __rsc_raw_le(&self) -> u64;
    fn __rsc_rev(self) -> Self;
}

fn le_into(r: u64, b: &mut [u8]) {
    let mut i = 0;
    while i < b.len() {
        b[i] = (r >> (8 * i)) as u8;
        i += 1;
    }
}

fn le_of(b: &[u8]) -> u64 {
    let mut r = 0;
    let mut i = b.len();
    while i > 0 {
        i -= 1;
        r = r << 8 | b[i] as u64;
    }
    r
}

fn rev_bytes(b: &mut [u8]) {
    let n = b.len();
    let mut i = 0;
    while i < n / 2 {
        let t = b[i];
        b[i] = b[n - 1 - i];
        b[n - 1 - i] = t;
        i += 1;
    }
}

impl IntBytes for [u8; 1] {
    fn __rsc_le(r: u64) -> [u8; 1] {
        let mut b = [0u8; 1];
        le_into(r, &mut b[..]);
        b
    }
    fn __rsc_raw_le(&self) -> u64 {
        le_of(&self[..])
    }
    fn __rsc_rev(self) -> [u8; 1] {
        let mut b = self;
        rev_bytes(&mut b[..]);
        b
    }
}

impl IntBytes for [u8; 2] {
    fn __rsc_le(r: u64) -> [u8; 2] {
        let mut b = [0u8; 2];
        le_into(r, &mut b[..]);
        b
    }
    fn __rsc_raw_le(&self) -> u64 {
        le_of(&self[..])
    }
    fn __rsc_rev(self) -> [u8; 2] {
        let mut b = self;
        rev_bytes(&mut b[..]);
        b
    }
}

impl IntBytes for [u8; 4] {
    fn __rsc_le(r: u64) -> [u8; 4] {
        let mut b = [0u8; 4];
        le_into(r, &mut b[..]);
        b
    }
    fn __rsc_raw_le(&self) -> u64 {
        le_of(&self[..])
    }
    fn __rsc_rev(self) -> [u8; 4] {
        let mut b = self;
        rev_bytes(&mut b[..]);
        b
    }
}

impl IntBytes for [u8; 8] {
    fn __rsc_le(r: u64) -> [u8; 8] {
        let mut b = [0u8; 8];
        le_into(r, &mut b[..]);
        b
    }
    fn __rsc_raw_le(&self) -> u64 {
        le_of(&self[..])
    }
    fn __rsc_rev(self) -> [u8; 8] {
        let mut b = self;
        rev_bytes(&mut b[..]);
        b
    }
}

impl IntExt for i8 {
    type Unsigned = u8;
    type Bytes = [u8; 1];
    fn __rsc_raw(self) -> u64 { self as i64 as u64 }
    fn __rsc_from_raw(r: u64) -> i8 { r as i8 }
    fn __rsc_unsigned(r: u64) -> u8 { r as u8 }
    fn __rsc_shape() -> u32 { 8 | 256 }
}

impl IntExt for i16 {
    type Unsigned = u16;
    type Bytes = [u8; 2];
    fn __rsc_raw(self) -> u64 { self as i64 as u64 }
    fn __rsc_from_raw(r: u64) -> i16 { r as i16 }
    fn __rsc_unsigned(r: u64) -> u16 { r as u16 }
    fn __rsc_shape() -> u32 { 16 | 256 }
}

impl IntExt for i32 {
    type Unsigned = u32;
    type Bytes = [u8; 4];
    fn __rsc_raw(self) -> u64 { self as i64 as u64 }
    fn __rsc_from_raw(r: u64) -> i32 { r as i32 }
    fn __rsc_unsigned(r: u64) -> u32 { r as u32 }
    fn __rsc_shape() -> u32 { 32 | 256 }
}

impl IntExt for i64 {
    type Unsigned = u64;
    type Bytes = [u8; 8];
    fn __rsc_raw(self) -> u64 { self as u64 }
    fn __rsc_from_raw(r: u64) -> i64 { r as i64 }
    fn __rsc_unsigned(r: u64) -> u64 { r }
    fn __rsc_shape() -> u32 { 64 | 256 }
}

#[cfg(target_pointer_width = "32")]
impl IntExt for isize {
    type Unsigned = usize;
    type Bytes = [u8; 4];
    fn __rsc_raw(self) -> u64 { self as i64 as u64 }
    fn __rsc_from_raw(r: u64) -> isize { r as isize }
    fn __rsc_unsigned(r: u64) -> usize { r as usize }
    fn __rsc_shape() -> u32 { bits_of::<isize>() | 256 }
}

/// (The 64-bit host build's.)
#[cfg(target_pointer_width = "64")]
impl IntExt for isize {
    type Unsigned = usize;
    type Bytes = [u8; 8];
    fn __rsc_raw(self) -> u64 { self as i64 as u64 }
    fn __rsc_from_raw(r: u64) -> isize { r as isize }
    fn __rsc_unsigned(r: u64) -> usize { r as usize }
    fn __rsc_shape() -> u32 { bits_of::<isize>() | 256 }
}

impl IntExt for u8 {
    type Unsigned = u8;
    type Bytes = [u8; 1];
    fn __rsc_raw(self) -> u64 { self as u64 }
    fn __rsc_from_raw(r: u64) -> u8 { r as u8 }
    fn __rsc_unsigned(r: u64) -> u8 { r as u8 }
    fn __rsc_shape() -> u32 { 8 }
}

impl IntExt for u16 {
    type Unsigned = u16;
    type Bytes = [u8; 2];
    fn __rsc_raw(self) -> u64 { self as u64 }
    fn __rsc_from_raw(r: u64) -> u16 { r as u16 }
    fn __rsc_unsigned(r: u64) -> u16 { r as u16 }
    fn __rsc_shape() -> u32 { 16 }
}

impl IntExt for u32 {
    type Unsigned = u32;
    type Bytes = [u8; 4];
    fn __rsc_raw(self) -> u64 { self as u64 }
    fn __rsc_from_raw(r: u64) -> u32 { r as u32 }
    fn __rsc_unsigned(r: u64) -> u32 { r as u32 }
    fn __rsc_shape() -> u32 { 32 }
}

impl IntExt for u64 {
    type Unsigned = u64;
    type Bytes = [u8; 8];
    fn __rsc_raw(self) -> u64 { self }
    fn __rsc_from_raw(r: u64) -> u64 { r }
    fn __rsc_unsigned(r: u64) -> u64 { r }
    fn __rsc_shape() -> u32 { 64 }
}

#[cfg(target_pointer_width = "32")]
impl IntExt for usize {
    type Unsigned = usize;
    type Bytes = [u8; 4];
    fn __rsc_raw(self) -> u64 { self as u64 }
    fn __rsc_from_raw(r: u64) -> usize { r as usize }
    fn __rsc_unsigned(r: u64) -> usize { r as usize }
    fn __rsc_shape() -> u32 { bits_of::<usize>() }
}

/// (The 64-bit host build's.)
#[cfg(target_pointer_width = "64")]
impl IntExt for usize {
    type Unsigned = usize;
    type Bytes = [u8; 8];
    fn __rsc_raw(self) -> u64 { self as u64 }
    fn __rsc_from_raw(r: u64) -> usize { r as usize }
    fn __rsc_unsigned(r: u64) -> usize { r as usize }
    fn __rsc_shape() -> u32 { bits_of::<usize>() }
}

impl SignedExt for i8 {}
impl SignedExt for i16 {}
impl SignedExt for i32 {}
impl SignedExt for i64 {}
impl SignedExt for isize {}
impl UnsignedExt for u8 {}
impl UnsignedExt for u16 {}
impl UnsignedExt for u32 {}
impl UnsignedExt for u64 {}
impl UnsignedExt for usize {}

// ---- 3.6: the float methods that need no libm ----
//
// Over the bits (in a u64; f32's in the low half), with the format's
// mantissa width: 23 or 52.

/// trunc (mode 0), floor (1), ceil (2), round (3: half away from zero).
fn round_bits(b: u64, mant: u32, mode: u32) -> u64 {
    let total = if mant == 23 { 32 } else { 64 };
    let ebits = total - 1 - mant;
    let bias = (1u64 << (ebits - 1)) - 1;
    let sign = (b >> (total - 1)) & 1;
    let e = ((b >> mant) & ((1u64 << ebits) - 1)) as i64 - bias as i64;
    if e >= mant as i64 {
        return b;
    }
    let mag = b & ((1u64 << (total - 1)) - 1);
    if mag == 0 {
        return b;
    }
    let up = mode == 1 && sign == 1 || mode == 2 && sign == 0;
    if e < 0 {
        let one = mode == 3 && e == -1 || up;
        return (sign << (total - 1)) | if one { bias << mant } else { 0 };
    }
    let k = mant - e as u32;
    let low = (1u64 << k) - 1;
    if mag & low == 0 {
        return b;
    }
    let mut int = mag & !low;
    if up || mode == 3 && mag & low >= 1u64 << (k - 1) {
        int += 1u64 << k;
    }
    (sign << (total - 1)) | int
}

fn is_nan_bits(b: u64, mant: u32) -> bool {
    let total = if mant == 23 { 32 } else { 64 };
    let e = (b >> mant) & ((1u64 << (total - 1 - mant)) - 1);
    e == (1u64 << (total - 1 - mant)) - 1 && b & ((1u64 << mant) - 1) != 0
}

/// A key in the values' order, -0.0 before +0.0 (not for NaN).
fn order_key(b: u64, mant: u32) -> u64 {
    let s = if mant == 23 { 0x8000_0000 } else { 0x8000_0000_0000_0000 };
    if b & s != 0 { !b & (s | (s - 1)) } else { b | s }
}

/// libm's fmin (max: fmax), which rustc's min and max are on the board.
fn min_max_bits(a: u64, b: u64, mant: u32, max: bool) -> u64 {
    if is_nan_bits(a, mant) {
        return b;
    }
    if is_nan_bits(b, mant) {
        return a;
    }
    if (order_key(a, mant) < order_key(b, mant)) != max { a } else { b }
}

pub trait FloatExt: Sized {
    fn __rsc_bits(self) -> u64;
    fn __rsc_from_bits(b: u64) -> Self;
    fn __rsc_mant() -> u32;
    fn powi(self, n: i32) -> Self;

    fn abs(self) -> Self {
        let m = Self::__rsc_mant();
        let s = if m == 23 { 0x8000_0000 } else { 0x8000_0000_0000_0000 };
        Self::__rsc_from_bits(self.__rsc_bits() & !s)
    }

    fn min(self, other: Self) -> Self {
        Self::__rsc_from_bits(min_max_bits(self.__rsc_bits(), other.__rsc_bits(), Self::__rsc_mant(), false))
    }

    fn max(self, other: Self) -> Self {
        Self::__rsc_from_bits(min_max_bits(self.__rsc_bits(), other.__rsc_bits(), Self::__rsc_mant(), true))
    }

    fn trunc(self) -> Self {
        Self::__rsc_from_bits(round_bits(self.__rsc_bits(), Self::__rsc_mant(), 0))
    }

    fn floor(self) -> Self {
        Self::__rsc_from_bits(round_bits(self.__rsc_bits(), Self::__rsc_mant(), 1))
    }

    fn ceil(self) -> Self {
        Self::__rsc_from_bits(round_bits(self.__rsc_bits(), Self::__rsc_mant(), 2))
    }

    fn round(self) -> Self {
        Self::__rsc_from_bits(round_bits(self.__rsc_bits(), Self::__rsc_mant(), 3))
    }

    /// NaN for NaN (rustc's quiet one), else 1.0 with self's sign.
    fn signum(self) -> Self {
        let (b, m) = (self.__rsc_bits(), Self::__rsc_mant());
        if is_nan_bits(b, m) {
            return Self::__rsc_from_bits(if m == 23 { 0x7FC0_0000 } else { 0x7FF8_0000_0000_0000 });
        }
        let (s, one) = if m == 23 { (0x8000_0000, 0x3F80_0000) } else { (0x8000_0000_0000_0000, 0x3FF0_0000_0000_0000) };
        Self::__rsc_from_bits((b & s) | one)
    }

    fn is_nan(self) -> bool {
        is_nan_bits(self.__rsc_bits(), Self::__rsc_mant())
    }

    // ---- G84: core's bit-level ones ----

    fn is_sign_negative(self) -> bool {
        self.__rsc_bits() >> Self::__rsc_mant() >> (if Self::__rsc_mant() == 23 { 8 } else { 11 }) != 0
    }

    fn is_sign_positive(self) -> bool {
        !self.is_sign_negative()
    }

    /// `|self| < inf` (false for NaN), on the bits.
    fn is_finite(self) -> bool {
        let (mag, inf) = mag_inf(self.__rsc_bits(), Self::__rsc_mant());
        mag < inf
    }

    fn is_infinite(self) -> bool {
        let (mag, inf) = mag_inf(self.__rsc_bits(), Self::__rsc_mant());
        mag == inf
    }

    /// self's magnitude with `sign`'s sign bit (NaNs too).
    fn copysign(self, sign: Self) -> Self {
        let m = Self::__rsc_mant();
        let s = if m == 23 { 0x8000_0000 } else { 0x8000_0000_0000_0000 };
        Self::__rsc_from_bits((self.__rsc_bits() & !s) | (sign.__rsc_bits() & s))
    }

    /// core's: the bits as a signed integer, the negatives' flipped but
    /// the sign (total_key).
    fn total_cmp(&self, other: &Self) -> Ordering;

    // ---- G84: libm's (musl's on the board, as rustc's calls) ----
    fn sqrt(self) -> Self;
    fn cbrt(self) -> Self;
    fn powf(self, n: Self) -> Self;
    fn exp(self) -> Self;
    fn exp2(self) -> Self;
    fn exp_m1(self) -> Self;
    fn ln(self) -> Self;
    fn ln_1p(self) -> Self;
    fn log2(self) -> Self;
    fn log10(self) -> Self;
    fn sin(self) -> Self;
    fn cos(self) -> Self;
    fn tan(self) -> Self;
    fn asin(self) -> Self;
    fn acos(self) -> Self;
    fn atan(self) -> Self;
    fn atan2(self, other: Self) -> Self;
    fn sinh(self) -> Self;
    fn cosh(self) -> Self;
    fn tanh(self) -> Self;
    fn asinh(self) -> Self;
    fn acosh(self) -> Self;
    fn hypot(self, other: Self) -> Self;
    fn mul_add(self, a: Self, b: Self) -> Self;

    // ---- G84: core's and std's formulas ----
    fn log(self, base: Self) -> Self;
    fn atanh(self) -> Self;
    fn fract(self) -> Self;
    fn recip(self) -> Self;
    fn to_degrees(self) -> Self;
    fn to_radians(self) -> Self;
    fn div_euclid(self, rhs: Self) -> Self;
    fn rem_euclid(self, rhs: Self) -> Self;
    fn clamp(self, min: Self, max: Self) -> Self;
    fn sin_cos(self) -> (Self, Self);
}

/// total_cmp's key for the bits (f32's sign-extended).
fn total_key(b: u64, mant: u32) -> i64 {
    let x = if mant == 23 { b as u32 as i32 as i64 } else { b as i64 };
    x ^ (((x >> 63) as u64) >> 1) as i64
}

/// The magnitude bits and infinity's.
fn mag_inf(b: u64, mant: u32) -> (u64, u64) {
    if mant == 23 { (b & 0x7FFF_FFFF, 0x7F80_0000) } else { (b & 0x7FFF_FFFF_FFFF_FFFF, 0x7FF0_0000_0000_0000) }
}

// G84: the C library's math (contract 3.8 extern fns; musl's libm, in
// libc.a, on the board).
extern "C" {
    #[link_name = "sqrt"]
    fn c_sqrt(x: f64) -> f64;
    #[link_name = "sqrtf"]
    fn c_sqrtf(x: f32) -> f32;
    #[link_name = "cbrt"]
    fn c_cbrt(x: f64) -> f64;
    #[link_name = "cbrtf"]
    fn c_cbrtf(x: f32) -> f32;
    #[link_name = "pow"]
    fn c_pow(x: f64, y: f64) -> f64;
    #[link_name = "powf"]
    fn c_powf(x: f32, y: f32) -> f32;
    #[link_name = "exp"]
    fn c_exp(x: f64) -> f64;
    #[link_name = "expf"]
    fn c_expf(x: f32) -> f32;
    #[link_name = "exp2"]
    fn c_exp2(x: f64) -> f64;
    #[link_name = "exp2f"]
    fn c_exp2f(x: f32) -> f32;
    #[link_name = "expm1"]
    fn c_expm1(x: f64) -> f64;
    #[link_name = "expm1f"]
    fn c_expm1f(x: f32) -> f32;
    #[link_name = "log"]
    fn c_log(x: f64) -> f64;
    #[link_name = "logf"]
    fn c_logf(x: f32) -> f32;
    #[link_name = "log1p"]
    fn c_log1p(x: f64) -> f64;
    #[link_name = "log1pf"]
    fn c_log1pf(x: f32) -> f32;
    #[link_name = "log2"]
    fn c_log2(x: f64) -> f64;
    #[link_name = "log2f"]
    fn c_log2f(x: f32) -> f32;
    #[link_name = "log10"]
    fn c_log10(x: f64) -> f64;
    #[link_name = "log10f"]
    fn c_log10f(x: f32) -> f32;
    #[link_name = "sin"]
    fn c_sin(x: f64) -> f64;
    #[link_name = "sinf"]
    fn c_sinf(x: f32) -> f32;
    #[link_name = "cos"]
    fn c_cos(x: f64) -> f64;
    #[link_name = "cosf"]
    fn c_cosf(x: f32) -> f32;
    #[link_name = "tan"]
    fn c_tan(x: f64) -> f64;
    #[link_name = "tanf"]
    fn c_tanf(x: f32) -> f32;
    #[link_name = "asin"]
    fn c_asin(x: f64) -> f64;
    #[link_name = "asinf"]
    fn c_asinf(x: f32) -> f32;
    #[link_name = "acos"]
    fn c_acos(x: f64) -> f64;
    #[link_name = "acosf"]
    fn c_acosf(x: f32) -> f32;
    #[link_name = "atan"]
    fn c_atan(x: f64) -> f64;
    #[link_name = "atanf"]
    fn c_atanf(x: f32) -> f32;
    #[link_name = "atan2"]
    fn c_atan2(y: f64, x: f64) -> f64;
    #[link_name = "atan2f"]
    fn c_atan2f(y: f32, x: f32) -> f32;
    #[link_name = "sinh"]
    fn c_sinh(x: f64) -> f64;
    #[link_name = "sinhf"]
    fn c_sinhf(x: f32) -> f32;
    #[link_name = "cosh"]
    fn c_cosh(x: f64) -> f64;
    #[link_name = "coshf"]
    fn c_coshf(x: f32) -> f32;
    #[link_name = "tanh"]
    fn c_tanh(x: f64) -> f64;
    #[link_name = "tanhf"]
    fn c_tanhf(x: f32) -> f32;
    #[link_name = "asinh"]
    fn c_asinh(x: f64) -> f64;
    #[link_name = "asinhf"]
    fn c_asinhf(x: f32) -> f32;
    #[link_name = "acosh"]
    fn c_acosh(x: f64) -> f64;
    #[link_name = "acoshf"]
    fn c_acoshf(x: f32) -> f32;
    #[link_name = "hypot"]
    fn c_hypot(x: f64, y: f64) -> f64;
    #[link_name = "hypotf"]
    fn c_hypotf(x: f32, y: f32) -> f32;
    #[link_name = "fma"]
    fn c_fma(x: f64, y: f64, z: f64) -> f64;
    #[link_name = "fmaf"]
    fn c_fmaf(x: f32, y: f32, z: f32) -> f32;
}

/// compiler-rt's __powidf2/__powisf2, which rustc's powi calls: the same
/// multiplications in the same order.
impl FloatExt for f64 {
    fn __rsc_bits(self) -> u64 {
        unsafe { super::intrinsics::ptr_read(&self as *const f64 as *const u64) }
    }
    fn __rsc_from_bits(b: u64) -> f64 {
        unsafe { super::intrinsics::ptr_read(&b as *const u64 as *const f64) }
    }
    fn __rsc_mant() -> u32 {
        52
    }
    fn powi(self, n: i32) -> f64 {
        let mut a = self;
        let mut b = n;
        let mut r = 1.0;
        loop {
            if b & 1 != 0 {
                r *= a;
            }
            b /= 2;
            if b == 0 {
                break;
            }
            a *= a;
        }
        if n < 0 { 1.0 / r } else { r }
    }
    fn sqrt(self) -> f64 {
        unsafe { c_sqrt(self) }
    }
    fn cbrt(self) -> f64 {
        unsafe { c_cbrt(self) }
    }
    fn exp(self) -> f64 {
        unsafe { c_exp(self) }
    }
    fn exp2(self) -> f64 {
        unsafe { c_exp2(self) }
    }
    fn exp_m1(self) -> f64 {
        unsafe { c_expm1(self) }
    }
    fn ln(self) -> f64 {
        unsafe { c_log(self) }
    }
    fn ln_1p(self) -> f64 {
        unsafe { c_log1p(self) }
    }
    fn log2(self) -> f64 {
        unsafe { c_log2(self) }
    }
    fn log10(self) -> f64 {
        unsafe { c_log10(self) }
    }
    fn sin(self) -> f64 {
        unsafe { c_sin(self) }
    }
    fn cos(self) -> f64 {
        unsafe { c_cos(self) }
    }
    fn tan(self) -> f64 {
        unsafe { c_tan(self) }
    }
    fn asin(self) -> f64 {
        unsafe { c_asin(self) }
    }
    fn acos(self) -> f64 {
        unsafe { c_acos(self) }
    }
    fn atan(self) -> f64 {
        unsafe { c_atan(self) }
    }
    fn sinh(self) -> f64 {
        unsafe { c_sinh(self) }
    }
    fn cosh(self) -> f64 {
        unsafe { c_cosh(self) }
    }
    fn tanh(self) -> f64 {
        unsafe { c_tanh(self) }
    }
    fn asinh(self) -> f64 {
        unsafe { c_asinh(self) }
    }
    fn acosh(self) -> f64 {
        unsafe { c_acosh(self) }
    }
    fn powf(self, n: f64) -> f64 {
        unsafe { c_pow(self, n) }
    }
    fn atan2(self, other: f64) -> f64 {
        unsafe { c_atan2(self, other) }
    }
    fn hypot(self, other: f64) -> f64 {
        unsafe { c_hypot(self, other) }
    }
    fn mul_add(self, a: f64, b: f64) -> f64 {
        unsafe { c_fma(self, a, b) }
    }
    fn total_cmp(&self, other: &f64) -> Ordering {
        Ord::cmp(&total_key(self.__rsc_bits(), Self::__rsc_mant()), &total_key(other.__rsc_bits(), Self::__rsc_mant()))
    }
    fn sin_cos(self) -> (f64, f64) {
        (FloatExt::sin(self), FloatExt::cos(self))
    }
    fn log(self, base: f64) -> f64 {
        FloatExt::ln(self) / FloatExt::ln(base)
    }
    fn atanh(self) -> f64 {
        0.5 * FloatExt::ln_1p((2.0 * self) / (1.0 - self))
    }
    fn fract(self) -> f64 {
        self - FloatExt::trunc(self)
    }
    fn recip(self) -> f64 {
        1.0 / self
    }
    /// core's `180.0 / consts::PI` (in f64).
    fn to_degrees(self) -> f64 {
        self * (180.0f64 / 3.141592653589793f64)
    }
    /// core's `consts::PI / 180.0` (in f64).
    fn to_radians(self) -> f64 {
        self * (3.141592653589793f64 / 180.0f64)
    }
    fn div_euclid(self, rhs: f64) -> f64 {
        let q = FloatExt::trunc(self / rhs);
        if self % rhs < 0.0 {
            return if rhs > 0.0 { q - 1.0 } else { q + 1.0 };
        }
        q
    }
    fn rem_euclid(self, rhs: f64) -> f64 {
        let r = self % rhs;
        if r < 0.0 { r + FloatExt::abs(rhs) } else { r }
    }
    /// core's assert (its message; std-lite's location) and compares.
    fn clamp(self, min: f64, max: f64) -> f64 {
        if !(min <= max) {
            panic!("min > max, or either was NaN. min = {:?}, max = {:?}", min, max)
        }
        let mut x = self;
        if x < min {
            x = min;
        }
        if x > max {
            x = max;
        }
        x
    }
}

impl FloatExt for f32 {
    fn __rsc_bits(self) -> u64 {
        unsafe { super::intrinsics::ptr_read(&self as *const f32 as *const u32) as u64 }
    }
    fn __rsc_from_bits(b: u64) -> f32 {
        let w = b as u32;
        unsafe { super::intrinsics::ptr_read(&w as *const u32 as *const f32) }
    }
    fn __rsc_mant() -> u32 {
        23
    }
    fn powi(self, n: i32) -> f32 {
        let mut a = self;
        let mut b = n;
        let mut r = 1.0;
        loop {
            if b & 1 != 0 {
                r *= a;
            }
            b /= 2;
            if b == 0 {
                break;
            }
            a *= a;
        }
        if n < 0 { 1.0 / r } else { r }
    }
    fn sqrt(self) -> f32 {
        unsafe { c_sqrtf(self) }
    }
    fn cbrt(self) -> f32 {
        unsafe { c_cbrtf(self) }
    }
    fn exp(self) -> f32 {
        unsafe { c_expf(self) }
    }
    fn exp2(self) -> f32 {
        unsafe { c_exp2f(self) }
    }
    fn exp_m1(self) -> f32 {
        unsafe { c_expm1f(self) }
    }
    fn ln(self) -> f32 {
        unsafe { c_logf(self) }
    }
    fn ln_1p(self) -> f32 {
        unsafe { c_log1pf(self) }
    }
    fn log2(self) -> f32 {
        unsafe { c_log2f(self) }
    }
    fn log10(self) -> f32 {
        unsafe { c_log10f(self) }
    }
    fn sin(self) -> f32 {
        unsafe { c_sinf(self) }
    }
    fn cos(self) -> f32 {
        unsafe { c_cosf(self) }
    }
    fn tan(self) -> f32 {
        unsafe { c_tanf(self) }
    }
    fn asin(self) -> f32 {
        unsafe { c_asinf(self) }
    }
    fn acos(self) -> f32 {
        unsafe { c_acosf(self) }
    }
    fn atan(self) -> f32 {
        unsafe { c_atanf(self) }
    }
    fn sinh(self) -> f32 {
        unsafe { c_sinhf(self) }
    }
    fn cosh(self) -> f32 {
        unsafe { c_coshf(self) }
    }
    fn tanh(self) -> f32 {
        unsafe { c_tanhf(self) }
    }
    fn asinh(self) -> f32 {
        unsafe { c_asinhf(self) }
    }
    fn acosh(self) -> f32 {
        unsafe { c_acoshf(self) }
    }
    fn powf(self, n: f32) -> f32 {
        unsafe { c_powf(self, n) }
    }
    fn atan2(self, other: f32) -> f32 {
        unsafe { c_atan2f(self, other) }
    }
    fn hypot(self, other: f32) -> f32 {
        unsafe { c_hypotf(self, other) }
    }
    fn mul_add(self, a: f32, b: f32) -> f32 {
        unsafe { c_fmaf(self, a, b) }
    }
    fn total_cmp(&self, other: &f32) -> Ordering {
        Ord::cmp(&total_key(self.__rsc_bits(), Self::__rsc_mant()), &total_key(other.__rsc_bits(), Self::__rsc_mant()))
    }
    fn sin_cos(self) -> (f32, f32) {
        (FloatExt::sin(self), FloatExt::cos(self))
    }
    fn log(self, base: f32) -> f32 {
        FloatExt::ln(self) / FloatExt::ln(base)
    }
    fn atanh(self) -> f32 {
        0.5 * FloatExt::ln_1p((2.0 * self) / (1.0 - self))
    }
    fn fract(self) -> f32 {
        self - FloatExt::trunc(self)
    }
    fn recip(self) -> f32 {
        1.0 / self
    }
    /// core's literal (no double rounding).
    fn to_degrees(self) -> f32 {
        self * 57.2957795130823208767981548141051703f32
    }
    /// core's `consts::PI / 180.0` (in f32).
    fn to_radians(self) -> f32 {
        self * (3.14159265358979323846264338327950288f32 / 180.0f32)
    }
    fn div_euclid(self, rhs: f32) -> f32 {
        let q = FloatExt::trunc(self / rhs);
        if self % rhs < 0.0 {
            return if rhs > 0.0 { q - 1.0 } else { q + 1.0 };
        }
        q
    }
    fn rem_euclid(self, rhs: f32) -> f32 {
        let r = self % rhs;
        if r < 0.0 { r + FloatExt::abs(rhs) } else { r }
    }
    /// core's assert (its message; std-lite's location) and compares.
    fn clamp(self, min: f32, max: f32) -> f32 {
        if !(min <= max) {
            panic!("min > max, or either was NaN. min = {:?}, max = {:?}", min, max)
        }
        let mut x = self;
        if x < min {
            x = min;
        }
        if x > max {
            x = max;
        }
        x
    }
}

// ---- G85: TryFrom between the integers (the lossless pairs are From's,
// through core's blanket TryFrom) ----

/// core's: out of range, below (NegOverflow) or above (PosOverflow).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TryFromIntError(IntErrorKind);

impl fmt::Display for TryFromIntError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.pad("out of range integral type conversion attempted")
    }
}

/// For `?` from an Infallible conversion (core's: `x` can't exist).
impl super::convert::From<super::convert::Infallible> for TryFromIntError {
    fn from(x: super::convert::Infallible) -> TryFromIntError {
        match x {}
    }
}

/// `v` as B if B holds it: a negative only in a signed B down to its MIN.
fn try_int<A: IntExt, B: IntExt>(v: A) -> Result<B, TryFromIntError> {
    let (sa, sb) = (A::__rsc_shape(), B::__rsc_shape());
    let r = v.__rsc_raw();
    if sa >= 256 && neg(r) {
        if sb >= 256 && (r as i64) >= (min_raw(sb) as i64) {
            return Ok(B::__rsc_from_raw(r));
        }
        return Err(TryFromIntError(IntErrorKind::NegOverflow));
    }
    if r <= max_raw(sb) { Ok(B::__rsc_from_raw(r)) } else { Err(TryFromIntError(IntErrorKind::PosOverflow)) }
}

impl super::convert::TryFrom<i8> for u8 {
    type Error = TryFromIntError;
    fn try_from(v: i8) -> Result<u8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i8> for u16 {
    type Error = TryFromIntError;
    fn try_from(v: i8) -> Result<u16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i8> for u32 {
    type Error = TryFromIntError;
    fn try_from(v: i8) -> Result<u32, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i8> for u64 {
    type Error = TryFromIntError;
    fn try_from(v: i8) -> Result<u64, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i8> for usize {
    type Error = TryFromIntError;
    fn try_from(v: i8) -> Result<usize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i16> for i8 {
    type Error = TryFromIntError;
    fn try_from(v: i16) -> Result<i8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i16> for u8 {
    type Error = TryFromIntError;
    fn try_from(v: i16) -> Result<u8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i16> for u16 {
    type Error = TryFromIntError;
    fn try_from(v: i16) -> Result<u16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i16> for u32 {
    type Error = TryFromIntError;
    fn try_from(v: i16) -> Result<u32, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i16> for u64 {
    type Error = TryFromIntError;
    fn try_from(v: i16) -> Result<u64, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i16> for usize {
    type Error = TryFromIntError;
    fn try_from(v: i16) -> Result<usize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i32> for i8 {
    type Error = TryFromIntError;
    fn try_from(v: i32) -> Result<i8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i32> for i16 {
    type Error = TryFromIntError;
    fn try_from(v: i32) -> Result<i16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i32> for isize {
    type Error = TryFromIntError;
    fn try_from(v: i32) -> Result<isize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i32> for u8 {
    type Error = TryFromIntError;
    fn try_from(v: i32) -> Result<u8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i32> for u16 {
    type Error = TryFromIntError;
    fn try_from(v: i32) -> Result<u16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i32> for u32 {
    type Error = TryFromIntError;
    fn try_from(v: i32) -> Result<u32, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i32> for u64 {
    type Error = TryFromIntError;
    fn try_from(v: i32) -> Result<u64, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i32> for usize {
    type Error = TryFromIntError;
    fn try_from(v: i32) -> Result<usize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i64> for i8 {
    type Error = TryFromIntError;
    fn try_from(v: i64) -> Result<i8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i64> for i16 {
    type Error = TryFromIntError;
    fn try_from(v: i64) -> Result<i16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i64> for i32 {
    type Error = TryFromIntError;
    fn try_from(v: i64) -> Result<i32, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i64> for isize {
    type Error = TryFromIntError;
    fn try_from(v: i64) -> Result<isize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i64> for u8 {
    type Error = TryFromIntError;
    fn try_from(v: i64) -> Result<u8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i64> for u16 {
    type Error = TryFromIntError;
    fn try_from(v: i64) -> Result<u16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i64> for u32 {
    type Error = TryFromIntError;
    fn try_from(v: i64) -> Result<u32, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i64> for u64 {
    type Error = TryFromIntError;
    fn try_from(v: i64) -> Result<u64, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<i64> for usize {
    type Error = TryFromIntError;
    fn try_from(v: i64) -> Result<usize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<isize> for i8 {
    type Error = TryFromIntError;
    fn try_from(v: isize) -> Result<i8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<isize> for i16 {
    type Error = TryFromIntError;
    fn try_from(v: isize) -> Result<i16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<isize> for i32 {
    type Error = TryFromIntError;
    fn try_from(v: isize) -> Result<i32, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<isize> for i64 {
    type Error = TryFromIntError;
    fn try_from(v: isize) -> Result<i64, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<isize> for u8 {
    type Error = TryFromIntError;
    fn try_from(v: isize) -> Result<u8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<isize> for u16 {
    type Error = TryFromIntError;
    fn try_from(v: isize) -> Result<u16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<isize> for u32 {
    type Error = TryFromIntError;
    fn try_from(v: isize) -> Result<u32, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<isize> for u64 {
    type Error = TryFromIntError;
    fn try_from(v: isize) -> Result<u64, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<isize> for usize {
    type Error = TryFromIntError;
    fn try_from(v: isize) -> Result<usize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u8> for i8 {
    type Error = TryFromIntError;
    fn try_from(v: u8) -> Result<i8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u16> for i8 {
    type Error = TryFromIntError;
    fn try_from(v: u16) -> Result<i8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u16> for i16 {
    type Error = TryFromIntError;
    fn try_from(v: u16) -> Result<i16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u16> for isize {
    type Error = TryFromIntError;
    fn try_from(v: u16) -> Result<isize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u16> for u8 {
    type Error = TryFromIntError;
    fn try_from(v: u16) -> Result<u8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u32> for i8 {
    type Error = TryFromIntError;
    fn try_from(v: u32) -> Result<i8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u32> for i16 {
    type Error = TryFromIntError;
    fn try_from(v: u32) -> Result<i16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u32> for i32 {
    type Error = TryFromIntError;
    fn try_from(v: u32) -> Result<i32, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u32> for isize {
    type Error = TryFromIntError;
    fn try_from(v: u32) -> Result<isize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u32> for u8 {
    type Error = TryFromIntError;
    fn try_from(v: u32) -> Result<u8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u32> for u16 {
    type Error = TryFromIntError;
    fn try_from(v: u32) -> Result<u16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u32> for usize {
    type Error = TryFromIntError;
    fn try_from(v: u32) -> Result<usize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u64> for i8 {
    type Error = TryFromIntError;
    fn try_from(v: u64) -> Result<i8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u64> for i16 {
    type Error = TryFromIntError;
    fn try_from(v: u64) -> Result<i16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u64> for i32 {
    type Error = TryFromIntError;
    fn try_from(v: u64) -> Result<i32, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u64> for i64 {
    type Error = TryFromIntError;
    fn try_from(v: u64) -> Result<i64, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u64> for isize {
    type Error = TryFromIntError;
    fn try_from(v: u64) -> Result<isize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u64> for u8 {
    type Error = TryFromIntError;
    fn try_from(v: u64) -> Result<u8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u64> for u16 {
    type Error = TryFromIntError;
    fn try_from(v: u64) -> Result<u16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u64> for u32 {
    type Error = TryFromIntError;
    fn try_from(v: u64) -> Result<u32, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<u64> for usize {
    type Error = TryFromIntError;
    fn try_from(v: u64) -> Result<usize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<usize> for i8 {
    type Error = TryFromIntError;
    fn try_from(v: usize) -> Result<i8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<usize> for i16 {
    type Error = TryFromIntError;
    fn try_from(v: usize) -> Result<i16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<usize> for i32 {
    type Error = TryFromIntError;
    fn try_from(v: usize) -> Result<i32, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<usize> for i64 {
    type Error = TryFromIntError;
    fn try_from(v: usize) -> Result<i64, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<usize> for isize {
    type Error = TryFromIntError;
    fn try_from(v: usize) -> Result<isize, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<usize> for u8 {
    type Error = TryFromIntError;
    fn try_from(v: usize) -> Result<u8, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<usize> for u16 {
    type Error = TryFromIntError;
    fn try_from(v: usize) -> Result<u16, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<usize> for u32 {
    type Error = TryFromIntError;
    fn try_from(v: usize) -> Result<u32, TryFromIntError> {
        try_int(v)
    }
}

impl super::convert::TryFrom<usize> for u64 {
    type Error = TryFromIntError;
    fn try_from(v: usize) -> Result<u64, TryFromIntError> {
        try_int(v)
    }
}

// ---- G50: FromStr for f64 and f32 ----

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FloatErrorKind {
    Empty,
    Invalid,
}

/// Why a float didn't parse (rustc's messages and Debug).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParseFloatError {
    kind: FloatErrorKind,
}

impl fmt::Display for ParseFloatError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.pad(match self.kind {
            FloatErrorKind::Empty => "cannot parse float from empty string",
            FloatErrorKind::Invalid => "invalid float literal",
        })
    }
}

impl FromStr for f64 {
    type Err = ParseFloatError;
    fn from_str(s: &str) -> Result<f64, ParseFloatError> {
        match parse_float(s, 52, -1023, 0x7FF) {
            Ok(bits) => Ok(unsafe { ptr_read(&bits as *const u64 as *const f64) }),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for f32 {
    type Err = ParseFloatError;
    fn from_str(s: &str) -> Result<f32, ParseFloatError> {
        match parse_float(s, 23, -127, 0xFF) {
            Ok(bits) => {
                let b = bits as u32;
                Ok(unsafe { ptr_read(&b as *const u32 as *const f32) })
            }
            Err(e) => Err(e),
        }
    }
}

/// `b` is `t` (lowercase ASCII letters), ignoring case.
fn eq_ci(b: &[u8], t: &[u8]) -> bool {
    if b.len() != t.len() {
        return false;
    }
    for i in 0..b.len() {
        if (b[i] | 0x20) != t[i] {
            return false;
        }
    }
    true
}

/// core 1.97's dec2flt: its grammar (a sign; inf, infinity or nan in any
/// case; digits with at most one dot, at least one digit; an exponent
/// with at least one digit), and its exact value by core's slow path
/// (a big decimal shifted to binary, rounded half to even), which gives
/// the same bits as core's faster paths. The float's bits, by its
/// explicit mantissa bits, minimum exponent and infinite power.
fn parse_float(s: &str, mbits: u32, min_exp: i32, inf_power: i32) -> Result<u64, ParseFloatError> {
    let all = s.as_bytes();
    if all.len() == 0 {
        return Err(ParseFloatError { kind: FloatErrorKind::Empty });
    }
    let neg = all[0] == b'-';
    let b = if neg || all[0] == b'+' { &all[1..] } else { all };
    let sign: u64 = if neg { 1u64 << (mbits + if mbits == 52 { 11 } else { 8 }) } else { 0 };
    let inf = (inf_power as u64) << mbits;
    let invalid = ParseFloatError { kind: FloatErrorKind::Invalid };
    if b.len() == 0 {
        return Err(invalid);
    }
    // the grammar
    let n = b.len();
    let mut i = 0;
    let mut digits = 0;
    while i < n && b[i] >= b'0' && b[i] <= b'9' {
        i += 1;
        digits += 1;
    }
    if i < n && b[i] == b'.' {
        i += 1;
        while i < n && b[i] >= b'0' && b[i] <= b'9' {
            i += 1;
            digits += 1;
        }
    }
    let mut ok = digits > 0;
    if ok && i < n && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < n && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let e0 = i;
        while i < n && b[i] >= b'0' && b[i] <= b'9' {
            i += 1;
        }
        ok = i > e0;
    }
    if !ok || i != n {
        if eq_ci(b, b"inf") || eq_ci(b, b"infinity") {
            return Ok(sign | inf);
        }
        if eq_ci(b, b"nan") {
            return Ok(sign | inf | (1u64 << (mbits - 1)));
        }
        return Err(invalid);
    }
    // core's parse_long_mantissa
    let mut d = parse_decimal(b);
    if d.num_digits == 0 || d.decimal_point < -324 {
        return Ok(sign);
    } else if d.decimal_point >= 310 {
        return Ok(sign | inf);
    }
    let mut exp2: i32 = 0;
    while d.decimal_point > 0 {
        let sh = get_shift(d.decimal_point as usize);
        right_shift(&mut d, sh);
        if d.decimal_point < -2047 {
            return Ok(sign);
        }
        exp2 += sh as i32;
    }
    while d.decimal_point <= 0 {
        let sh = if d.decimal_point == 0 {
            let x = d.digits[0];
            if x >= 5 {
                break;
            }
            if x < 2 { 2 } else { 1 }
        } else {
            get_shift((-d.decimal_point) as usize)
        };
        left_shift(&mut d, sh);
        if d.decimal_point > 2047 {
            return Ok(sign | inf);
        }
        exp2 -= sh as i32;
    }
    exp2 -= 1;
    while min_exp + 1 > exp2 {
        let mut k = (min_exp + 1 - exp2) as usize;
        if k > 60 {
            k = 60;
        }
        right_shift(&mut d, k);
        exp2 += k as i32;
    }
    if exp2 - min_exp >= inf_power {
        return Ok(sign | inf);
    }
    left_shift(&mut d, mbits as usize + 1);
    let mut m = round(&d);
    if m >= (1u64 << (mbits + 1)) {
        right_shift(&mut d, 1);
        exp2 += 1;
        m = round(&d);
        if exp2 - min_exp >= inf_power {
            return Ok(sign | inf);
        }
    }
    let mut power2 = exp2 - min_exp;
    if m < (1u64 << mbits) {
        power2 -= 1;
    }
    m &= (1u64 << mbits) - 1;
    Ok(sign | ((power2 as u64) << mbits) | m)
}

/// core's dec2flt Decimal: up to 768 significant digits (more than any
/// float needs), the value `0.d1 d2 .. * 10^decimal_point`.
struct Decimal {
    num_digits: usize,
    decimal_point: i32,
    truncated: bool,
    digits: [u8; 768],
}

/// core's shift for a decimal point `n` places out (at most 60).
fn get_shift(n: usize) -> usize {
    if n < 19 { b"\x00\x03\x06\x09\x0d\x10\x13\x17\x1a\x1d\x21\x24\x27\x2b\x2e\x31\x35\x38\x3b"[n] as usize } else { 60 }
}

fn add_digit(d: &mut Decimal, digit: u8) {
    if d.num_digits < 768 {
        d.digits[d.num_digits] = digit;
    }
    d.num_digits += 1;
}

fn trim(d: &mut Decimal) {
    while d.num_digits != 0 && d.digits[d.num_digits - 1] == 0 {
        d.num_digits -= 1;
    }
}

/// core's parse_decimal, over bytes the grammar has checked.
fn parse_decimal(b: &[u8]) -> Decimal {
    let mut d = Decimal { num_digits: 0, decimal_point: 0, truncated: false, digits: [0u8; 768] };
    let n = b.len();
    let mut i = 0;
    while i < n && b[i] == b'0' {
        i += 1;
    }
    while i < n && b[i] >= b'0' && b[i] <= b'9' {
        add_digit(&mut d, b[i] - b'0');
        i += 1;
    }
    if i < n && b[i] == b'.' {
        i += 1;
        let first = i;
        if d.num_digits == 0 {
            while i < n && b[i] == b'0' {
                i += 1;
            }
        }
        while i < n && b[i] >= b'0' && b[i] <= b'9' {
            add_digit(&mut d, b[i] - b'0');
            i += 1;
        }
        d.decimal_point = first as i32 - i as i32;
    }
    if d.num_digits != 0 {
        let mut tz = 0;
        let mut k = i;
        while k > 0 {
            k -= 1;
            if b[k] == b'0' {
                tz += 1;
            } else if b[k] != b'.' {
                break;
            }
        }
        d.decimal_point += tz as i32;
        d.num_digits -= tz;
        d.decimal_point += d.num_digits as i32;
        if d.num_digits > 768 {
            d.truncated = true;
            d.num_digits = 768;
        }
    }
    if i < n && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        let mut neg = false;
        if i < n && (b[i] == b'-' || b[i] == b'+') {
            neg = b[i] == b'-';
            i += 1;
        }
        let mut e: i32 = 0;
        while i < n && b[i] >= b'0' && b[i] <= b'9' {
            if e < 0x10000 {
                e = 10 * e + (b[i] - b'0') as i32;
            }
            i += 1;
        }
        d.decimal_point += if neg { -e } else { e };
    }
    d
}

/// The integer part, rounded half to even (core's Decimal::round).
fn round(d: &Decimal) -> u64 {
    if d.num_digits == 0 || d.decimal_point < 0 {
        return 0;
    } else if d.decimal_point > 18 {
        return 0xFFFF_FFFF_FFFF_FFFF;
    }
    let dp = d.decimal_point as usize;
    let mut n: u64 = 0;
    for i in 0..dp {
        n *= 10;
        if i < d.num_digits {
            n += d.digits[i] as u64;
        }
    }
    let mut up = false;
    if dp < d.num_digits {
        up = d.digits[dp] >= 5;
        if d.digits[dp] == 5 && dp + 1 == d.num_digits {
            up = d.truncated || (dp != 0 && (d.digits[dp - 1] & 1) != 0);
        }
    }
    if up { n + 1 } else { n }
}

/// How many digits a left shift adds (core's, by its tables: each
/// shift's digit count and offset into the digits of 5^1, 5^2 .. 5^60).
fn new_digits(d: &Decimal, shift: usize) -> usize {
    let t: &[u8] = b"\x00\x00\x00\x08\x01\x08\x03\x08\x06\x10\x09\x10\x0d\x10\x12\x18\x17\x18\x1d\x18\x24\x20\x2b\x20\x33\x20\x3c\x20\x46\x28\x50\x28\x5b\x28\x67\x30\x73\x30\x80\x30\x8e\x38\x9c\x38\xab\x38\xbb\x38\xcc\x40\xdd\x40\xef\x40\x02\x49\x15\x49\x29\x49\x3e\x51\x53\x51\x69\x51\x80\x51\x98\x59\xb0\x59\xc9\x59\xe3\x61\xfd\x61\x18\x62\x34\x6a\x50\x6a\x6d\x6a\x8b\x6a\xaa\x72\xc9\x72\xe9\x72\x0a\x7b\x2b\x7b\x4d\x7b\x70\x83\x93\x83\xb7\x83\xdc\x83\x02\x8c\x28\x8c\x4f\x8c\x77\x94\x9f\x94\xc8\x94\xf2\x9c\x1c\x05\x1c\x05\x1c\x05\x1c\x05";
    let p5: &[u8] = b"\x05\x02\x05\x01\x02\x05\x06\x02\x05\x03\x01\x02\x05\x01\x05\x06\x02\x05\x07\x08\x01\x02\x05\x03\x09\x00\x06\x02\x05\x01\x09\x05\x03\x01\x02\x05\x09\x07\x06\x05\x06\x02\x05\x04\x08\x08\x02\x08\x01\x02\x05\x02\x04\x04\x01\x04\x00\x06\x02\x05\x01\x02\x02\x00\x07\x00\x03\x01\x02\x05\x06\x01\x00\x03\x05\x01\x05\x06\x02\x05\x03\x00\x05\x01\x07\x05\x07\x08\x01\x02\x05\x01\x05\x02\x05\x08\x07\x08\x09\x00\x06\x02\x05\x07\x06\x02\x09\x03\x09\x04\x05\x03\x01\x02\x05\x03\x08\x01\x04\x06\x09\x07\x02\x06\x05\x06\x02\x05\x01\x09\x00\x07\x03\x04\x08\x06\x03\x02\x08\x01\x02\x05\x09\x05\x03\x06\x07\x04\x03\x01\x06\x04\x00\x06\x02\x05\x04\x07\x06\x08\x03\x07\x01\x05\x08\x02\x00\x03\x01\x02\x05\x02\x03\x08\x04\x01\x08\x05\x07\x09\x01\x00\x01\x05\x06\x02\x05\x01\x01\x09\x02\x00\x09\x02\x08\x09\x05\x05\x00\x07\x08\x01\x02\x05\x05\x09\x06\x00\x04\x06\x04\x04\x07\x07\x05\x03\x09\x00\x06\x02\x05\x02\x09\x08\x00\x02\x03\x02\x02\x03\x08\x07\x06\x09\x05\x03\x01\x02\x05\x01\x04\x09\x00\x01\x01\x06\x01\x01\x09\x03\x08\x04\x07\x06\x05\x06\x02\x05\x07\x04\x05\x00\x05\x08\x00\x05\x09\x06\x09\x02\x03\x08\x02\x08\x01\x02\x05\x03\x07\x02\x05\x02\x09\x00\x02\x09\x08\x04\x06\x01\x09\x01\x04\x00\x06\x02\x05\x01\x08\x06\x02\x06\x04\x05\x01\x04\x09\x02\x03\x00\x09\x05\x07\x00\x03\x01\x02\x05\x09\x03\x01\x03\x02\x02\x05\x07\x04\x06\x01\x05\x04\x07\x08\x05\x01\x05\x06\x02\x05\x04\x06\x05\x06\x06\x01\x02\x08\x07\x03\x00\x07\x07\x03\x09\x02\x05\x07\x08\x01\x02\x05\x02\x03\x02\x08\x03\x00\x06\x04\x03\x06\x05\x03\x08\x06\x09\x06\x02\x08\x09\x00\x06\x02\x05\x01\x01\x06\x04\x01\x05\x03\x02\x01\x08\x02\x06\x09\x03\x04\x08\x01\x04\x04\x05\x03\x01\x02\x05\x05\x08\x02\x00\x07\x06\x06\x00\x09\x01\x03\x04\x06\x07\x04\x00\x07\x02\x02\x06\x05\x06\x02\x05\x02\x09\x01\x00\x03\x08\x03\x00\x04\x05\x06\x07\x03\x03\x07\x00\x03\x06\x01\x03\x02\x08\x01\x02\x05\x01\x04\x05\x05\x01\x09\x01\x05\x02\x02\x08\x03\x06\x06\x08\x05\x01\x08\x00\x06\x06\x04\x00\x06\x02\x05\x07\x02\x07\x05\x09\x05\x07\x06\x01\x04\x01\x08\x03\x04\x02\x05\x09\x00\x03\x03\x02\x00\x03\x01\x02\x05\x03\x06\x03\x07\x09\x07\x08\x08\x00\x07\x00\x09\x01\x07\x01\x02\x09\x05\x01\x06\x06\x00\x01\x05\x06\x02\x05\x01\x08\x01\x08\x09\x08\x09\x04\x00\x03\x05\x04\x05\x08\x05\x06\x04\x07\x05\x08\x03\x00\x00\x07\x08\x01\x02\x05\x09\x00\x09\x04\x09\x04\x07\x00\x01\x07\x07\x02\x09\x02\x08\x02\x03\x07\x09\x01\x05\x00\x03\x09\x00\x06\x02\x05\x04\x05\x04\x07\x04\x07\x03\x05\x00\x08\x08\x06\x04\x06\x04\x01\x01\x08\x09\x05\x07\x05\x01\x09\x05\x03\x01\x02\x05\x02\x02\x07\x03\x07\x03\x06\x07\x05\x04\x04\x03\x02\x03\x02\x00\x05\x09\x04\x07\x08\x07\x05\x09\x07\x06\x05\x06\x02\x05\x01\x01\x03\x06\x08\x06\x08\x03\x07\x07\x02\x01\x06\x01\x06\x00\x02\x09\x07\x03\x09\x03\x07\x09\x08\x08\x02\x08\x01\x02\x05\x05\x06\x08\x04\x03\x04\x01\x08\x08\x06\x00\x08\x00\x08\x00\x01\x04\x08\x06\x09\x06\x08\x09\x09\x04\x01\x04\x00\x06\x02\x05\x02\x08\x04\x02\x01\x07\x00\x09\x04\x03\x00\x04\x00\x04\x00\x00\x07\x04\x03\x04\x08\x04\x04\x09\x07\x00\x07\x00\x03\x01\x02\x05\x01\x04\x02\x01\x00\x08\x05\x04\x07\x01\x05\x02\x00\x02\x00\x00\x03\x07\x01\x07\x04\x02\x02\x04\x08\x05\x03\x05\x01\x05\x06\x02\x05\x07\x01\x00\x05\x04\x02\x07\x03\x05\x07\x06\x00\x01\x00\x00\x01\x08\x05\x08\x07\x01\x01\x02\x04\x02\x06\x07\x05\x07\x08\x01\x02\x05\x03\x05\x05\x02\x07\x01\x03\x06\x07\x08\x08\x00\x00\x05\x00\x00\x09\x02\x09\x03\x05\x05\x06\x02\x01\x03\x03\x07\x08\x09\x00\x06\x02\x05\x01\x07\x07\x06\x03\x05\x06\x08\x03\x09\x04\x00\x00\x02\x05\x00\x04\x06\x04\x06\x07\x07\x08\x01\x00\x06\x06\x08\x09\x04\x05\x03\x01\x02\x05\x08\x08\x08\x01\x07\x08\x04\x01\x09\x07\x00\x00\x01\x02\x05\x02\x03\x02\x03\x03\x08\x09\x00\x05\x03\x03\x04\x04\x07\x02\x06\x05\x06\x02\x05\x04\x04\x04\x00\x08\x09\x02\x00\x09\x08\x05\x00\x00\x06\x02\x06\x01\x06\x01\x06\x09\x04\x05\x02\x06\x06\x07\x02\x03\x06\x03\x02\x08\x01\x02\x05\x02\x02\x02\x00\x04\x04\x06\x00\x04\x09\x02\x05\x00\x03\x01\x03\x00\x08\x00\x08\x04\x07\x02\x06\x03\x03\x03\x06\x01\x08\x01\x06\x04\x00\x06\x02\x05\x01\x01\x01\x00\x02\x02\x03\x00\x02\x04\x06\x02\x05\x01\x05\x06\x05\x04\x00\x04\x02\x03\x06\x03\x01\x06\x06\x08\x00\x09\x00\x08\x02\x00\x03\x01\x02\x05\x05\x05\x05\x01\x01\x01\x05\x01\x02\x03\x01\x02\x05\x07\x08\x02\x07\x00\x02\x01\x01\x08\x01\x05\x08\x03\x04\x00\x04\x05\x04\x01\x00\x01\x05\x06\x02\x05\x02\x07\x07\x05\x05\x05\x07\x05\x06\x01\x05\x06\x02\x08\x09\x01\x03\x05\x01\x00\x05\x09\x00\x07\x09\x01\x07\x00\x02\x02\x07\x00\x05\x00\x07\x08\x01\x02\x05\x01\x03\x08\x07\x07\x07\x08\x07\x08\x00\x07\x08\x01\x04\x04\x05\x06\x07\x05\x05\x02\x09\x05\x03\x09\x05\x08\x05\x01\x01\x03\x05\x02\x05\x03\x09\x00\x06\x02\x05\x06\x09\x03\x08\x08\x09\x03\x09\x00\x03\x09\x00\x07\x02\x02\x08\x03\x07\x07\x06\x04\x07\x06\x09\x07\x09\x02\x05\x05\x06\x07\x06\x02\x06\x09\x05\x03\x01\x02\x05\x03\x04\x06\x09\x04\x04\x06\x09\x05\x01\x09\x05\x03\x06\x01\x04\x01\x08\x08\x08\x02\x03\x08\x04\x08\x09\x06\x02\x07\x08\x03\x08\x01\x03\x04\x07\x06\x05\x06\x02\x05\x01\x07\x03\x04\x07\x02\x03\x04\x07\x05\x09\x07\x06\x08\x00\x07\x00\x09\x04\x04\x01\x01\x09\x02\x04\x04\x08\x01\x03\x09\x01\x09\x00\x06\x07\x03\x08\x02\x08\x01\x02\x05\x08\x06\x07\x03\x06\x01\x07\x03\x07\x09\x08\x08\x04\x00\x03\x05\x04\x07\x02\x00\x05\x09\x06\x02\x02\x04\x00\x06\x09\x05\x09\x05\x03\x03\x06\x09\x01\x04\x00\x06\x02\x05";
    let xa = t[2 * shift] as usize | (t[2 * shift + 1] as usize) << 8;
    let xb = t[2 * shift + 2] as usize | (t[2 * shift + 3] as usize) << 8;
    let nd = xa >> 11;
    let a = xa & 0x7FF;
    let b = xb & 0x7FF;
    for i in 0..b - a {
        if i >= d.num_digits {
            return nd - 1;
        }
        let p = p5[a + i];
        if d.digits[i] < p {
            return nd - 1;
        } else if d.digits[i] > p {
            return nd;
        }
    }
    nd
}

fn left_shift(d: &mut Decimal, shift: usize) {
    if d.num_digits == 0 {
        return;
    }
    let extra = new_digits(d, shift);
    let mut r = d.num_digits;
    let mut w = d.num_digits + extra;
    let mut n: u64 = 0;
    while r != 0 {
        r -= 1;
        w -= 1;
        n += (d.digits[r] as u64) << shift;
        let q = n / 10;
        let rem = n - 10 * q;
        if w < 768 {
            d.digits[w] = rem as u8;
        } else if rem > 0 {
            d.truncated = true;
        }
        n = q;
    }
    while n > 0 {
        w -= 1;
        let q = n / 10;
        let rem = n - 10 * q;
        if w < 768 {
            d.digits[w] = rem as u8;
        } else if rem > 0 {
            d.truncated = true;
        }
        n = q;
    }
    d.num_digits += extra;
    if d.num_digits > 768 {
        d.num_digits = 768;
    }
    d.decimal_point += extra as i32;
    trim(d);
}

fn right_shift(d: &mut Decimal, shift: usize) {
    let mut r = 0;
    let mut w = 0;
    let mut n: u64 = 0;
    while (n >> shift) == 0 {
        if r < d.num_digits {
            n = 10 * n + d.digits[r] as u64;
            r += 1;
        } else if n == 0 {
            return;
        } else {
            while (n >> shift) == 0 {
                n *= 10;
                r += 1;
            }
            break;
        }
    }
    d.decimal_point -= r as i32 - 1;
    if d.decimal_point < -2047 {
        d.num_digits = 0;
        d.decimal_point = 0;
        d.truncated = false;
        return;
    }
    let mask = (1u64 << shift) - 1;
    while r < d.num_digits {
        let nd = (n >> shift) as u8;
        n = 10 * (n & mask) + d.digits[r] as u64;
        r += 1;
        d.digits[w] = nd;
        w += 1;
    }
    while n > 0 {
        let nd = (n >> shift) as u8;
        n = 10 * (n & mask);
        if w < 768 {
            d.digits[w] = nd;
            w += 1;
        } else if nd > 0 {
            d.truncated = true;
        }
    }
    d.num_digits = w;
    trim(d);
}

// ---- G172: std::num::Wrapping ----

/// core's `Wrapping<T>`: arithmetic that wraps. The ops are one generic
/// impl each over IntExt (core has one per integer type, by macro); Debug
/// and Display are T's own, as core's (transparent).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub struct Wrapping<T>(pub T);

impl<T: fmt::Debug> fmt::Debug for Wrapping<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl<T: fmt::Display> fmt::Display for Wrapping<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl<T: IntExt> super::ops::Add for Wrapping<T> {
    type Output = Wrapping<T>;
    fn add(self, other: Wrapping<T>) -> Wrapping<T> {
        Wrapping(self.0.wrapping_add(other.0))
    }
}

impl<T: IntExt> super::ops::Sub for Wrapping<T> {
    type Output = Wrapping<T>;
    fn sub(self, other: Wrapping<T>) -> Wrapping<T> {
        Wrapping(self.0.wrapping_sub(other.0))
    }
}

impl<T: IntExt> super::ops::Mul for Wrapping<T> {
    type Output = Wrapping<T>;
    fn mul(self, other: Wrapping<T>) -> Wrapping<T> {
        Wrapping(self.0.wrapping_mul(other.0))
    }
}

impl<T: IntExt + Copy> super::ops::AddAssign for Wrapping<T> {
    fn add_assign(&mut self, other: Wrapping<T>) {
        self.0 = self.0.wrapping_add(other.0);
    }
}

impl<T: IntExt + Copy> super::ops::SubAssign for Wrapping<T> {
    fn sub_assign(&mut self, other: Wrapping<T>) {
        self.0 = self.0.wrapping_sub(other.0);
    }
}

impl<T: IntExt + Copy> super::ops::MulAssign for Wrapping<T> {
    fn mul_assign(&mut self, other: Wrapping<T>) {
        self.0 = self.0.wrapping_mul(other.0);
    }
}

impl<T: IntExt> super::ops::Neg for Wrapping<T> {
    type Output = Wrapping<T>;
    fn neg(self) -> Wrapping<T> {
        Wrapping(self.0.wrapping_neg())
    }
}
