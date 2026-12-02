//! What every crate sees without a `use` (with the compiler's own:
//! primitives, `Copy`, `Sized`, the built-in macros).

pub use super::borrow::ToOwned;
pub use super::boxed::Box;
pub use super::convert::{AsMut, AsRef, TryFrom, TryInto};
pub use super::iter::{DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, IntoIterator, Iterator};
pub use super::mem::drop;
pub use super::num::{FloatExt, IntExt, SignedExt, UnsignedExt};
pub use super::option::Option::{self, None, Some};
pub use super::ptr::PtrExt;
pub use super::result::Result::{self, Err, Ok};
pub use super::slice::{ArrayExt, ArrayMapExt, SliceCloneExt, SliceConcatExt, SliceCopyExt, SliceEqExt, SliceExt, SliceOrdExt, SlicePartialOrdExt, StrJoinExt};
pub use super::str::{CharExt, SliceAsciiExt, StrExt, U8Ext};
pub use super::string::{String, ToString};
pub use super::vec::Vec;
