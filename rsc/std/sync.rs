//! `std::sync` (threads; contract 3.5.7): `atomic` (core 1.97's
//! generic `Atomic<T>` with its aliases, over librsrt's SeqCst atomics),
//! `Arc` and `Weak` (rc.rs's RcBox with atomic counts; a sized T), and
//! `Mutex` (std's futex mutex: 0 unlocked, 1 locked, 2 contended) with
//! its guard and LockResult, `Condvar` (a futex sequence number) and
//! `mpsc` (a Mutex'd queue and two Condvars). No unwinding in rsc, so a lock is never
//! poisoned (a panicking thread ends the process).

use super::boxed::Box;
use super::cell::UnsafeCell;
use super::clone::Clone;
use super::cmp::{Eq, PartialEq};
use super::convert::{AsRef, From};
use super::default::Default;
use super::fmt;
use super::intrinsics::{align_of, forget, ptr_read, rs_dealloc, rs_futex_wait, rs_futex_wake, size_of};
use super::ops::{Deref, DerefMut, Drop};
use super::option::Option::{self, None, Some};
use super::result::Result::{self, Err, Ok};
use super::time::Duration;
use atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};

/// `std::sync::atomic`: every operation is SeqCst whatever the Ordering
/// (one core: correct for each); core's panics for the orderings that
/// don't exist (a release load, an acquire store, a release failure).
pub mod atomic {
    use super::super::cell::UnsafeCell;
    use super::super::convert::From;
    use super::super::default::Default;
    use super::super::fmt;
    use super::super::intrinsics::{rs_atomic_cas, rs_atomic_cas8, rs_atomic_load, rs_atomic_load8, rs_atomic_rmw, rs_atomic_rmw8, rs_atomic_store, rs_atomic_store8};
    use super::super::option::Option::{self, None, Some};
    use super::super::result::Result::{self, Err, Ok};

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Ordering {
        Relaxed,
        Release,
        Acquire,
        AcqRel,
        SeqCst,
    }

    /// A type an Atomic can hold: its bits as a u32, in one byte or four.
    pub trait AtomicPrimitive: Copy {
        #[doc(hidden)]
        fn __bits(self) -> u32;
        #[doc(hidden)]
        fn __from(b: u32) -> Self;
        /// 1: a byte, 2: signed (max and min compare as signed), both.
        #[doc(hidden)]
        fn __kind() -> u32;
    }

    impl AtomicPrimitive for bool {
        fn __bits(self) -> u32 {
            self as u32
        }
        fn __from(b: u32) -> bool {
            b != 0
        }
        fn __kind() -> u32 {
            1
        }
    }
    impl AtomicPrimitive for u8 {
        fn __bits(self) -> u32 {
            self as u32
        }
        fn __from(b: u32) -> u8 {
            b as u8
        }
        fn __kind() -> u32 {
            1
        }
    }
    impl AtomicPrimitive for i8 {
        fn __bits(self) -> u32 {
            self as u8 as u32
        }
        fn __from(b: u32) -> i8 {
            b as u8 as i8
        }
        fn __kind() -> u32 {
            3
        }
    }
    impl AtomicPrimitive for u32 {
        fn __bits(self) -> u32 {
            self
        }
        fn __from(b: u32) -> u32 {
            b
        }
        fn __kind() -> u32 {
            0
        }
    }
    impl AtomicPrimitive for i32 {
        fn __bits(self) -> u32 {
            self as u32
        }
        fn __from(b: u32) -> i32 {
            b as i32
        }
        fn __kind() -> u32 {
            2
        }
    }
    impl AtomicPrimitive for usize {
        fn __bits(self) -> u32 {
            self as u32
        }
        fn __from(b: u32) -> usize {
            b as usize
        }
        fn __kind() -> u32 {
            0
        }
    }
    impl AtomicPrimitive for isize {
        fn __bits(self) -> u32 {
            self as u32
        }
        fn __from(b: u32) -> isize {
            b as i32 as isize
        }
        fn __kind() -> u32 {
            2
        }
    }

    /// core 1.97's generic atomic (its `AtomicUsize` and the rest are
    /// aliases of it, as here).
    pub struct Atomic<T: AtomicPrimitive> {
        pub(crate) v: UnsafeCell<T>,
    }

    unsafe impl<T: AtomicPrimitive> Send for Atomic<T> {}
    unsafe impl<T: AtomicPrimitive> Sync for Atomic<T> {}

    pub type AtomicBool = Atomic<bool>;
    pub type AtomicU8 = Atomic<u8>;
    pub type AtomicI8 = Atomic<i8>;
    pub type AtomicU32 = Atomic<u32>;
    pub type AtomicI32 = Atomic<i32>;
    pub type AtomicUsize = Atomic<usize>;
    pub type AtomicIsize = Atomic<isize>;

    fn load_order(o: Ordering) {
        match o {
            Ordering::Release => panic!("there is no such thing as a release load"),
            Ordering::AcqRel => panic!("there is no such thing as an acquire-release load"),
            _ => {}
        }
    }

    fn failure_order(o: Ordering) {
        match o {
            Ordering::Release => panic!("there is no such thing as a release failure ordering"),
            Ordering::AcqRel => panic!("there is no such thing as an acquire-release failure ordering"),
            _ => {}
        }
    }

    impl<T: AtomicPrimitive> Atomic<T> {
        pub const fn new(v: T) -> Atomic<T> {
            Atomic { v: UnsafeCell::new(v) }
        }

        fn rmw(&self, op: u32, v: T) -> T {
            let p = self.v.get();
            let b = v.__bits();
            T::__from(unsafe { if T::__kind() & 1 != 0 { rs_atomic_rmw8(p as *mut u8, op, b) } else { rs_atomic_rmw(p as *mut u32, op, b) } })
        }

        fn cas(&self, old: T, new: T) -> Result<T, T> {
            let p = self.v.get();
            let o = old.__bits();
            let r = unsafe { if T::__kind() & 1 != 0 { rs_atomic_cas8(p as *mut u8, o, new.__bits()) } else { rs_atomic_cas(p as *mut u32, o, new.__bits()) } };
            if r == o { Ok(old) } else { Err(T::__from(r)) }
        }

        pub fn load(&self, order: Ordering) -> T {
            load_order(order);
            let p = self.v.get();
            T::__from(unsafe { if T::__kind() & 1 != 0 { rs_atomic_load8(p as *const u8) } else { rs_atomic_load(p as *const u32) } })
        }

