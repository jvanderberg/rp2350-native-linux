//! Host-only impls of core traits: what rsc provides as compiler-known
//! formatting (Display/Debug of String, Vec, Box) and Option's Default.

use crate::boxed::Box;
use crate::option::Option;
use crate::string::String;
use crate::vec::Vec;
use core::fmt;

impl fmt::Display for String {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}

impl fmt::Debug for String {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl<T: fmt::Debug> fmt::Debug for Vec<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_slice(), f)
    }
}

impl<T: fmt::Display> fmt::Display for Box<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(core::ops::Deref::deref(self), f)
    }
}

impl<T: fmt::Debug> fmt::Debug for Box<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(core::ops::Deref::deref(self), f)
    }
}

impl<T> Default for Option<T> {
    fn default() -> Option<T> {
        Option::None
    }
}
