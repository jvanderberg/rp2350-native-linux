//! `std::cell` (docs/rsc-m6-plan.md 3.5.4): UnsafeCell, Cell, RefCell with
//! Ref and RefMut, BorrowError and BorrowMutError, in core's shapes.
//! UnsafeCell needs no compiler hook (3.5.5): `get` hands out a raw
//! pointer to the value, and rsc assumes nothing about memory behind a `&`
//! across a write through one.

use super::clone::Clone;
use super::cmp::{Eq, PartialEq};
use super::default::Default;
use super::fmt;
use super::mem::replace;
use super::ops::{Deref, DerefMut};
use super::result::Result::{self, Err, Ok};

pub struct UnsafeCell<T> {
    value: T,
}

impl<T> UnsafeCell<T> {
    pub fn new(value: T) -> UnsafeCell<T> {
        UnsafeCell { value }
    }

    pub fn get(&self) -> *mut T {
        &self.value as *const T as *mut T
    }

    pub fn get_mut(&mut self) -> &mut T {
        &mut self.value
    }

    pub fn into_inner(self) -> T {
        self.value
    }
}

impl<T: Default> Default for UnsafeCell<T> {
    fn default() -> UnsafeCell<T> {
        UnsafeCell::new(T::default())
    }
}

/// core's: no value shown.
impl<T> fmt::Debug for UnsafeCell<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("UnsafeCell { .. }")
    }
}

pub struct Cell<T> {
    value: UnsafeCell<T>,
}

impl<T> Cell<T> {
    pub fn new(value: T) -> Cell<T> {
        Cell { value: UnsafeCell::new(value) }
    }

    /// The old value is dropped after the new one is in.
    pub fn set(&self, val: T) {
        let old = self.replace(val);
        super::mem::drop(old);
    }

    pub fn replace(&self, val: T) -> T {
        replace(unsafe { &mut *self.value.get() }, val)
    }

    pub fn into_inner(self) -> T {
        self.value.into_inner()
    }

    pub fn get_mut(&mut self) -> &mut T {
        self.value.get_mut()
    }

    pub fn as_ptr(&self) -> *mut T {
        self.value.get()
    }

    /// Exchanges the two values (core's; a no-op for the same cell).
    pub fn swap(&self, other: &Cell<T>) {
        let a = self.value.get();
        let b = other.value.get();
        if !super::slice::same(a, b) {
            super::mem::swap(unsafe { &mut *a }, unsafe { &mut *b });
        }
    }
}

impl<T: Copy> Cell<T> {
    pub fn get(&self) -> T {
        unsafe { *self.value.get() }
    }
}

impl<T: Default> Cell<T> {
    pub fn take(&self) -> T {
        self.replace(T::default())
    }
}

impl<T: Copy> Clone for Cell<T> {
    fn clone(&self) -> Cell<T> {
        Cell::new(self.get())
    }
}

impl<T: Default> Default for Cell<T> {
    fn default() -> Cell<T> {
        Cell::new(T::default())
    }
}

impl<T: PartialEq + Copy> PartialEq for Cell<T> {
    fn eq(&self, other: &Cell<T>) -> bool {
        self.get() == other.get()
    }
}

impl<T: Eq + Copy> Eq for Cell<T> {}

/// `Cell { value: .. }`, as core's (through debug_struct).
impl<T: Copy + fmt::Debug> fmt::Debug for Cell<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Cell {{ value: {:?} }}", self.get())
    }
}

// ---- RefCell ----

/// core's borrow flag: 0 unused, n > 0 shared borrows, -1 a mutable one.
pub struct RefCell<T> {
    borrow: Cell<isize>,
    value: UnsafeCell<T>,
}

pub struct BorrowError {}

pub struct BorrowMutError {}

impl fmt::Debug for BorrowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BorrowError")
    }
}

impl fmt::Display for BorrowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RefCell already mutably borrowed")
    }
}

impl fmt::Debug for BorrowMutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BorrowMutError")
    }
}

impl fmt::Display for BorrowMutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RefCell already borrowed")
    }
}

/// rustc's panics: the error's Display, at the caller's location.
#[track_caller]
fn already_mutably_borrowed() -> ! {
    panic!("RefCell already mutably borrowed")
}

#[track_caller]
fn already_borrowed() -> ! {
    panic!("RefCell already borrowed")
}

impl<T> RefCell<T> {
    pub fn new(value: T) -> RefCell<T> {
        RefCell { borrow: Cell::new(0), value: UnsafeCell::new(value) }
    }