        pub fn store(&self, v: T, order: Ordering) {
            match order {
                Ordering::Acquire => panic!("there is no such thing as an acquire store"),
                Ordering::AcqRel => panic!("there is no such thing as an acquire-release store"),
                _ => {}
            }
            let p = self.v.get();
            unsafe {
                if T::__kind() & 1 != 0 {
                    rs_atomic_store8(p as *mut u8, v.__bits())
                } else {
                    rs_atomic_store(p as *mut u32, v.__bits())
                }
            }
        }

        pub fn swap(&self, v: T, _order: Ordering) -> T {
            self.rmw(0, v)
        }

        pub fn compare_exchange(&self, current: T, new: T, _success: Ordering, failure: Ordering) -> Result<T, T> {
            failure_order(failure);
            self.cas(current, new)
        }

        pub fn compare_exchange_weak(&self, current: T, new: T, success: Ordering, failure: Ordering) -> Result<T, T> {
            self.compare_exchange(current, new, success, failure)
        }

        pub fn fetch_add(&self, v: T, _order: Ordering) -> T {
            self.rmw(1, v)
        }

        pub fn fetch_sub(&self, v: T, _order: Ordering) -> T {
            self.rmw(2, v)
        }

        pub fn fetch_and(&self, v: T, _order: Ordering) -> T {
            self.rmw(3, v)
        }

        pub fn fetch_or(&self, v: T, _order: Ordering) -> T {
            self.rmw(4, v)
        }

        pub fn fetch_xor(&self, v: T, _order: Ordering) -> T {
            self.rmw(5, v)
        }

        pub fn fetch_nand(&self, v: T, _order: Ordering) -> T {
            self.rmw(6, v)
        }

        pub fn fetch_max(&self, v: T, _order: Ordering) -> T {
            self.rmw(if T::__kind() & 2 != 0 { 7 } else { 9 }, v)
        }

        pub fn fetch_min(&self, v: T, _order: Ordering) -> T {
            self.rmw(if T::__kind() & 2 != 0 { 8 } else { 10 }, v)
        }

        /// core's: `f` on the value until a compare-exchange keeps its
        /// result (Ok, the previous value), or `f` gives None (Err).
        pub fn fetch_update<F: FnMut(T) -> Option<T>>(&self, _set: Ordering, fetch: Ordering, f: F) -> Result<T, T> {
            let mut f = f;
            let mut prev = self.load(fetch);
            loop {
                let next = match f(prev) {
                    Some(n) => n,
                    None => return Err(prev),
                };
                failure_order(fetch);
                match self.cas(prev, next) {
                    Ok(p) => return Ok(p),
                    Err(p) => prev = p,
                }
            }
        }

        pub fn get_mut(&mut self) -> &mut T {
            self.v.get_mut()
        }

        pub fn into_inner(self) -> T {
            self.v.into_inner()
        }

        pub fn as_ptr(&self) -> *mut T {
            self.v.get()
        }
    }

    impl<T: AtomicPrimitive + fmt::Debug> fmt::Debug for Atomic<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Debug::fmt(&self.load(Ordering::Relaxed), f)
        }
    }

    impl<T: AtomicPrimitive + Default> Default for Atomic<T> {
        fn default() -> Atomic<T> {
            Atomic::new(T::default())
        }
    }

    impl<T: AtomicPrimitive> From<T> for Atomic<T> {
        fn from(v: T) -> Atomic<T> {
            Atomic::new(v)
        }
    }

    /// Every atomic here is already a full barrier; core's panic for a
    /// Relaxed one.
    pub fn fence(order: Ordering) {
        if let Ordering::Relaxed = order {
            panic!("there is no such thing as a relaxed fence");
        }
    }

    pub fn compiler_fence(order: Ordering) {
        fence(order)
    }
}

// ---- Arc and Weak ----

struct ArcInner<T> {
    strong: AtomicUsize,
    weak: AtomicUsize,
    data: T,
}

/// rustc's: the strong references together hold one weak count; the
/// value drops with the last Arc, the block with the last Weak.
pub struct Arc<T> {
    ptr: *mut ArcInner<T>,
}

/// `Weak::new()`'s has no block (None); rustc's is a dangling pointer.
pub struct Weak<T> {
    ptr: Option<*mut ArcInner<T>>,
}

unsafe impl<T: Send + Sync> Send for Arc<T> {}
unsafe impl<T: Send + Sync> Sync for Arc<T> {}
unsafe impl<T: Send + Sync> Send for Weak<T> {}
unsafe impl<T: Send + Sync> Sync for Weak<T> {}

fn inner<'a, T>(p: *mut ArcInner<T>) -> &'a ArcInner<T> {
    unsafe { &*p }
}

fn drop_weak<T>(p: *mut ArcInner<T>) {
    if inner(p).weak.fetch_sub(1, SeqCst) == 1 {
        unsafe { rs_dealloc(p as *mut u8, size_of::<ArcInner<T>>(), align_of::<ArcInner<T>>()) }
    }
}

impl<T> Arc<T> {
    pub fn new(data: T) -> Arc<T> {
        let b = Box::new(ArcInner { strong: AtomicUsize::new(1), weak: AtomicUsize::new(1), data });
        Arc { ptr: Box::into_raw(b) }
    }

    pub fn strong_count(this: &Arc<T>) -> usize {
        inner(this.ptr).strong.load(SeqCst)
    }

    pub fn weak_count(this: &Arc<T>) -> usize {
        inner(this.ptr).weak.load(SeqCst) - 1
    }

    pub fn ptr_eq(this: &Arc<T>, other: &Arc<T>) -> bool {
        this.ptr == other.ptr
    }

    pub fn as_ptr(this: &Arc<T>) -> *const T {
        &inner(this.ptr).data as *const T
    }

    pub fn get_mut(this: &mut Arc<T>) -> Option<&mut T> {
        let b = inner(this.ptr);
        if b.strong.load(SeqCst) == 1 && b.weak.load(SeqCst) == 1 {
            Some(unsafe { &mut (*this.ptr).data })
        } else {
            None
        }
    }

