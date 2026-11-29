//! `std::char`: core's free functions.

use super::intrinsics::char_from_u32_unchecked;
use super::option::Option;
use super::str::CharExt;

// G14: no MAX or REPLACEMENT_CHARACTER yet (std.rmeta has no consts).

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
