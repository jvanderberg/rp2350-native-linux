//! `std::thread` (G245, threads L1; contract 3.5.7): spawn and Builder
//! over rs_thread_spawn (a generic trampoline, `tramp::<F, T>`, takes the
//! boxed closure and its result packet), JoinHandle, scope with a
//! `'env`-only signature (no HRTB: the elided `&Scope` is higher-ranked
//! already), sleep, yield_now, and current() / Thread / ThreadId.
//!
//! rsc has no unwinding: a panic in any thread ends the process with 101,
//! so `join()` never returns `Err`. current() finds the calling thread
//! by its stack: each spawned thread registers its stack's range (the
//! runtime allocates every stack apart) and is found by a local's address;
//! anything else is main (`ThreadId(1)`, named "main", as std's).

use super::boxed::{box_free, Box};
use super::cell::UnsafeCell;
use super::clone::Clone;
use super::fmt;
use super::intrinsics::{ptr_read, rs_sleep, rs_thread_drop, rs_thread_join, rs_thread_spawn, rs_yield};
use super::io;
use super::marker::PhantomData;
use super::ops::Drop;
use super::option::Option::{self, None, Some};
use super::result::Result::{Err, Ok};
use super::string::String;
use super::sync::atomic::{Atomic, AtomicBool, AtomicUsize, Ordering::SeqCst};
use super::sync::{Arc, Mutex};
use super::time::Duration;
use super::vec::Vec;

/// std's (main is 1; spawned threads count from 2 in spawn order).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ThreadId(u64);

/// A thread's id and name (std's is shared; a clone here).
#[derive(Clone)]
pub struct Thread {
    id: ThreadId,
    name: Option<String>,
}

impl Thread {
    pub fn id(&self) -> ThreadId {
        self.id
    }

    pub fn name(&self) -> Option<&str> {
        match &self.name {
            Some(n) => Some(n.as_str()),
            None => None,
        }
    }
}

impl fmt::Debug for Thread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Thread").field("id", &self.id).field("name", &self.name()).finish_non_exhaustive()
    }
}

/// std's `thread::Result`: the error is a panic's payload, which rsc
/// never makes (no unwinding); its Debug is std's for `Box<dyn Any>`.
pub type Result<T> = super::result::Result<T, Box<Payload>>;

pub struct Payload;

impl fmt::Debug for Payload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Any { .. }")
    }
}

// std's statics here are literals in `static mut`s: one with a run-time
// initializer (G242) isn't initialized in a crate built against a
// separate libstd (G257), and rsc puts a plain static, with no
// UnsafeCell analysis, in read-only data.
static mut NEXT_ID: AtomicUsize = Atomic { v: UnsafeCell { value: 2 } };

/// The spawned threads' stacks: (low, high, thread).
static mut STACKS: Mutex<Option<Vec<(usize, usize, Thread)>>> = Mutex { futex: Atomic { v: UnsafeCell { value: 0 } }, data: UnsafeCell { value: None } };

#[allow(static_mut_refs)]
fn next_id() -> &'static AtomicUsize {
    unsafe { &NEXT_ID }
}

#[allow(static_mut_refs)]
fn stacks() -> &'static Mutex<Option<Vec<(usize, usize, Thread)>>> {
    unsafe { &STACKS }
}

fn here() -> usize {
    let b = 0u8;
    &b as *const u8 as usize
}

pub fn current() -> Thread {
    let a = here();
    let g = stacks().lock().unwrap();
    if let Some(v) = &*g {
        for e in v.iter() {
            if a >= e.0 && a < e.1 {
                return e.2.clone();
            }
        }
    }
    Thread { id: ThreadId(1), name: Some(String::from("main")) }
}

pub fn sleep(d: Duration) {
    rs_sleep(d.as_secs(), d.subsec_nanos())
}

pub fn yield_now() {
    rs_yield()
}

struct Packet<T> {
    result: UnsafeCell<Option<T>>,
    done: AtomicBool,
}