    pub fn try_unwrap(this: Arc<T>) -> Result<T, Arc<T>> {
        let p = this.ptr;
        if inner(p).strong.compare_exchange(1, 0, SeqCst, SeqCst).is_err() {
            return Err(this);
        }
        forget(this);
        let data = unsafe { ptr_read(&(*p).data as *const T) };
        drop_weak(p);
        Ok(data)
    }

    pub fn into_inner(this: Arc<T>) -> Option<T> {
        match Arc::try_unwrap(this) {
            Ok(v) => Some(v),
            Err(_) => None,
        }
    }

    pub fn downgrade(this: &Arc<T>) -> Weak<T> {
        inner(this.ptr).weak.fetch_add(1, SeqCst);
        Weak { ptr: Some(this.ptr) }
    }
}

impl<T: Clone> Arc<T> {
    /// alloc's: a clone into a new Arc when another Arc shares the value;
    /// moved to a new block when only Weaks do; else this one's.
    pub fn make_mut(this: &mut Arc<T>) -> &mut T {
        let p = this.ptr;
        if inner(p).strong.load(SeqCst) != 1 {
            let fresh = Arc::new(inner(p).data.clone());
            *this = fresh;
        } else if inner(p).weak.load(SeqCst) != 1 {
            let data = unsafe { ptr_read(&(*p).data as *const T) };
            inner(p).strong.store(0, SeqCst);
            drop_weak(p);
            unsafe { super::intrinsics::ptr_write(this as *mut Arc<T>, Arc::new(data)) }
        }
        unsafe { &mut (*this.ptr).data }
    }

    pub fn unwrap_or_clone(this: Arc<T>) -> T {
        match Arc::try_unwrap(this) {
            Ok(v) => v,
            Err(a) => (*a).clone(),
        }
    }
}

impl<T> Clone for Arc<T> {
    fn clone(&self) -> Arc<T> {
        inner(self.ptr).strong.fetch_add(1, SeqCst);
        Arc { ptr: self.ptr }
    }
}

impl<T> Deref for Arc<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &inner(self.ptr).data
    }
}

impl<T> Drop for Arc<T> {
    fn drop(&mut self) {
        let p = self.ptr;
        if inner(p).strong.fetch_sub(1, SeqCst) == 1 {
            super::mem::drop(unsafe { ptr_read(&(*p).data as *const T) });
            drop_weak(p);
        }
    }
}

impl<T: Default> Default for Arc<T> {
    fn default() -> Arc<T> {
        Arc::new(T::default())
    }
}

impl<T> From<T> for Arc<T> {
    fn from(t: T) -> Arc<T> {
        Arc::new(t)
    }
}

impl<T> AsRef<T> for Arc<T> {
    fn as_ref(&self) -> &T {
        &**self
    }
}

impl<T: fmt::Debug> fmt::Debug for Arc<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

impl<T: fmt::Display> fmt::Display for Arc<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, f)
    }
}

impl<T: PartialEq> PartialEq for Arc<T> {
    fn eq(&self, other: &Arc<T>) -> bool {
        **self == **other
    }
}

impl<T: Eq> Eq for Arc<T> {}

impl<T> Weak<T> {
    pub fn new() -> Weak<T> {
        Weak { ptr: None }
    }

    /// An Arc while the value lives (alloc's compare-exchange loop on the
    /// strong count, which never revives a 0).
    pub fn upgrade(&self) -> Option<Arc<T>> {
        let p = match self.ptr {
            Some(p) => p,
            None => return None,
        };
        let r = inner(p).strong.fetch_update(SeqCst, SeqCst, |n| if n == 0 { None } else { Some(n + 1) });
        match r {
            Ok(_) => Some(Arc { ptr: p }),
            Err(_) => None,
        }
    }

    pub fn strong_count(&self) -> usize {
        match self.ptr {
            Some(p) => inner(p).strong.load(SeqCst),
            None => 0,
        }
    }

    /// alloc's: 0 once no Arc is left.
    pub fn weak_count(&self) -> usize {
        match self.ptr {
            Some(p) => {
                let b = inner(p);
                if b.strong.load(SeqCst) == 0 { 0 } else { b.weak.load(SeqCst) - 1 }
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
            inner(p).weak.fetch_add(1, SeqCst);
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

// ---- Mutex ----

/// std's (its futex mutex; never poisoned here).
pub struct Mutex<T> {
    pub(crate) futex: AtomicU32,
    pub(crate) data: UnsafeCell<T>,
}

unsafe impl<T: Send> Send for Mutex<T> {}
unsafe impl<T: Send> Sync for Mutex<T> {}

/// `lock`'s: the value while it is held; unlocked on drop.
pub struct MutexGuard<'a, T> {
    lock: &'a Mutex<T>,
}

unsafe impl<'a, T: Sync> Sync for MutexGuard<'a, T> {}

pub type LockResult<G> = Result<G, PoisonError<G>>;
pub type TryLockResult<G> = Result<G, TryLockError<G>>;

/// std's (never made here: no lock is poisoned without unwinding).
pub struct PoisonError<T> {
    guard: T,
}

pub enum TryLockError<T> {
    Poisoned(PoisonError<T>),
    WouldBlock,
}

impl<T> PoisonError<T> {
    pub fn new(guard: T) -> PoisonError<T> {
        PoisonError { guard }
    }

    pub fn into_inner(self) -> T {
        self.guard
    }

    pub fn get_ref(&self) -> &T {
        &self.guard
    }

    pub fn get_mut(&mut self) -> &mut T {
        &mut self.guard
    }
}

impl<T> fmt::Debug for PoisonError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PoisonError").finish_non_exhaustive()
    }
}

impl<T> fmt::Display for PoisonError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("poisoned lock: another task failed inside")
    }
}

impl<T> fmt::Debug for TryLockError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TryLockError::Poisoned(_) => f.write_str("Poisoned(..)"),
            TryLockError::WouldBlock => f.write_str("WouldBlock"),
        }
    }
}

impl<T> fmt::Display for TryLockError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TryLockError::Poisoned(_) => f.write_str("poisoned lock: another task failed inside"),
            TryLockError::WouldBlock => f.write_str("try_lock failed because the operation would block"),
        }
    }
}

impl<T> Mutex<T> {
    pub const fn new(t: T) -> Mutex<T> {
        Mutex { futex: AtomicU32::new(0), data: UnsafeCell::new(t) }
    }

