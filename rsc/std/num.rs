//! `std::num`: the error of parsing an integer (`str::parse`,
//! `FromStr::from_str`), and FromStr for the integer types, through one
//! digit loop.

use super::fmt;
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
