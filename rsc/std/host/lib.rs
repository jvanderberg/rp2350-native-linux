//! The host build of std-lite: the same files as a `no_std` + `alloc`
//! crate (`stdlite`) for rustc, so they can be tested before rsc compiles
//! them. rsc embeds each `std/NAME.rs` as `std::NAME` itself and never
//! reads this directory. It provides `intrinsics` and `fmt` itself.
#![no_std]

extern crate alloc;
/// For the 3.5.2 intrinsics' host shim (stdin, stdout, args) only.
extern crate std;

/// rsc's compiler-provided `format!`, into std-lite's String (through
/// core's `fmt::Write`, host/impls.rs). Here, before the modules, so their
/// files see it; the test wrapper imports it over std's.
#[macro_export]
macro_rules! format {
    ($($t:tt)*) => {{
        let mut s = $crate::string::String::new();
        let _ = core::fmt::Write::write_fmt(&mut s, format_args!($($t)*));
        s
    }};
}

#[path = "../array.rs"]
pub mod array;
#[path = "../borrow.rs"]
pub mod borrow;
#[path = "../boxed.rs"]
pub mod boxed;
#[path = "../cell.rs"]
pub mod cell;
#[path = "../char.rs"]
pub mod char;
#[path = "../collections.rs"]
pub mod collections;
// (`fmt.rs` is rsc-only: this crate's fmt is core's, fmt.rs below.)
#[path = "../env.rs"]
pub mod env;
// (`error.rs` is rsc-only: std-lite's Box is `T: Sized` under rustc, so
// there is no `Box<dyn Error>` here.)
#[path = "../f32.rs"]
pub mod f32;
#[path = "../f64.rs"]
pub mod f64;
#[path = "../ffi.rs"]
pub mod ffi;
#[path = "../fs.rs"]
pub mod fs;
#[path = "../hash.rs"]
pub mod hash;
#[path = "../io.rs"]
pub mod io;
#[path = "../iter.rs"]
pub mod iter;
// (`marker.rs` is rsc-only: rustc rejects its PhantomData, E0392.)
pub mod marker {
    pub use core::marker::PhantomData;
}
#[path = "../mem.rs"]
pub mod mem;
#[path = "../num.rs"]
pub mod num;
#[path = "../option.rs"]
pub mod option;
#[path = "../path.rs"]
pub mod path;
#[path = "../prelude.rs"]
pub mod prelude;
#[path = "../ptr.rs"]
pub mod ptr;
#[path = "../rc.rs"]
pub mod rc;
#[path = "../result.rs"]
pub mod result;
#[path = "../slice.rs"]
pub mod slice;
#[path = "../str.rs"]
pub mod str;
#[path = "../string.rs"]
pub mod string;
#[path = "../sync.rs"]
pub mod sync;
#[path = "../thread.rs"]
pub mod thread;
#[path = "../time.rs"]
pub mod time;
#[path = "../vec.rs"]
pub mod vec;

/// rsc's compiler-provided `std::intrinsics`, mapped to core and alloc.
pub mod intrinsics;

/// `std::fmt` as std-lite sees it (rsc's is compiler-known).
pub mod fmt;

/// rsc's compiler-bound trait modules, core's here.
pub mod clone {
    pub use core::clone::*;
}
pub mod cmp {
    pub use core::cmp::*;
}
pub mod ops {
    pub use core::ops::*;
    /// std-lite's (rsc's std::ops re-exports it the same way; G63's
    /// ranges too).
    pub use crate::iter::{Range, RangeFrom, RangeFull, RangeTo, RangeToInclusive};
    /// G71's (std::ops names them when S's ops loop does).
    pub use crate::iter::{Bound, RangeBounds};
}
pub mod default {
    pub use core::default::*;
}
pub mod convert {
    pub use core::convert::{From, Infallible, Into};
    use crate::result::Result;
    /// rsc's CONVERT_SRC's G70 traits, std-lite's own here (core has the
    /// impls for str and [T] that std-lite gives).
    pub trait AsRef<T: ?Sized> {
        fn as_ref(&self) -> &T;
    }
    pub trait AsMut<T: ?Sized> {
        fn as_mut(&mut self) -> &mut T;
    }
    impl<T: ?Sized + AsRef<U>, U: ?Sized> AsRef<U> for &T {
        fn as_ref(&self) -> &U {
            <T as AsRef<U>>::as_ref(*self)
        }
    }
    impl<T: ?Sized + AsRef<U>, U: ?Sized> AsRef<U> for &mut T {
        fn as_ref(&self) -> &U {
            <T as AsRef<U>>::as_ref(*self)
        }
    }
    impl<T: ?Sized + AsMut<U>, U: ?Sized> AsMut<U> for &mut T {
        fn as_mut(&mut self) -> &mut U {
            <T as AsMut<U>>::as_mut(*self)
        }
    }
    /// G85's, std-lite's own here too; without core's blanket TryFrom
    /// over Into, which rustc's coherence refuses outside core (E0119),
    /// so the host checks call the lossy impls.
    pub trait TryFrom<T>: Sized {
        type Error;
        fn try_from(value: T) -> Result<Self, Self::Error>;
    }
    pub trait TryInto<T>: Sized {
        type Error;
        fn try_into(self) -> Result<T, Self::Error>;
    }
    impl<T, U: TryFrom<T>> TryInto<U> for T {
        type Error = U::Error;
        fn try_into(self) -> Result<U, U::Error> {
            U::try_from(self)
        }
    }
}

/// Host-only impls of core traits standing in for what rsc does itself.
mod impls;

/// rsc's compiler-provided `vec!`, over std-lite's Vec: `vec![a, b]` is
/// `with_capacity(2)` and a push of each; `vec![x; n]` is std's from_elem
/// (`with_capacity(n)`, n - 1 clones, then x itself, or x dropped when n
/// is 0), as rsc lowers it. The test wrapper imports it over std's.
#[macro_export]
macro_rules! vec {
    () => {
        $crate::vec::Vec::new()
    };
    ($x:expr; $n:expr) => {
        $crate::from_elem($x, $n)
    };
    ($($x:expr),+ $(,)?) => {{
        let mut v = $crate::vec::Vec::with_capacity(0usize $(+ { let _ = stringify!($x); 1usize })+);
        $(v.push($x);)+
        v
    }};
}

#[doc(hidden)]
pub fn from_elem<T: Clone>(x: T, n: usize) -> vec::Vec<T> {
    let mut v = vec::Vec::with_capacity(n);
    let mut i = 1;
    while i < n {
        v.push(x.clone());
        i += 1;
    }
    if n > 0 {
        v.push(x);
    }
    v
}