    /// std's futex lock: 0 to 1, else mark it contended (2) and wait.
    pub(crate) fn raw_lock(&self) {
        if self.futex.compare_exchange(0, 1, SeqCst, SeqCst).is_ok() {
            return;
        }
        loop {
            if self.futex.swap(2, SeqCst) == 0 {
                return;
            }
            unsafe { rs_futex_wait(self.futex.as_ptr() as *const u32, 2, u64::MAX) };
        }
    }

    pub(crate) fn raw_unlock(&self) {
        if self.futex.swap(0, SeqCst) == 2 {
            unsafe { rs_futex_wake(self.futex.as_ptr() as *const u32, 1) }
        }
    }

    pub fn lock(&self) -> LockResult<MutexGuard<'_, T>> {
        self.raw_lock();
        Ok(MutexGuard { lock: self })
    }

    pub fn try_lock(&self) -> TryLockResult<MutexGuard<'_, T>> {
        if self.futex.compare_exchange(0, 1, SeqCst, SeqCst).is_ok() {
            Ok(MutexGuard { lock: self })
        } else {
            Err(TryLockError::WouldBlock)
        }
    }

    pub fn is_poisoned(&self) -> bool {
        false
    }

    pub fn clear_poison(&self) {}

    pub fn into_inner(self) -> LockResult<T> {
        Ok(self.data.into_inner())
    }

    pub fn get_mut(&mut self) -> LockResult<&mut T> {
        Ok(self.data.get_mut())
    }
}

impl<T: Default> Default for Mutex<T> {
    fn default() -> Mutex<T> {
        Mutex::new(T::default())
    }
}

impl<T> From<T> for Mutex<T> {
    fn from(t: T) -> Mutex<T> {
        Mutex::new(t)
    }
}

/// std's: `Mutex { data: .., poisoned: false, .. }` (try_lock'd).
impl<T: fmt::Debug> fmt::Debug for Mutex<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_struct("Mutex");
        match self.try_lock() {
            Ok(g) => {
                d.field("data", &&*g);
            }
            Err(_) => {
                d.field("data", &"<locked>");
            }
        }
        d.field("poisoned", &false);
        d.finish_non_exhaustive()
    }
}

impl<'a, T> Deref for MutexGuard<'a, T> {
    type Target = T;
    fn deref(&self) -> &T {
        unsafe { &*self.lock.data.get() }
    }
}

impl<'a, T> DerefMut for MutexGuard<'a, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.lock.data.get() }
    }
}

impl<'a, T> Drop for MutexGuard<'a, T> {
    fn drop(&mut self) {
        self.lock.raw_unlock();
    }
}

impl<'a, T: fmt::Debug> fmt::Debug for MutexGuard<'a, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

impl<'a, T: fmt::Display> fmt::Display for MutexGuard<'a, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, f)
    }
}

// ---- Condvar ----

/// std's futex condvar: a sequence number that a waiter sleeps on, and a
/// notify bumps and wakes.
pub struct Condvar {
    seq: AtomicU32,
}

/// Whether a timed wait ended by its timeout (std's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitTimeoutResult(bool);

impl WaitTimeoutResult {
    pub fn timed_out(&self) -> bool {
        self.0
    }
}

/// A Duration as the futex's nanoseconds (u64::MAX: forever).
fn nanos(d: Duration) -> u64 {
    if d.as_secs() > 18_446_744_072 {
        u64::MAX
    } else {
        d.as_secs() * 1_000_000_000 + d.subsec_nanos() as u64
    }
}

// (the waits' LockResult written out: G255)
impl Condvar {
    pub const fn new() -> Condvar {
        Condvar { seq: AtomicU32::new(0) }
    }

    /// Unlocks `g`'s mutex, sleeps until a notify (or `ns`), relocks:
    /// true if it timed out.
    fn sleep<T>(&self, g: &MutexGuard<'_, T>, ns: u64) -> bool {
        let s = self.seq.load(SeqCst);
        g.lock.raw_unlock();
        let r = unsafe { rs_futex_wait(self.seq.as_ptr() as *const u32, s, ns) };
        g.lock.raw_lock();
        r == 110
    }

    pub fn wait<'a, T>(&self, guard: MutexGuard<'a, T>) -> Result<MutexGuard<'a, T>, PoisonError<MutexGuard<'a, T>>> {
        self.sleep(&guard, u64::MAX);
        Ok(guard)
    }

    pub fn wait_while<'a, T, F: FnMut(&mut T) -> bool>(&self, guard: MutexGuard<'a, T>, condition: F) -> Result<MutexGuard<'a, T>, PoisonError<MutexGuard<'a, T>>> {
        let mut g = guard;
        let mut c = condition;
        while c(&mut *g) {
            self.sleep(&g, u64::MAX);
        }
        Ok(g)
    }

    pub fn wait_timeout<'a, T>(&self, guard: MutexGuard<'a, T>, dur: Duration) -> Result<(MutexGuard<'a, T>, WaitTimeoutResult), PoisonError<(MutexGuard<'a, T>, WaitTimeoutResult)>> {
        let t = self.sleep(&guard, nanos(dur));
        Ok((guard, WaitTimeoutResult(t)))
    }

    /// std's, but with no clock: each wait after a wake-up gets the whole
    /// duration again; a timeout ends it (timed out if the condition
    /// still holds, as std's).
    pub fn wait_timeout_while<'a, T, F: FnMut(&mut T) -> bool>(&self, guard: MutexGuard<'a, T>, dur: Duration, condition: F) -> Result<(MutexGuard<'a, T>, WaitTimeoutResult), PoisonError<(MutexGuard<'a, T>, WaitTimeoutResult)>> {
        let mut g = guard;
        let mut c = condition;
        while c(&mut *g) {
            if self.sleep(&g, nanos(dur)) {
                let t = c(&mut *g);
                return Ok((g, WaitTimeoutResult(t)));
            }
        }
        Ok((g, WaitTimeoutResult(false)))
    }

    pub fn notify_one(&self) {
        self.seq.fetch_add(1, SeqCst);
        unsafe { rs_futex_wake(self.seq.as_ptr() as *const u32, 1) }
    }

    pub fn notify_all(&self) {
        self.seq.fetch_add(1, SeqCst);
        unsafe { rs_futex_wake(self.seq.as_ptr() as *const u32, 0x7fff_ffff) }
    }
}

impl Default for Condvar {
    fn default() -> Condvar {
        Condvar::new()
    }
}

impl fmt::Debug for Condvar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Condvar").finish_non_exhaustive()
    }
}