unsafe impl<T: Send> Sync for Packet<T> {}

struct Start<F, T> {
    f: F,
    packet: Arc<Packet<T>>,
    thread: Thread,
    stack: usize,
}

/// The new thread's entry: registers its stack (from a local near its
/// top, the stack size below it, less 1 KiB for the frames above), runs
/// the closure, stores the result, and unregisters.
fn tramp<F: FnOnce() -> T, T>(arg: *mut u8) {
    let p = arg as *mut Start<F, T>;
    let Start { f, packet, thread, stack } = unsafe { ptr_read(p as *const Start<F, T>) };
    unsafe { box_free(p) };
    let top = here();
    let id = thread.id;
    {
        let mut g = stacks().lock().unwrap();
        if g.is_none() {
            *g = Some(Vec::new());
        }
        if let Some(v) = &mut *g {
            v.push((top + 1024 - stack, top + 1024, thread));
        }
    }
    let r = f();
    unsafe { *packet.result.get() = Some(r) };
    packet.done.store(true, SeqCst);
    let mut g = stacks().lock().unwrap();
    if let Some(v) = &mut *g {
        v.retain(|e| e.2.id != id);
    }
}

/// Starts `f` on a new thread: (handle, its result packet, its Thread).
fn spawn_raw<F: FnOnce() -> T, T>(name: Option<String>, stack: usize, f: F) -> io::Result<(u32, Arc<Packet<T>>, Thread)> {
    if let Some(n) = &name {
        if n.as_bytes().contains(&0) {
            panic!("thread name may not contain interior null bytes");
        }
    }
    let thread = Thread { id: ThreadId(next_id().fetch_add(1, SeqCst) as u64), name };
    let packet = Arc::new(Packet { result: UnsafeCell::new(None), done: AtomicBool::new(false) });
    // the runtime's: 0 is 64 KiB, at least 16 KiB
    let size = if stack == 0 { 65536 } else if stack < 16384 { 16384 } else { stack };
    let start = Box::into_raw(Box::new(Start { f, packet: packet.clone(), thread: thread.clone(), stack: size })) as *mut u8;
    let (np, nl) = match &thread.name {
        Some(n) => (n.as_bytes().as_ptr(), n.len()),
        None => (super::ptr::null::<u8>(), 0),
    };
    let mut h = 0u32;
    let r = unsafe { rs_thread_spawn(tramp::<F, T>, start, stack, np, nl, &mut h as *mut u32) };
    if r != 0 {
        super::mem::drop(unsafe { Box::from_raw(start as *mut Start<F, T>) });
        return Err(io::Error::from_raw_os_error(r));
    }
    Ok((h, packet, thread))
}

/// The thread's result once it has ended (rs_thread_join returned).
fn take<T>(p: &Arc<Packet<T>>) -> T {
    match unsafe { (*p.result.get()).take() } {
        Some(v) => v,
        None => panic!("a joined thread left no result"),
    }
}

/// std's: join it, or drop it (the thread runs on; reaped later).
pub struct JoinHandle<T> {
    handle: u32,
    packet: Arc<Packet<T>>,
    thread: Thread,
}

impl<T> JoinHandle<T> {
    pub fn join(self) -> Result<T> {
        let mut me = self;
        rs_thread_join(me.handle);
        me.handle = 0;
        Ok(take(&me.packet))
    }

    pub fn thread(&self) -> &Thread {
        &self.thread
    }

    pub fn is_finished(&self) -> bool {
        self.packet.done.load(SeqCst)
    }
}

impl<T> Drop for JoinHandle<T> {
    fn drop(&mut self) {
        if self.handle != 0 {
            rs_thread_drop(self.handle);
        }
    }
}

impl<T> fmt::Debug for JoinHandle<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JoinHandle").finish_non_exhaustive()
    }
}

pub fn spawn<F, T>(f: F) -> JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    Builder::new().spawn(f).expect("failed to spawn thread")
}

