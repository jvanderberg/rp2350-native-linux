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
use super::convert::{From, Into};
use super::io::ErrorKind;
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

/// G156: io::Error's `new` and `other` (std's Custom repr; here io.rs's
/// keeps the error's rendered text, so not `get_ref`, `into_inner` or the
/// inner error's `source()`).
impl super::io::Error {
    pub fn new<E: Into<Box<dyn Error + Send + Sync>>>(kind: ErrorKind, error: E) -> super::io::Error {
        custom(kind, error.into())
    }

    pub fn other<E: Into<Box<dyn Error + Send + Sync>>>(error: E) -> super::io::Error {
        custom(ErrorKind::Other, error.into())
    }
}

fn custom(kind: ErrorKind, e: Box<dyn Error + Send + Sync>) -> super::io::Error {
    super::io::Error::custom(kind, format!("{}", e), format!("{:?}", e), format!("{:#?}", e))
}

// Error for std's usual `?` sources: empty impls, a header each.
impl Error for super::num::ParseIntError {}
impl Error for super::num::ParseFloatError {}
impl Error for super::num::TryFromIntError {}
impl Error for super::io::Error {}
impl Error for super::str::Utf8Error {}
impl Error for super::string::FromUtf8Error {}
impl Error for super::env::VarError {}
impl<T> Error for super::sync::mpsc::SendError<T> {}
impl<T> Error for super::sync::mpsc::TrySendError<T> {}
impl Error for super::sync::mpsc::RecvError {}
impl Error for super::sync::mpsc::TryRecvError {}
impl Error for super::sync::mpsc::RecvTimeoutError {}
impl<T> Error for super::sync::PoisonError<T> {}
impl<T> Error for super::sync::TryLockError<T> {}
