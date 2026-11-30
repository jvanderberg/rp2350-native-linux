//! `std::char`: core's free functions.

use super::fmt;
use super::intrinsics::char_from_u32_unchecked;
use super::iter::Iterator;
use super::option::Option::{self, None, Some};
use super::result::Result::{self, Err, Ok};
use super::str::{CharExt, FromStr, StrExt};

/// The highest scalar value, U+10FFFF (core's `char::MAX`).
pub const MAX: char = '\u{10FFFF}';

/// U+FFFD, decoding's stand-in for an invalid sequence.
pub const REPLACEMENT_CHARACTER: char = '\u{FFFD}';

/// `char::from_digit`'s (its radix panic included).
pub fn from_digit(num: u32, radix: u32) -> Option<char> {
    <char as CharExt>::from_digit(num, radix)
}

/// A scalar value: below the surrogates, or above them to U+10FFFF.
pub fn from_u32(i: u32) -> Option<char> {
    <char as CharExt>::from_u32(i)
}

/// # Safety
/// `i` must be a scalar value (as `from_u32` checks).
pub unsafe fn from_u32_unchecked(i: u32) -> char {
    unsafe { char_from_u32_unchecked(i) }
}

// ---- G50: FromStr for char ----

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CharErrorKind {
    EmptyString,
    TooManyChars,
}

/// Why a char didn't parse: core's (Debug `ParseCharError { kind: .. }`,
/// its messages, padded as a str's).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParseCharError {
    kind: CharErrorKind,
}

impl fmt::Display for ParseCharError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.pad(match self.kind {
            CharErrorKind::EmptyString => "cannot parse char from empty string",
            CharErrorKind::TooManyChars => "too many characters in string",
        })
    }
}

/// core's: exactly one char.
impl FromStr for char {
    type Err = ParseCharError;
    fn from_str(s: &str) -> Result<char, ParseCharError> {
        let mut it = StrExt::chars(s);
        match (it.next(), it.next()) {
            (None, _) => Err(ParseCharError { kind: CharErrorKind::EmptyString }),
            (Some(c), None) => Ok(c),
            _ => Err(ParseCharError { kind: CharErrorKind::TooManyChars }),
        }
    }
}

// ---- G85: TryFrom for and from char (core's errors and messages) ----

/// `char::try_from(u32)`'s: not a scalar value.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CharTryFromError(());

impl fmt::Display for CharTryFromError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad("converted integer out of range for `char`")
    }
}

/// `u8::try_from(char)`'s and `u16`'s: the code point doesn't fit.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TryFromCharError(());

impl fmt::Display for TryFromCharError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad("unicode code point out of range")
    }
}

impl super::convert::TryFrom<u32> for char {
    type Error = CharTryFromError;
    fn try_from(i: u32) -> Result<char, CharTryFromError> {
        match <char as CharExt>::from_u32(i) {
            Some(c) => Ok(c),
            None => Err(CharTryFromError(())),
        }
    }
}

impl super::convert::TryFrom<char> for u8 {
    type Error = TryFromCharError;
    fn try_from(c: char) -> Result<u8, TryFromCharError> {
        let i = c as u32;
        if i <= 0xFF { Ok(i as u8) } else { Err(TryFromCharError(())) }
    }
}

impl super::convert::TryFrom<char> for u16 {
    type Error = TryFromCharError;
    fn try_from(c: char) -> Result<u16, TryFromCharError> {
        let i = c as u32;
        if i <= 0xFFFF { Ok(i as u16) } else { Err(TryFromCharError(())) }
    }
}