/// `std::sync::mpsc`: one queue under a Mutex, a Condvar for the
/// receiver (an item, or the last sender gone) and one for senders
/// (room in a sync_channel, an item taken, or the receiver gone).
pub mod mpsc {
    use super::super::clone::Clone;
    use super::super::collections::VecDeque;
    use super::super::fmt;
    use super::super::iter::{IntoIterator, Iterator};
    use super::super::convert::From;
    use super::super::ops::Drop;
    use super::super::option::Option::{self, None, Some};
    use super::super::result::Result::{self, Err, Ok};
    use super::super::time::Duration;
    use super::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
    use super::{Arc, Condvar, Mutex};

    struct State<T> {
        q: VecDeque<T>,
        /// items taken (a rendezvous sender waits for its own)
        taken: usize,
        /// receivers asleep in recv (a rendezvous try_send needs one)
        waiting: usize,
    }

    struct Chan<T> {
        state: Mutex<State<T>>,
        ready: Condvar,
        space: Condvar,
        senders: AtomicUsize,
        rx: AtomicBool,
        /// sync_channel's bound; usize::MAX for channel
        bound: usize,
    }

    fn chan<T>(bound: usize) -> Arc<Chan<T>> {
        Arc::new(Chan {
            state: Mutex::new(State { q: VecDeque::new(), taken: 0, waiting: 0 }),
            ready: Condvar::new(),
            space: Condvar::new(),
            senders: AtomicUsize::new(1),
            rx: AtomicBool::new(true),
            bound,
        })
    }

    pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
        let c = chan(usize::MAX);
        (Sender { c: c.clone() }, Receiver { c })
    }

    pub fn sync_channel<T>(bound: usize) -> (SyncSender<T>, Receiver<T>) {
        let c = chan(bound);
        (SyncSender { c: c.clone() }, Receiver { c })
    }

    impl<T> Chan<T> {
        fn send(&self, t: T) -> Result<(), SendError<T>> {
            let mut g = self.state.lock().unwrap();
            loop {
                if !self.rx.load(SeqCst) {
                    return Err(SendError(t));
                }
                if self.bound == 0 || g.q.len() < self.bound {
                    break;
                }
                g = self.space.wait(g).unwrap();
            }
            g.q.push_back(t);
            // a rendezvous waits for this item's taking: the one after
            // everything queued before it
            let ticket = g.taken + g.q.len();
            self.ready.notify_one();
            if self.bound == 0 {
                while g.taken < ticket {
                    if !self.rx.load(SeqCst) {
                        match g.q.pop_back() {
                            Some(t) => return Err(SendError(t)),
                            None => break,
                        }
                    }
                    g = self.space.wait(g).unwrap();
                }
            }
            Ok(())
        }

        fn try_send(&self, t: T) -> Result<(), TrySendError<T>> {
            let mut g = self.state.lock().unwrap();
            if !self.rx.load(SeqCst) {
                return Err(TrySendError::Disconnected(t));
            }
            let room = if self.bound == 0 { g.waiting > g.q.len() } else { g.q.len() < self.bound };
            if !room {
                return Err(TrySendError::Full(t));
            }
            g.q.push_back(t);
            self.ready.notify_one();
            Ok(())
        }

        fn drop_sender(&self) {
            if self.senders.fetch_sub(1, SeqCst) == 1 {
                let _g = self.state.lock().unwrap();
                self.ready.notify_all();
            }
        }
    }

    /// std's: the sending half of a `channel` (never blocks).
    pub struct Sender<T> {
        c: Arc<Chan<T>>,
    }

    unsafe impl<T: Send> Send for Sender<T> {}
    unsafe impl<T: Send> Sync for Sender<T> {}

    impl<T> Sender<T> {
        pub fn send(&self, t: T) -> Result<(), SendError<T>> {
            self.c.send(t)
        }
    }

    impl<T> Clone for Sender<T> {
        fn clone(&self) -> Sender<T> {
            self.c.senders.fetch_add(1, SeqCst);
            Sender { c: self.c.clone() }
        }
    }

    impl<T> Drop for Sender<T> {
        fn drop(&mut self) {
            self.c.drop_sender();
        }
    }

    impl<T> fmt::Debug for Sender<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Sender").finish_non_exhaustive()
        }
    }

    /// std's: the sending half of a `sync_channel` (blocks while full; a
    /// bound of 0 is a rendezvous).
    pub struct SyncSender<T> {
        c: Arc<Chan<T>>,
    }

    unsafe impl<T: Send> Send for SyncSender<T> {}
    unsafe impl<T: Send> Sync for SyncSender<T> {}

    impl<T> SyncSender<T> {
        pub fn send(&self, t: T) -> Result<(), SendError<T>> {
            self.c.send(t)
        }

        pub fn try_send(&self, t: T) -> Result<(), TrySendError<T>> {
            self.c.try_send(t)
        }
    }

    impl<T> Clone for SyncSender<T> {
        fn clone(&self) -> SyncSender<T> {
            self.c.senders.fetch_add(1, SeqCst);
            SyncSender { c: self.c.clone() }
        }
    }

    impl<T> Drop for SyncSender<T> {
        fn drop(&mut self) {
            self.c.drop_sender();
        }
    }

    impl<T> fmt::Debug for SyncSender<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("SyncSender").finish_non_exhaustive()
        }
    }

    /// std's: the receiving half.
    pub struct Receiver<T> {
        c: Arc<Chan<T>>,
    }

    unsafe impl<T: Send> Send for Receiver<T> {}

    impl<T> Receiver<T> {
        /// The next item, or None: Err(true) if every sender is gone,
        /// Err(false) if it timed out (`ns`; 0 doesn't wait).
        fn take(&self, ns: u64) -> Result<T, bool> {
            let c = &*self.c;
            let mut g = c.state.lock().unwrap();
            loop {
                if let Some(t) = g.q.pop_front() {
                    g.taken += 1;
                    c.space.notify_all();
                    return Ok(t);
                }
                if c.senders.load(SeqCst) == 0 {
                    return Err(true);
                }
                if ns == 0 {
                    return Err(false);
                }
                g.waiting += 1;
                // a rendezvous sender may wait for a receiver
                c.space.notify_all();
                let (g2, t) = if ns == u64::MAX {
                    (c.ready.wait(g).unwrap(), false)
                } else {
                    let (g2, r) = c.ready.wait_timeout(g, Duration::from_nanos(ns)).unwrap();
                    (g2, r.timed_out())
                };
                g = g2;
                g.waiting -= 1;
                if t {
                    if let Some(x) = g.q.pop_front() {
                        g.taken += 1;
                        c.space.notify_all();
                        return Ok(x);
                    }
                    return Err(c.senders.load(SeqCst) == 0);
                }
            }
        }

        pub fn recv(&self) -> Result<T, RecvError> {
            match self.take(u64::MAX) {
                Ok(t) => Ok(t),
                Err(_) => Err(RecvError),
            }
        }

        pub fn try_recv(&self) -> Result<T, TryRecvError> {
            match self.take(0) {
                Ok(t) => Ok(t),
                Err(true) => Err(TryRecvError::Disconnected),
                Err(false) => Err(TryRecvError::Empty),
            }
        }

        /// std's, but with no clock: a wake-up without an item waits the
        /// whole timeout again.
        pub fn recv_timeout(&self, timeout: Duration) -> Result<T, RecvTimeoutError> {
            let ns = super::nanos(timeout);
            match self.take(if ns == 0 { 1 } else { ns }) {
                Ok(t) => Ok(t),
                Err(true) => Err(RecvTimeoutError::Disconnected),
                Err(false) => Err(RecvTimeoutError::Timeout),
            }
        }

        pub fn iter(&self) -> Iter<'_, T> {
            Iter { rx: self }
        }

        pub fn try_iter(&self) -> TryIter<'_, T> {
            TryIter { rx: self }
        }
    }

    impl<T> Drop for Receiver<T> {
        fn drop(&mut self) {
            let _g = self.c.state.lock().unwrap();
            self.c.rx.store(false, SeqCst);
            self.c.space.notify_all();
        }
    }

    impl<T> fmt::Debug for Receiver<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Receiver").finish_non_exhaustive()
        }
    }

    /// `rx.iter()` and `for x in &rx`: recv until every sender is gone.
    pub struct Iter<'a, T> {
        rx: &'a Receiver<T>,
    }

    impl<'a, T> Iterator for Iter<'a, T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            match self.rx.recv() {
                Ok(t) => Some(t),
                Err(_) => None,
            }
        }
    }

    impl<'a, T> fmt::Debug for Iter<'a, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Iter").field("rx", &self.rx).finish()
        }
    }

    /// `rx.try_iter()`: the items queued now.
    pub struct TryIter<'a, T> {
        rx: &'a Receiver<T>,
    }

    impl<'a, T> Iterator for TryIter<'a, T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            match self.rx.try_recv() {
                Ok(t) => Some(t),
                Err(_) => None,
            }
        }
    }

    impl<'a, T> fmt::Debug for TryIter<'a, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("TryIter").field("rx", &self.rx).finish()
        }
    }

    /// `for x in rx`.
    pub struct IntoIter<T> {
        rx: Receiver<T>,
    }

    impl<T> Iterator for IntoIter<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            match self.rx.recv() {
                Ok(t) => Some(t),
                Err(_) => None,
            }
        }
    }

    impl<T> fmt::Debug for IntoIter<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("IntoIter").field("rx", &self.rx).finish()
        }
    }

    impl<T> IntoIterator for Receiver<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        fn into_iter(self) -> IntoIter<T> {
            IntoIter { rx: self }
        }
    }

    impl<'a, T> IntoIterator for &'a Receiver<T> {
        type Item = T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }

    /// std's: the value a send to a closed channel gives back.
    #[derive(PartialEq, Eq, Clone, Copy)]
    pub struct SendError<T>(pub T);

    impl<T> fmt::Debug for SendError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("SendError").finish_non_exhaustive()
        }
    }

    impl<T> fmt::Display for SendError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("sending on a closed channel")
        }
    }

    #[derive(PartialEq, Eq, Clone, Copy, Debug)]
    pub struct RecvError;

    impl fmt::Display for RecvError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("receiving on a closed channel")
        }
    }

    #[derive(PartialEq, Eq, Clone, Copy, Debug)]
    pub enum TryRecvError {
        Empty,
        Disconnected,
    }

    impl fmt::Display for TryRecvError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match *self {
                TryRecvError::Empty => f.write_str("receiving on an empty channel"),
                TryRecvError::Disconnected => f.write_str("receiving on a closed channel"),
            }
        }
    }

    impl From<RecvError> for TryRecvError {
        fn from(_: RecvError) -> TryRecvError {
            TryRecvError::Disconnected
        }
    }

    #[derive(PartialEq, Eq, Clone, Copy, Debug)]
    pub enum RecvTimeoutError {
        Timeout,
        Disconnected,
    }

    impl fmt::Display for RecvTimeoutError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match *self {
                RecvTimeoutError::Timeout => f.write_str("timed out waiting on channel"),
                RecvTimeoutError::Disconnected => f.write_str("channel is empty and sending half is closed"),
            }
        }
    }

    impl From<RecvError> for RecvTimeoutError {
        fn from(_: RecvError) -> RecvTimeoutError {
            RecvTimeoutError::Disconnected
        }
    }

    #[derive(PartialEq, Eq, Clone, Copy)]
    pub enum TrySendError<T> {
        Full(T),
        Disconnected(T),
    }

    impl<T> fmt::Debug for TrySendError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match *self {
                TrySendError::Full(..) => f.debug_tuple("TrySendError::Full").finish_non_exhaustive(),
                TrySendError::Disconnected(..) => f.debug_tuple("TrySendError::Disconnected").finish_non_exhaustive(),
            }
        }
    }

    impl<T> fmt::Display for TrySendError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match *self {
                TrySendError::Full(..) => f.write_str("sending on a full channel"),
                TrySendError::Disconnected(..) => f.write_str("sending on a closed channel"),
            }
        }
    }

    impl<T> From<SendError<T>> for TrySendError<T> {
        fn from(e: SendError<T>) -> TrySendError<T> {
            TrySendError::Disconnected(e.0)
        }
    }
}

// ---- RwLock ----

/// The futex word's writer value (anything else is the reader count).
const WRITER: u32 = 0xffff_ffff;

/// std's reader-writer lock: a futex word holding the readers' count or
/// WRITER; an unlock wakes every waiter (readers and writers recheck).
pub struct RwLock<T> {
    state: AtomicU32,
    data: UnsafeCell<T>,
}

