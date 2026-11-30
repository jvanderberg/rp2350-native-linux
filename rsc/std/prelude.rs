//! What every crate sees without a `use` (with the compiler's own:
//! primitives, `Copy`, `Sized`, the built-in macros).

pub use super::boxed::Box;
// (AsRef and AsMut stay in std::convert, imported by path, until G121: in
// the prelude rsc took `opt.as_ref()` for the trait's method over Option's
// inherent one.)
pub use super::convert::{TryFrom, TryInto};
pub use super::iter::{DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, IntoIterator, Iterator};
pub use super::mem::drop;
pub use super::num::{FloatExt, IntExt, SignedExt, UnsignedExt};
pub use super::option::Option::{self, None, Some};
pub use super::ptr::PtrExt;
pub use super::result::Result::{self, Err, Ok};
pub use super::slice::{SliceCloneExt, SliceConcatExt, SliceCopyExt, SliceEqExt, SliceExt, SliceOrdExt, SlicePartialOrdExt, StrJoinExt};
pub use super::str::{CharExt, SliceAsciiExt, StrExt, U8Ext};
pub use super::string::{String, ToString};
pub use super::vec::Vec;
