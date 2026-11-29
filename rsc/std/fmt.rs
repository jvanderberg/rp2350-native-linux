//! `std::fmt`'s source part: the `Write` trait and String's impl. These
//! items join the compiler-built std::fmt (Formatter, Error, Result,
//! Display, Debug), so `Result` here is `fmt::Result`. rsc-only: the host
//! build's fmt is core's (and host/impls.rs has String's Write there).
//! No `write_fmt`: rsc has no `fmt::Arguments` to give it a signature;
//! `write!` / `writeln!` are compiler-known and never call it.

use super::intrinsics::str_from_utf8_unchecked;
use super::result::Result::Ok;
use super::string::{encode_utf8, String};

pub trait Write {
    fn write_str(&mut self, s: &str) -> Result;

    /// core's default: `c`'s UTF-8 through `write_str`.
    fn write_char(&mut self, c: char) -> Result {
        let mut b = [0u8; 4];
        let n = encode_utf8(c as u32, &mut b);
        self.write_str(unsafe { str_from_utf8_unchecked(&b[..n]) })
    }
}

impl Write for String {
    fn write_str(&mut self, s: &str) -> Result {
        self.push_str(s);
        Ok(())
    }

    fn write_char(&mut self, c: char) -> Result {
        self.push(c);
        Ok(())
    }
}
