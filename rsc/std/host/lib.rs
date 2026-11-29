//! The host build of std-lite: the same files as a `no_std` + `alloc`
//! crate (`stdlite`) for rustc, so they can be tested before rsc compiles
//! them. Only this directory is host-specific: rsc embeds `std/*.rs` and
//! provides `intrinsics` and `fmt` itself.
#![no_std]
#![allow(clippy::all)]

extern crate alloc;

#[path = "../boxed.rs"]
pub mod boxed;
#[path = "../mem.rs"]
pub mod mem;
#[path = "../option.rs"]
pub mod option;
#[path = "../prelude.rs"]
pub mod prelude;
#[path = "../result.rs"]
pub mod result;
#[path = "../slice.rs"]
pub mod slice;
#[path = "../str.rs"]
pub mod str;
#[path = "../string.rs"]
pub mod string;
#[path = "../vec.rs"]
pub mod vec;

/// rsc's compiler-provided intrinsics, mapped to core and alloc.
pub mod intrinsics;

/// `std::fmt` as std-lite sees it: rsc's is compiler-known.
pub mod fmt {
    pub use core::fmt::*;
}

/// Host-only trait impls standing in for what rsc does itself
/// (formatting, Deref, Index).
mod impls;
