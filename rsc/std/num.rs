//! `std::num`: the error of parsing an integer (`str::parse`,
//! `FromStr::from_str`), and FromStr for the integer types, through one
//! digit loop.

use super::fmt;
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

/// `s` in decimal, as the bits of an integer type whose largest value is
/// `max` (and smallest `-(max + 1)` when `signed`), two's complement. As
/// rustc's: a sign alone is an invalid digit, `-` only when `signed`, and
/// the digits left to right, the first bad digit or overflow reported.
fn parse_int(s: &str, signed: bool, max: u64) -> Result<u64, ParseIntError> {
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
        if c < b'0' || c > b'9' {
            return Err(err(IntErrorKind::InvalidDigit));
        }
        let d = (c - b'0') as u64;
        if acc > (limit - d) / 10 {
            return Err(err(if neg { IntErrorKind::NegOverflow } else { IntErrorKind::PosOverflow }));
        }
        acc = acc * 10 + d;
    }
    Ok(if neg && acc != 0 { !acc + 1 } else { acc })
}

impl FromStr for i8 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<i8, ParseIntError> {
        match parse_int(s, true, i8::MAX as u64) {
            Ok(v) => Ok(v as i8),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for i16 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<i16, ParseIntError> {
        match parse_int(s, true, i16::MAX as u64) {
            Ok(v) => Ok(v as i16),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for i32 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<i32, ParseIntError> {
        match parse_int(s, true, i32::MAX as u64) {
            Ok(v) => Ok(v as i32),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for i64 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<i64, ParseIntError> {
        match parse_int(s, true, i64::MAX as u64) {
            Ok(v) => Ok(v as i64),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for isize {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<isize, ParseIntError> {
        match parse_int(s, true, isize::MAX as u64) {
            Ok(v) => Ok(v as isize),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for u8 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<u8, ParseIntError> {
        match parse_int(s, false, u8::MAX as u64) {
            Ok(v) => Ok(v as u8),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for u16 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<u16, ParseIntError> {
        match parse_int(s, false, u16::MAX as u64) {
            Ok(v) => Ok(v as u16),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for u32 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<u32, ParseIntError> {
        match parse_int(s, false, u32::MAX as u64) {
            Ok(v) => Ok(v as u32),
            Err(e) => Err(e),
        }
    }
}

impl FromStr for u64 {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<u64, ParseIntError> {
        parse_int(s, false, u64::MAX)
    }
}

impl FromStr for usize {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<usize, ParseIntError> {
        match parse_int(s, false, usize::MAX as u64) {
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
    fn __rsc_raw(self) -> u64;
    fn __rsc_from_raw(r: u64) -> Self;
    fn __rsc_unsigned(r: u64) -> Self::Unsigned;
    fn __rsc_shape() -> u32;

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
}

/// The unsigned types' own.
pub trait UnsignedExt: IntExt {
    fn is_power_of_two(self) -> bool {
        let x = self.__rsc_raw();
        x != 0 && x & (x - 1) == 0
    }
}

fn bits_of<T>() -> u32 {
    (super::intrinsics::size_of::<T>() * 8) as u32
}

impl IntExt for i8 {
    type Unsigned = u8;
    fn __rsc_raw(self) -> u64 { self as i64 as u64 }
    fn __rsc_from_raw(r: u64) -> i8 { r as i8 }
    fn __rsc_unsigned(r: u64) -> u8 { r as u8 }
    fn __rsc_shape() -> u32 { 8 | 256 }
}

impl IntExt for i16 {
    type Unsigned = u16;
    fn __rsc_raw(self) -> u64 { self as i64 as u64 }
    fn __rsc_from_raw(r: u64) -> i16 { r as i16 }
    fn __rsc_unsigned(r: u64) -> u16 { r as u16 }
    fn __rsc_shape() -> u32 { 16 | 256 }
}

impl IntExt for i32 {
    type Unsigned = u32;
    fn __rsc_raw(self) -> u64 { self as i64 as u64 }
    fn __rsc_from_raw(r: u64) -> i32 { r as i32 }
    fn __rsc_unsigned(r: u64) -> u32 { r as u32 }
    fn __rsc_shape() -> u32 { 32 | 256 }
}

impl IntExt for i64 {
    type Unsigned = u64;
    fn __rsc_raw(self) -> u64 { self as u64 }
    fn __rsc_from_raw(r: u64) -> i64 { r as i64 }
    fn __rsc_unsigned(r: u64) -> u64 { r }
    fn __rsc_shape() -> u32 { 64 | 256 }
}

impl IntExt for isize {
    type Unsigned = usize;
    fn __rsc_raw(self) -> u64 { self as i64 as u64 }
    fn __rsc_from_raw(r: u64) -> isize { r as isize }
    fn __rsc_unsigned(r: u64) -> usize { r as usize }
    fn __rsc_shape() -> u32 { bits_of::<isize>() | 256 }
}

impl IntExt for u8 {
    type Unsigned = u8;
    fn __rsc_raw(self) -> u64 { self as u64 }
    fn __rsc_from_raw(r: u64) -> u8 { r as u8 }
    fn __rsc_unsigned(r: u64) -> u8 { r as u8 }
    fn __rsc_shape() -> u32 { 8 }
}

impl IntExt for u16 {
    type Unsigned = u16;
    fn __rsc_raw(self) -> u64 { self as u64 }
    fn __rsc_from_raw(r: u64) -> u16 { r as u16 }
    fn __rsc_unsigned(r: u64) -> u16 { r as u16 }
    fn __rsc_shape() -> u32 { 16 }
}

impl IntExt for u32 {
    type Unsigned = u32;
    fn __rsc_raw(self) -> u64 { self as u64 }
    fn __rsc_from_raw(r: u64) -> u32 { r as u32 }
    fn __rsc_unsigned(r: u64) -> u32 { r as u32 }
    fn __rsc_shape() -> u32 { 32 }
}

impl IntExt for u64 {
    type Unsigned = u64;
    fn __rsc_raw(self) -> u64 { self }
    fn __rsc_from_raw(r: u64) -> u64 { r }
    fn __rsc_unsigned(r: u64) -> u64 { r }
    fn __rsc_shape() -> u32 { 64 }
}

impl IntExt for usize {
    type Unsigned = usize;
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
}
