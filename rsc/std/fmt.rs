//! `std::fmt`'s source part: the `Write` trait and String's impl. These
//! items join the compiler-built std::fmt (Formatter, Error, Result,
//! Display, Debug), so `Result` here is `fmt::Result`. rsc-only: the host
//! build's fmt is core's (and host/impls.rs has String's Write there).
//! No `write_fmt`: rsc has no `fmt::Arguments` to give it a signature;
//! `write!` / `writeln!` are compiler-known and never call it.

use super::default::Default;
use super::intrinsics::{align_of, rs_alloc, slice_from_raw_parts, slice_from_raw_parts_mut, str_from_utf8_unchecked};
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

// ---- rsc-only impls of core traits ----
//
// core's own impls that rsc's compiler-built trait modules don't have.
// They are here because fmt.rs is the one std file the host build doesn't
// compile (there, core has them; host/impls.rs is the reverse).

/// `&[]` and `&mut []`, as core's.
impl<'a, T> Default for &'a [T] {
    // rsc gaps: `-> Self` here is E0106 (Self's lifetime read as
    // elided), and `&[]` isn't promoted to 'static (E0515); so the empty
    // slice is made from Vec::new's dangling pointer.
    fn default() -> &'a [T] {
        unsafe { slice_from_raw_parts(rs_alloc(0, align_of::<T>()) as *const T, 0) }
    }
}

impl<'a, T> Default for &'a mut [T] {
    fn default() -> &'a mut [T] {
        unsafe { slice_from_raw_parts_mut(rs_alloc(0, align_of::<T>()) as *mut T, 0) }
    }
}