    pub fn try_borrow(&self) -> Result<Ref<'_, T>, BorrowError> {
        let b = self.borrow.get();
        if b < 0 || b == isize::MAX {
            return Err(BorrowError {});
        }
        self.borrow.set(b + 1);
        Ok(Ref { value: unsafe { &*self.value.get() }, borrow: &self.borrow })
    }

    pub fn try_borrow_mut(&self) -> Result<RefMut<'_, T>, BorrowMutError> {
        if self.borrow.get() != 0 {
            return Err(BorrowMutError {});
        }
        self.borrow.set(-1);
        Ok(RefMut { value: unsafe { &mut *self.value.get() }, borrow: &self.borrow })
    }

    #[track_caller]
    pub fn borrow(&self) -> Ref<'_, T> {
        match self.try_borrow() {
            Ok(r) => r,
            Err(_) => already_mutably_borrowed(),
        }
    }

    #[track_caller]
    pub fn borrow_mut(&self) -> RefMut<'_, T> {
        match self.try_borrow_mut() {
            Ok(r) => r,
            Err(_) => already_borrowed(),
        }
    }

    /// The old value (a mutable borrow for the swap, as core's).
    #[track_caller]
    pub fn replace(&self, t: T) -> T {
        let mut m = self.borrow_mut();
        replace(&mut *m, t)
    }

    #[track_caller]
    pub fn swap(&self, other: &RefCell<T>) {
        let mut a = self.borrow_mut();
        let mut b = other.borrow_mut();
        super::mem::swap(&mut *a, &mut *b);
    }

    pub fn into_inner(self) -> T {
        self.value.into_inner()
    }

    pub fn get_mut(&mut self) -> &mut T {
        self.value.get_mut()
    }

    pub fn as_ptr(&self) -> *mut T {
        self.value.get()
    }
}

impl<T: Default> RefCell<T> {
    #[track_caller]
    pub fn take(&self) -> T {
        self.replace(T::default())
    }
}

impl<T: Clone> Clone for RefCell<T> {
    #[track_caller]
    fn clone(&self) -> RefCell<T> {
        // (by path: rsc stops at Ref's associated `clone`, G15)
        RefCell::new(Clone::clone(&*self.borrow()))
    }
}

impl<T: Default> Default for RefCell<T> {
    fn default() -> RefCell<T> {
        RefCell::new(T::default())
    }
}

impl<T: PartialEq> PartialEq for RefCell<T> {
    #[track_caller]
    fn eq(&self, other: &RefCell<T>) -> bool {
        *self.borrow() == *other.borrow()
    }
}

impl<T: Eq> Eq for RefCell<T> {}

/// `RefCell { value: .. }`, or `<borrowed>` while mutably borrowed.
impl<T: fmt::Debug> fmt::Debug for RefCell<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.try_borrow() {
            Ok(r) => write!(f, "RefCell {{ value: {:?} }}", r.value),
            Err(_) => f.write_str("RefCell { value: <borrowed> }"),
        }
    }
}

/// A shared borrow: the flag goes back down when it drops.
pub struct Ref<'b, T> {
    value: &'b T,
    borrow: &'b Cell<isize>,
}

impl<'b, T> Ref<'b, T> {
    /// Another shared borrow of the same value (`Ref::clone(&r)`).
    pub fn clone(orig: &Ref<'b, T>) -> Ref<'b, T> {
        orig.borrow.set(orig.borrow.get() + 1);
        Ref { value: orig.value, borrow: orig.borrow }
    }
}

impl<'b, T> Deref for Ref<'b, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.value
    }
}

impl<'b, T> Drop for Ref<'b, T> {
    fn drop(&mut self) {
        self.borrow.set(self.borrow.get() - 1);
    }
}

impl<'b, T: fmt::Debug> fmt::Debug for Ref<'b, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.value, f)
    }
}

impl<'b, T: fmt::Display> fmt::Display for Ref<'b, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.value, f)
    }
}

/// The mutable borrow: the flag goes back to 0 when it drops.
pub struct RefMut<'b, T> {
    value: &'b mut T,
    borrow: &'b Cell<isize>,
}

impl<'b, T> Deref for RefMut<'b, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.value
    }
}

impl<'b, T> DerefMut for RefMut<'b, T> {
    fn deref_mut(&mut self) -> &mut T {
        self.value
    }
}

impl<'b, T> Drop for RefMut<'b, T> {
    fn drop(&mut self) {
        self.borrow.set(self.borrow.get() + 1);
    }
}

impl<'b, T: fmt::Debug> fmt::Debug for RefMut<'b, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.value, f)
    }
}

impl<'b, T: fmt::Display> fmt::Display for RefMut<'b, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&*self.value, f)
    }
}
