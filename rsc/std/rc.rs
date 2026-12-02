//! `std::rc` (docs/rsc-m6-plan.md 3.5.4): Rc and Weak for a sized T (until
//! `dyn`, 3.4). The heap block is rustc's RcBox, `{strong, weak, value}`;
//! as in rustc, the strong references together hold one weak count, so
//! the block is freed when `weak` reaches 0 and the value dropped when
//! `strong` does.

use super::boxed::Box;
use super::cell::Cell;
use super::clone::Clone;
use super::cmp::{Eq, PartialEq};
use super::default::Default;
use super::fmt;
use super::hash::{Hash, Hasher};
use super::intrinsics::{align_of, forget, ptr_read, rs_dealloc, size_of};
use super::ops::Deref;
use super::option::Option::{self, None, Some};
use super::result::Result::{self, Err, Ok};

struct RcBox<T> {
    strong: Cell<usize>,
    weak: Cell<usize>,
    value: T,
}

pub struct Rc<T> {
    ptr: *mut RcBox<T>,
}

/// `Weak::new()`'s has no block (None); rustc's is a dangling pointer.
pub struct Weak<T> {
    ptr: Option<*mut RcBox<T>>,
}

fn inner<'a, T>(p: *mut RcBox<T>) -> &'a RcBox<T> {
    unsafe { &*p }
}

/// One weak count less, the block freed at 0 (its value already dropped).
fn drop_weak<T>(p: *mut RcBox<T>) {
    let b = inner(p);
    b.weak.set(b.weak.get() - 1);
    if b.weak.get() == 0 {
        unsafe { rs_dealloc(p as *mut u8, size_of::<RcBox<T>>(), align_of::<RcBox<T>>()) }
    }
}

impl<T> Rc<T> {
    pub fn new(value: T) -> Rc<T> {
        let b = Box::new(RcBox { strong: Cell::new(1), weak: Cell::new(1), value });
        Rc { ptr: Box::into_raw(b) }
    }

    pub fn strong_count(this: &Rc<T>) -> usize {
        inner(this.ptr).strong.get()
    }

    pub fn weak_count(this: &Rc<T>) -> usize {
        inner(this.ptr).weak.get() - 1
    }

    pub fn ptr_eq(this: &Rc<T>, other: &Rc<T>) -> bool {
        this.ptr == other.ptr
    }

    pub fn as_ptr(this: &Rc<T>) -> *const T {
        &inner(this.ptr).value as *const T
    }

    /// The value, when this is its only Rc and no Weak is left.
    pub fn get_mut(this: &mut Rc<T>) -> Option<&mut T> {
        let b = inner(this.ptr);
        if b.strong.get() == 1 && b.weak.get() == 1 {
            Some(unsafe { &mut (*this.ptr).value })
        } else {
            None
        }
    }

    /// The value out, when this is its only Rc (the Weaks then upgrade to
    /// None); else this back.
    pub fn try_unwrap(this: Rc<T>) -> Result<T, Rc<T>> {
        let p = this.ptr;
        if inner(p).strong.get() != 1 {
            return Err(this);
        }
        forget(this);
        let value = unsafe { ptr_read(&(*p).value as *const T) };
        inner(p).strong.set(0);
        drop_weak(p);
        Ok(value)
    }

    pub fn into_inner(this: Rc<T>) -> Option<T> {
        match Rc::try_unwrap(this) {
            Ok(v) => Some(v),
            Err(_) => None,
        }
    }

    pub fn downgrade(this: &Rc<T>) -> Weak<T> {
        let b = inner(this.ptr);
        b.weak.set(b.weak.get() + 1);
        Weak { ptr: Some(this.ptr) }
    }
}

impl<T: Clone> Rc<T> {
    /// rustc's: a clone of the value into a new Rc when another Rc shares
    /// it; the value moved to a new block when only Weaks do (they then
    /// upgrade to None); else this one's.
    pub fn make_mut(this: &mut Rc<T>) -> &mut T {
        let p = this.ptr;
        if inner(p).strong.get() != 1 {
            let fresh = Rc::new(inner(p).value.clone());
            *this = fresh;
        } else if inner(p).weak.get() != 1 {
            let value = unsafe { ptr_read(&(*p).value as *const T) };
            inner(p).strong.set(0);
            drop_weak(p);
            let fresh = Rc::new(value);
            unsafe { super::intrinsics::ptr_write(this as *mut Rc<T>, fresh) }
        }
        unsafe { &mut (*this.ptr).value }
    }
}

