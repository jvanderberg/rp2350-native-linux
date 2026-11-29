//! std-lite's crate root, for rsc and rustc both. rsc embeds this file and
//! every module below except `intrinsics` and `fmt`, which it binds to its
//! own built-in modules (ignoring their `#[path]`). Under rustc the two
//! are host/'s shims, and the crate builds as `no_std` + `alloc`
//! (`stdlite`, see ../std-tests/run.sh).
#![no_std]

extern crate alloc;

pub mod boxed;
pub mod mem;
pub mod option;
pub mod prelude;
pub mod result;
pub mod slice;
pub mod str;
pub mod string;
pub mod vec;

/// Compiler-provided under rsc (std-only); host/intrinsics.rs under rustc.
#[path = "host/intrinsics.rs"]
pub mod intrinsics;

/// Compiler-provided under rsc (Display, Debug, Formatter, Result, Error);
/// core::fmt under rustc.
#[path = "host/fmt.rs"]
pub mod fmt;
