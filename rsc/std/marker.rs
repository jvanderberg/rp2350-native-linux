//! std::marker: PhantomData (G175, P's g175-phantom draft). Copy and Sized
//! stay compiler-known (a `std::marker::Copy` path resolves by its last
//! segment); Send, Sync and Unpin stay unsupported. rsc-only: rustc
//! rejects this definition (E0392), so the host build has core's.
//! No Debug yet: core's prints `PhantomData<{type_name}>`, and rsc has no
//! type_name (a derived Debug holding one is S's G184).

use super::clone::Clone;
use super::cmp::{Eq, Ord, Ordering, PartialEq, PartialOrd};
use super::default::Default;
use super::hash::{Hash, Hasher};
use super::option::Option::{self, Some};

/// A zero-sized marker that acts as though it owns a `T` (core's). rsc
/// takes an unused type parameter as is.
pub struct PhantomData<T: ?Sized>;

impl<T: ?Sized> Clone for PhantomData<T> {
    fn clone(&self) -> PhantomData<T> {
        PhantomData
    }
}

impl<T: ?Sized> Copy for PhantomData<T> {}

impl<T: ?Sized> Default for PhantomData<T> {
    fn default() -> PhantomData<T> {
        PhantomData
    }
}

impl<T: ?Sized> PartialEq for PhantomData<T> {
    fn eq(&self, _other: &PhantomData<T>) -> bool {
        true
    }
}

impl<T: ?Sized> Eq for PhantomData<T> {}

impl<T: ?Sized> PartialOrd for PhantomData<T> {
    fn partial_cmp(&self, _other: &PhantomData<T>) -> Option<Ordering> {
        Some(Ordering::Equal)
    }
}

impl<T: ?Sized> Ord for PhantomData<T> {
    fn cmp(&self, _other: &PhantomData<T>) -> Ordering {
        Ordering::Equal
    }
}

impl<T: ?Sized> Hash for PhantomData<T> {
    fn hash<H: Hasher>(&self, _state: &mut H) {}
}