/// std's: a name (for panics and `Thread::name`) and a stack size.
#[derive(Debug)]
pub struct Builder {
    name: Option<String>,
    stack_size: Option<usize>,
}

impl Builder {
    pub fn new() -> Builder {
        Builder { name: None, stack_size: None }
    }

    pub fn name(self, name: String) -> Builder {
        Builder { name: Some(name), stack_size: self.stack_size }
    }

    pub fn stack_size(self, size: usize) -> Builder {
        Builder { name: self.name, stack_size: Some(size) }
    }

    pub fn spawn<F, T>(self, f: F) -> io::Result<JoinHandle<T>>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        let stack = match self.stack_size {
            Some(s) => s,
            None => 0,
        };
        match spawn_raw(self.name, stack, f) {
            Ok((handle, packet, thread)) => Ok(JoinHandle { handle, packet, thread }),
            Err(e) => Err(e),
        }
    }

    pub fn spawn_scoped<'scope, 'env, F, T>(self, scope: &'scope Scope<'env>, f: F) -> super::result::Result<ScopedJoinHandle<'scope, T>, io::Error>
    where
        F: FnOnce() -> T + Send + 'env,
        T: Send + 'env,
    {
        let stack = match self.stack_size {
            Some(s) => s,
            None => 0,
        };
        match spawn_raw(self.name, stack, f) {
            Ok((handle, packet, thread)) => {
                scope.live.lock().unwrap().push(Live(handle));
                Ok(ScopedJoinHandle { handle, packet, thread, live: &scope.live })
            }
            Err(e) => Err(e),
        }
    }
}

/// `thread::scope`'s: the threads spawned in it, joined before it ends.
/// std's `Scope<'scope, 'env>` without `'scope` (no HRTB in rsc): a
/// spawned closure must outlive `'env`, the scope body's region.
/// A scoped thread's handle, not yet joined (a type of its own: a
/// `Vec<u32>` instance in std would stand in for a crate's own).
struct Live(u32);

pub struct Scope<'env> {
    live: Mutex<Vec<Live>>,
    _env: PhantomData<&'env mut &'env ()>,
}

pub struct ScopedJoinHandle<'scope, T> {
    handle: u32,
    packet: Arc<Packet<T>>,
    thread: Thread,
    live: &'scope Mutex<Vec<Live>>,
}

impl<'env> Scope<'env> {
    pub fn spawn<'scope, F, T>(&'scope self, f: F) -> ScopedJoinHandle<'scope, T>
    where
        F: FnOnce() -> T + Send + 'env,
        T: Send + 'env,
    {
        Builder::new().spawn_scoped(self, f).expect("failed to spawn thread")
    }
}

impl<'env> fmt::Debug for Scope<'env> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scope").finish_non_exhaustive()
    }
}

impl<'scope, T> ScopedJoinHandle<'scope, T> {
    pub fn join(self) -> Result<T> {
        self.live.lock().unwrap().retain(|h| h.0 != self.handle);
        rs_thread_join(self.handle);
        Ok(take(&self.packet))
    }

    pub fn thread(&self) -> &Thread {
        &self.thread
    }

    pub fn is_finished(&self) -> bool {
        self.packet.done.load(SeqCst)
    }
}

impl<'scope, T> fmt::Debug for ScopedJoinHandle<'scope, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScopedJoinHandle").finish_non_exhaustive()
    }
}

/// Runs `f` with a Scope, then joins every thread spawned in it that
/// wasn't joined yet (in spawn order), and returns `f`'s result.
pub fn scope<'env, F, T>(f: F) -> T
where
    F: FnOnce(&Scope<'env>) -> T,
{
    let s = Scope { live: Mutex::new(Vec::new()), _env: PhantomData };
    let r = f(&s);
    loop {
        let next = {
            let mut g = s.live.lock().unwrap();
            if g.is_empty() {
                None
            } else {
                Some(g.remove(0))
            }
        };
        match next {
            Some(Live(h)) => {
                rs_thread_join(h);
            }
            None => break,
        }
    }
    r
}