impl<T> Clone for Rc<T> {
    fn clone(&self) -> Rc<T> {
        let b = inner(self.ptr);
        b.strong.set(b.strong.get() + 1);
        Rc { ptr: self.ptr }
    }
}

impl<T> Deref for Rc<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &inner(self.ptr).value
    }
}

/// The value drops with the last Rc; the block goes with the last Weak.
impl<T> Drop for Rc<T> {
    fn drop(&mut self) {
        let p = self.ptr;
        let b = inner(p);
        b.strong.set(b.strong.get() - 1);
        if b.strong.get() == 0 {
            super::mem::drop(unsafe { ptr_read(&(*p).value as *const T) });
            drop_weak(p);
        }
    }
}

impl<T: Default> Default for Rc<T> {
    fn default() -> Rc<T> {
        Rc::new(T::default())
    }
}

impl<T: fmt::Debug> fmt::Debug for Rc<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

impl<T: fmt::Display> fmt::Display for Rc<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, f)
    }
}

impl<T: PartialEq> PartialEq for Rc<T> {
    fn eq(&self, other: &Rc<T>) -> bool {
        **self == **other
    }
}

impl<T: Eq> Eq for Rc<T> {}

/// In a module of its own, as vec.rs's: `Option` here is the prelude's,
/// the one PartialOrd names (core's in the host build).
mod ord {
    use super::super::cmp::{Ord, Ordering, PartialOrd};
    use super::Rc;

    impl<T: PartialOrd> PartialOrd for Rc<T> {
        fn partial_cmp(&self, other: &Rc<T>) -> Option<Ordering> {
            PartialOrd::partial_cmp(&**self, &**other)
        }
    }

    impl<T: Ord> Ord for Rc<T> {
        fn cmp(&self, other: &Rc<T>) -> Ordering {
            Ord::cmp(&**self, &**other)
        }
    }
}

impl<T: Hash> Hash for Rc<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state)
    }
}

impl<T> Weak<T> {
    pub fn new() -> Weak<T> {
        Weak { ptr: None }
    }

    /// An Rc, while the value is alive.
    pub fn upgrade(&self) -> Option<Rc<T>> {
        match self.ptr {
            Some(p) => {
                let b = inner(p);
                if b.strong.get() == 0 {
                    None
                } else {
                    b.strong.set(b.strong.get() + 1);
                    Some(Rc { ptr: p })
                }
            }
            None => None,
        }
    }

    pub fn strong_count(&self) -> usize {
        match self.ptr {
            Some(p) => inner(p).strong.get(),
            None => 0,
        }
    }

    /// rustc's: 0 once no Rc is left.
    pub fn weak_count(&self) -> usize {
        match self.ptr {
            Some(p) => {
                let b = inner(p);
                if b.strong.get() == 0 { 0 } else { b.weak.get() - 1 }
            }
            None => 0,
        }
    }

    pub fn ptr_eq(&self, other: &Weak<T>) -> bool {
        match (self.ptr, other.ptr) {
            (Some(a), Some(b)) => a == b,
            (None, None) => true,
            _ => false,
        }
    }
}

impl<T> Clone for Weak<T> {
    fn clone(&self) -> Weak<T> {
        if let Some(p) = self.ptr {
            let b = inner(p);
            b.weak.set(b.weak.get() + 1);
        }
        Weak { ptr: self.ptr }
    }
}

impl<T> Drop for Weak<T> {
    fn drop(&mut self) {
        if let Some(p) = self.ptr {
            drop_weak(p);
        }
    }
}

impl<T> Default for Weak<T> {
    fn default() -> Weak<T> {
        Weak::new()
    }
}

impl<T> fmt::Debug for Weak<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(Weak)")
    }
}

// ---- G70: AsRef (alloc's for Rc) ----

impl<T> super::convert::AsRef<T> for Rc<T> {
    fn as_ref(&self) -> &T {
        &**self
    }
}