unsafe impl<T: Send> Send for RwLock<T> {}
unsafe impl<T: Send + Sync> Sync for RwLock<T> {}

pub struct RwLockReadGuard<'a, T> {
    lock: &'a RwLock<T>,
}

pub struct RwLockWriteGuard<'a, T> {
    lock: &'a RwLock<T>,
}

unsafe impl<'a, T: Sync> Sync for RwLockReadGuard<'a, T> {}
unsafe impl<'a, T: Sync> Sync for RwLockWriteGuard<'a, T> {}

impl<T> RwLock<T> {
    pub const fn new(t: T) -> RwLock<T> {
        RwLock { state: AtomicU32::new(0), data: UnsafeCell::new(t) }
    }

    fn try_shared(&self) -> bool {
        let s = self.state.load(SeqCst);
        s < WRITER - 1 && self.state.compare_exchange(s, s + 1, SeqCst, SeqCst).is_ok()
    }

    fn wait_state(&self, s: u32) {
        unsafe { rs_futex_wait(self.state.as_ptr() as *const u32, s, u64::MAX) };
    }

    fn wake_all(&self) {
        unsafe { rs_futex_wake(self.state.as_ptr() as *const u32, 0x7fff_ffff) }
    }

    pub fn read(&self) -> Result<RwLockReadGuard<'_, T>, PoisonError<RwLockReadGuard<'_, T>>> {
        loop {
            let s = self.state.load(SeqCst);
            if s == WRITER {
                self.wait_state(s);
            } else if self.state.compare_exchange(s, s + 1, SeqCst, SeqCst).is_ok() {
                return Ok(RwLockReadGuard { lock: self });
            }
        }
    }

    pub fn try_read(&self) -> Result<RwLockReadGuard<'_, T>, TryLockError<RwLockReadGuard<'_, T>>> {
        if self.try_shared() {
            Ok(RwLockReadGuard { lock: self })
        } else {
            Err(TryLockError::WouldBlock)
        }
    }

    pub fn write(&self) -> Result<RwLockWriteGuard<'_, T>, PoisonError<RwLockWriteGuard<'_, T>>> {
        loop {
            let s = self.state.load(SeqCst);
            if s == 0 {
                if self.state.compare_exchange(0, WRITER, SeqCst, SeqCst).is_ok() {
                    return Ok(RwLockWriteGuard { lock: self });
                }
            } else {
                self.wait_state(s);
            }
        }
    }

    pub fn try_write(&self) -> Result<RwLockWriteGuard<'_, T>, TryLockError<RwLockWriteGuard<'_, T>>> {
        if self.state.compare_exchange(0, WRITER, SeqCst, SeqCst).is_ok() {
            Ok(RwLockWriteGuard { lock: self })
        } else {
            Err(TryLockError::WouldBlock)
        }
    }

    pub fn is_poisoned(&self) -> bool {
        false
    }

    pub fn clear_poison(&self) {}

    pub fn into_inner(self) -> LockResult<T> {
        Ok(self.data.into_inner())
    }

    pub fn get_mut(&mut self) -> LockResult<&mut T> {
        Ok(self.data.get_mut())
    }
}

impl<T: Default> Default for RwLock<T> {
    fn default() -> RwLock<T> {
        RwLock::new(T::default())
    }
}

impl<T> From<T> for RwLock<T> {
    fn from(t: T) -> RwLock<T> {
        RwLock::new(t)
    }
}

/// Prints its str unquoted (std's `format_args!("<locked>")` fields).
struct Raw(&'static str);

impl fmt::Debug for Raw {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// std's: `RwLock { data: .., poisoned: false, .. }` (try_read's).
impl<T: fmt::Debug> fmt::Debug for RwLock<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_struct("RwLock");
        if self.try_shared() {
            let g = RwLockReadGuard { lock: self };
            d.field("data", &&*g);
        } else {
            d.field("data", &Raw("<locked>"));
        }
        d.field("poisoned", &false);
        d.finish_non_exhaustive()
    }
}

impl<'a, T> Deref for RwLockReadGuard<'a, T> {
    type Target = T;
    fn deref(&self) -> &T {
        unsafe { &*self.lock.data.get() }
    }
}

impl<'a, T> Drop for RwLockReadGuard<'a, T> {
    fn drop(&mut self) {
        if self.lock.state.fetch_sub(1, SeqCst) == 1 {
            self.lock.wake_all();
        }
    }
}

impl<'a, T: fmt::Debug> fmt::Debug for RwLockReadGuard<'a, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

impl<'a, T: fmt::Display> fmt::Display for RwLockReadGuard<'a, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, f)
    }
}

impl<'a, T> Deref for RwLockWriteGuard<'a, T> {
    type Target = T;
    fn deref(&self) -> &T {
        unsafe { &*self.lock.data.get() }
    }
}

impl<'a, T> DerefMut for RwLockWriteGuard<'a, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.lock.data.get() }
    }
}

impl<'a, T> Drop for RwLockWriteGuard<'a, T> {
    fn drop(&mut self) {
        self.lock.state.store(0, SeqCst);
        self.lock.wake_all();
    }
}

impl<'a, T: fmt::Debug> fmt::Debug for RwLockWriteGuard<'a, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

impl<'a, T: fmt::Display> fmt::Display for RwLockWriteGuard<'a, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, f)
    }
}

// ---- Barrier ----

/// std's: `n` threads wait until all have arrived; the last is the leader.
pub struct Barrier {
    lock: Mutex<(usize, usize)>,
    cvar: Condvar,
    n: usize,
}

pub struct BarrierWaitResult(bool);

impl BarrierWaitResult {
    pub fn is_leader(&self) -> bool {
        self.0
    }
}

impl fmt::Debug for BarrierWaitResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BarrierWaitResult").field("is_leader", &self.0).finish()
    }
}

impl Barrier {
    pub const fn new(n: usize) -> Barrier {
        Barrier { lock: Mutex::new((0, 0)), cvar: Condvar::new(), n }
    }

    /// (count, generation): the last arrival starts a new generation and
    /// wakes the rest, who wait for the generation to change.
    pub fn wait(&self) -> BarrierWaitResult {
        let mut g = self.lock.lock().unwrap();
        let gen = g.1;
        g.0 += 1;
        if g.0 < self.n {
            while gen == g.1 {
                g = self.cvar.wait(g).unwrap();
            }
            BarrierWaitResult(false)
        } else {
            g.0 = 0;
            g.1 = g.1.wrapping_add(1);
            self.cvar.notify_all();
            BarrierWaitResult(true)
        }
    }
}

