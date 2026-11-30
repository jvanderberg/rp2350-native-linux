//! `std::error` (plan 3.4; A's gap21-error draft): the Error trait,
//! `Box<dyn Error>`'s From impls (alloc's boxed/convert.rs), and Error for
//! std's own error types. rsc-only, as fmt.rs is: std-lite's Box is
//! `T: Sized` under rustc, so the host build has no `Box<dyn Error>`.
//!
//! rsc erases auto traits in a dyn (`dyn Error + Send + Sync` is `dyn
//! Error`), so core's three `+ Send + Sync` From impls are the plain ones
//! (each would be E0119 beside its twin); they serve both types.
//! Left out: `description`/`cause` (deprecated), `provide` (unstable),
//! `downcast_ref`/`is`/`downcast` (TypeId), `Error for Box<T>`, and, until
//! lazy impls, Error for std's rarer errors (ParseBoolError,
//! ParseCharError, CharTryFromError, TryFromCharError, fmt::Error,
//! BorrowError, BorrowMutError: E0277).

use super::boxed::Box;
use super::convert::From;
use super::fmt;
use super::option::Option::{self, None};
use super::string::String;

pub trait Error: fmt::Debug + fmt::Display {
    /// The lower-level cause (core's default: none).
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        None
    }
}

/// `?` from any error into a `Box<dyn Error>`.
impl<'a, E: Error + 'a> From<E> for Box<dyn Error + 'a> {
    fn from(err: E) -> Box<dyn Error + 'a> {
        Box::new(err)
    }
}

/// `Err("negative".into())`, `Err(format!(..).into())`: core's private
/// StringError. Display is the text and Debug the String's (quoted), so
/// main prints `Error: "negative"`.
struct StringError(String);

impl fmt::Display for StringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl fmt::Debug for StringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl Error for StringError {}

impl<'a> From<String> for Box<dyn Error + 'a> {
    fn from(err: String) -> Box<dyn Error + 'a> {
        Box::new(StringError(err))
    }
}

impl<'a, 'b> From<&'b str> for Box<dyn Error + 'a> {
    fn from(err: &'b str) -> Box<dyn Error + 'a> {
        Box::new(StringError(String::from(err)))
    }
}

// Error for std's usual `?` sources: empty impls, a header each.
impl Error for super::num::ParseIntError {}
impl Error for super::num::ParseFloatError {}
impl Error for super::num::TryFromIntError {}
impl Error for super::io::Error {}
impl Error for super::str::Utf8Error {}
impl Error for super::string::FromUtf8Error {}
impl Error for super::env::VarError {}
