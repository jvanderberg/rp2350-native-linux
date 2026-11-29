//! `std::env` (docs/rsc-m6-plan.md 3.5.4): the program's arguments, from
//! librsrt's argv (3.5.1).

use super::intrinsics::{rs_arg, rs_args_len, slice_from_raw_parts, str_from_utf8_unchecked};
use super::iter::{DoubleEndedIterator, ExactSizeIterator, Iterator};
use super::option::Option::{self, None, Some};
use super::str::is_utf8;
use super::string::String;

/// `args()`: each argument as a String, argv[0] first.
pub struct Args {
    front: usize,
    back: usize,
}

pub fn args() -> Args {
    Args { front: 0, back: rs_args_len() }
}

/// argv[i]; one that isn't UTF-8 panics, as rustc's (which shows it as
/// an OsString's Debug: here, the bytes past ASCII as `\xNN`).
fn arg(i: usize) -> String {
    let mut len = 0;
    // G24: no `&mut` to `*mut` coercion at a call, so the cast is explicit
    let p = unsafe { rs_arg(i, &mut len as *mut usize) };
    let b = unsafe { slice_from_raw_parts(p, len) };
    if !is_utf8(b) {
        let mut s = String::from("\"");
        let mut k = 0;
        while k < b.len() {
            let c = b[k];
            if c == b'"' || c == b'\\' {
                s.push('\\');
                s.push(c as char);
            } else if c >= 0x20 && c < 0x7F {
                s.push(c as char);
            } else {
                s.push_str(&format!("\\x{:02X}", c));
            }
            k += 1;
        }
        s.push('"');
        panic!("called `Result::unwrap()` on an `Err` value: {}", s);
    }
    String::from(unsafe { str_from_utf8_unchecked(b) })
}

impl Iterator for Args {
    type Item = String;
    fn next(&mut self) -> Option<String> {
        if self.front == self.back {
            return None;
        }
        self.front += 1;
        Some(arg(self.front - 1))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.back - self.front, Some(self.back - self.front))
    }
}

impl DoubleEndedIterator for Args {
    fn next_back(&mut self) -> Option<String> {
        if self.front == self.back {
            return None;
        }
        self.back -= 1;
        Some(arg(self.back))
    }
}

impl ExactSizeIterator for Args {}