impl fmt::Debug for Barrier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Barrier").finish_non_exhaustive()
    }
}

// ---- Once, OnceLock ----

/// Once's futex word: not run, running, running with waiters, done.
const INCOMPLETE: u32 = 0;
const RUNNING: u32 = 1;
const QUEUED: u32 = 2;
const COMPLETE: u32 = 3;

/// std's: runs one initialization, once; the others wait for it.
pub struct Once {
    state: AtomicU32,
}

/// `call_once_force`'s argument (never poisoned here).
pub struct OnceState {
    _p: (),
}

impl OnceState {
    pub fn is_poisoned(&self) -> bool {
        false
    }
}

impl fmt::Debug for OnceState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OnceState").field("poisoned", &false).finish()
    }
}

impl Once {
    pub const fn new() -> Once {
        Once { state: AtomicU32::new(INCOMPLETE) }
    }

    pub fn is_completed(&self) -> bool {
        self.state.load(SeqCst) == COMPLETE
    }

    /// Runs `f` if no one has completed it: done when it returns true;
    /// false leaves it to the next caller.
    pub(crate) fn run<F: FnOnce() -> bool>(&self, f: F) {
        let mut f = Some(f);
        loop {
            let s = self.state.load(SeqCst);
            if s == COMPLETE {
                return;
            }
            if s == INCOMPLETE {
                if self.state.compare_exchange(INCOMPLETE, RUNNING, SeqCst, SeqCst).is_err() {
                    continue;
                }
                let ok = match f.take() {
                    Some(f) => f(),
                    None => false,
                };
                // (a wake whoever waits: `wait` may sleep on INCOMPLETE)
                self.state.store(if ok { COMPLETE } else { INCOMPLETE }, SeqCst);
                unsafe { rs_futex_wake(self.state.as_ptr() as *const u32, 0x7fff_ffff) }
                return;
            }
            if s == RUNNING && self.state.compare_exchange(RUNNING, QUEUED, SeqCst, SeqCst).is_err() {
                continue;
            }
            unsafe { rs_futex_wait(self.state.as_ptr() as *const u32, QUEUED, u64::MAX) };
        }
    }

    pub fn call_once<F: FnOnce()>(&self, f: F) {
        if self.is_completed() {
            return;
        }
        self.run(|| {
            f();
            true
        });
    }

    pub fn call_once_force<F: FnOnce(&OnceState)>(&self, f: F) {
        if self.is_completed() {
            return;
        }
        self.run(|| {
            f(&OnceState { _p: () });
            true
        });
    }

    /// Blocks until it's completed (by another thread).
    pub fn wait(&self) {
        loop {
            let s = self.state.load(SeqCst);
            if s == COMPLETE {
                return;
            }
            if s == RUNNING && self.state.compare_exchange(RUNNING, QUEUED, SeqCst, SeqCst).is_err() {
                continue;
            }
            unsafe { rs_futex_wait(self.state.as_ptr() as *const u32, if s == INCOMPLETE { INCOMPLETE } else { QUEUED }, u64::MAX) };
        }
    }
}

impl fmt::Debug for Once {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Once").finish_non_exhaustive()
    }
}

/// std's: a value set once (by `set` or `get_or_init`), then shared.
pub struct OnceLock<T> {
    once: Once,
    value: UnsafeCell<Option<T>>,
}

unsafe impl<T: Send> Send for OnceLock<T> {}
unsafe impl<T: Send + Sync> Sync for OnceLock<T> {}

impl<T> OnceLock<T> {
    pub const fn new() -> OnceLock<T> {
        OnceLock { once: Once::new(), value: UnsafeCell::new(None) }
    }

    pub fn get(&self) -> Option<&T> {
        if self.once.is_completed() {
            unsafe { (*self.value.get()).as_ref() }
        } else {
            None
        }
    }

    pub fn get_mut(&mut self) -> Option<&mut T> {
        self.value.get_mut().as_mut()
    }

    pub fn wait(&self) -> &T {
        self.once.wait();
        match self.get() {
            Some(v) => v,
            None => panic!("OnceLock: completed without a value"),
        }
    }

    pub fn set(&self, value: T) -> Result<(), T> {
        let mut v = Some(value);
        self.get_or_init(|| match v.take() {
            Some(x) => x,
            None => panic!("OnceLock: set's value taken twice"),
        });
        match v {
            Some(x) => Err(x),
            None => Ok(()),
        }
    }

    pub fn get_or_init<F: FnOnce() -> T>(&self, f: F) -> &T {
        if !self.once.is_completed() {
            let slot = self.value.get();
            self.once.run(|| {
                unsafe { *slot = Some(f()) };
                true
            });
        }
        match self.get() {
            Some(v) => v,
            None => panic!("OnceLock: completed without a value"),
        }
    }

    pub fn into_inner(self) -> Option<T> {
        self.value.into_inner()
    }

    pub fn take(&mut self) -> Option<T> {
        self.once = Once::new();
        self.value.get_mut().take()
    }
}

impl<T> Default for OnceLock<T> {
    fn default() -> OnceLock<T> {
        OnceLock::new()
    }
}

impl<T> From<T> for OnceLock<T> {
    fn from(value: T) -> OnceLock<T> {
        let c = OnceLock::new();
        let _ = c.set(value);
        c
    }
}

impl<T: Clone> Clone for OnceLock<T> {
    fn clone(&self) -> OnceLock<T> {
        let c = OnceLock::new();
        if let Some(v) = self.get() {
            let _ = c.set(v.clone());
        }
        c
    }
}

impl<T: PartialEq> PartialEq for OnceLock<T> {
    fn eq(&self, other: &OnceLock<T>) -> bool {
        self.get() == other.get()
    }
}

impl<T: Eq> Eq for OnceLock<T> {}

/// std's: `OnceLock(value)`, or `OnceLock(<uninit>)`.
impl<T: fmt::Debug> fmt::Debug for OnceLock<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_tuple("OnceLock");
        match self.get() {
            Some(v) => {
                d.field(v);
            }
            None => {
                d.field(&Raw("<uninit>"));
            }
        }
        d.finish()
    }
}
