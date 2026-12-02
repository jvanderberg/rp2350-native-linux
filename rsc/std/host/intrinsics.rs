//! The host shim for rsc's std-only intrinsics (`std::intrinsics` under
//! rsc). Allocation goes through alloc's global allocator, with a table
//! of live blocks that catches double frees, size or align mismatches and
//! (through `live_blocks`) leaks.

use crate::fmt::Debug;
use alloc::alloc::{alloc, dealloc, Layout};

/// G125's is_copy: on the host (no specialization), "no drop glue", which
/// is exact for the checks' item types (u32, and D, which has a Drop).
pub fn is_copy<T>() -> bool {
    !std::mem::needs_drop::<T>()
}

pub fn needs_drop<T>() -> bool {
    std::mem::needs_drop::<T>()
}

pub fn size_of_val<T: ?Sized>(v: &T) -> usize {
    core::mem::size_of_val(v)
}

pub fn align_of_val<T: ?Sized>(v: &T) -> usize {
    core::mem::align_of_val(v)
}

pub fn size_of<T>() -> usize {
    core::mem::size_of::<T>()
}

pub fn align_of<T>() -> usize {
    core::mem::align_of::<T>()
}

pub fn forget<T>(x: T) {
    core::mem::forget(x)
}

/// Wrapping, as rsc's BinOp::Offset (std-lite steps back by adding
/// usize::MAX - k).
pub unsafe fn ptr_add<T>(p: *mut T, n: usize) -> *mut T {
    p.wrapping_add(n)
}

pub unsafe fn ptr_read<T>(p: *const T) -> T {
    unsafe { core::ptr::read(p) }
}

pub unsafe fn ptr_write<T>(p: *mut T, v: T) {
    unsafe { core::ptr::write(p, v) }
}

pub unsafe fn slice_from_raw_parts<'a, T>(p: *const T, len: usize) -> &'a [T] {
    unsafe { core::slice::from_raw_parts(p, len) }
}

pub unsafe fn slice_from_raw_parts_mut<'a, T>(p: *mut T, len: usize) -> &'a mut [T] {
    unsafe { core::slice::from_raw_parts_mut(p, len) }
}

pub unsafe fn str_from_utf8_unchecked<'a>(b: &'a [u8]) -> &'a str {
    debug_assert!(core::str::from_utf8(b).is_ok());
    unsafe { core::str::from_utf8_unchecked(b) }
}

pub unsafe fn char_from_u32_unchecked(c: u32) -> char {
    core::char::from_u32(c).expect("char_from_u32_unchecked: not a char")
}

// ---- rs_alloc, rs_realloc, rs_dealloc (rsrt.h's semantics) ----

const MAX_LIVE: usize = 4096;
static mut LIVE: [(usize, usize, usize); MAX_LIVE] = [(0, 0, 0); MAX_LIVE];
static mut NLIVE: usize = 0;

fn track(p: *mut u8, size: usize, align: usize) {
    unsafe {
        let live = &mut *core::ptr::addr_of_mut!(LIVE);
        let n = &mut *core::ptr::addr_of_mut!(NLIVE);
        assert!(*n < MAX_LIVE, "rs_alloc shim: too many live blocks");
        live[*n] = (p as usize, size, align);
        *n += 1;
    }
}

fn untrack(p: *mut u8, size: usize, align: usize) {
    unsafe {
        let live = &mut *core::ptr::addr_of_mut!(LIVE);
        let n = &mut *core::ptr::addr_of_mut!(NLIVE);
        for i in 0..*n {
            if live[i].0 == p as usize {
                assert!(live[i].1 == size && live[i].2 == align, "rs_dealloc shim: size/align mismatch: {:?} freed as ({}, {})", live[i], size, align);
                live[i] = live[*n - 1];
                *n -= 1;
                return;
            }
        }
        panic!("rs_dealloc shim: {:p} ({} bytes) is not a live block", p, size);
    }
}

/// The number of live heap blocks (for the test runner's leak check).
pub fn live_blocks() -> usize {
    unsafe { *core::ptr::addr_of!(NLIVE) }
}

pub unsafe fn rs_alloc(size: usize, align: usize) -> *mut u8 {
    if size == 0 {
        return align as *mut u8;
    }
    let p = unsafe { alloc(Layout::from_size_align(size, align).unwrap()) };
    assert!(!p.is_null(), "rs_alloc shim: out of memory");
    unsafe { core::ptr::write_bytes(p, 0xA5, size) };
    track(p, size, align);
    p
}

pub unsafe fn rs_dealloc(p: *mut u8, size: usize, align: usize) {
    if size == 0 {
        return;
    }
    untrack(p, size, align);
    unsafe {
        core::ptr::write_bytes(p, 0xDD, size);
        dealloc(p, Layout::from_size_align(size, align).unwrap());
    }
}

pub unsafe fn rs_realloc(p: *mut u8, old_size: usize, align: usize, new_size: usize) -> *mut u8 {
    unsafe {
        let q = rs_alloc(new_size, align);
        let n = if old_size < new_size { old_size } else { new_size };
        core::ptr::copy_nonoverlapping(p, q, n);
        rs_dealloc(p, old_size, align);
        q
    }
}

// ---- panics: the caller's location, as rsrt.h's rs_panic_* ----

#[track_caller]
pub fn panic_str(msg: &str) -> ! {
    panic!("{}", msg)
}

#[track_caller]
pub fn panic_bounds(index: usize, len: usize) -> ! {
    panic!("index out of bounds: the len is {} but the index is {}", len, index)
}

#[track_caller]
pub fn panic_unwrap_none() -> ! {
    panic!("called `Option::unwrap()` on a `None` value")
}

#[track_caller]
pub fn panic_unwrap_err<E: Debug>(err: &E) -> ! {
    panic!("called `Result::unwrap()` on an `Err` value: {:?}", err)
}

#[track_caller]
pub fn panic_unwrap_err_ok<T: Debug>(ok: &T) -> ! {
    panic!("called `Result::unwrap_err()` on an `Ok` value: {:?}", ok)
}

#[track_caller]
pub fn panic_expect_err<E: Debug>(msg: &str, err: &E) -> ! {
    panic!("{}: {:?}", msg, err)
}

// ---- 3.5.2: files, stdin/stdout/stderr, args (rsrt's sys.c on libc) ----
//
// The same contract: n >= 0, or -errno. The errno numbers are the host's
// (macOS's differ from Linux's from 35 on), so host checks use the ones
// both share.

mod libc {
    extern "C" {
        pub fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
        pub fn write(fd: i32, buf: *const u8, n: usize) -> isize;
        pub fn open(path: *const u8, flags: i32, ...) -> i32;
        pub fn close(fd: i32) -> i32;
        pub fn unlink(path: *const u8) -> i32;
        pub fn setenv(k: *const u8, v: *const u8, overwrite: i32) -> i32;
        pub fn unsetenv(k: *const u8) -> i32;
        pub fn fcntl(fd: i32, cmd: i32, ...) -> i32;
        pub fn strerror(code: i32) -> *const u8;
        pub fn strlen(s: *const u8) -> usize;
        #[cfg(target_os = "macos")]
        pub fn __error() -> *mut i32;
        #[cfg(target_os = "linux")]
        pub fn __errno_location() -> *mut i32;
    }
    #[cfg(target_os = "macos")]
    pub const FLAGS: [i32; 3] = [0x1000000, 0x1000000 | 1 | 0x200 | 0x400, 0x1000000 | 1 | 0x200 | 0x8];
    #[cfg(target_os = "linux")]
    pub const FLAGS: [i32; 3] = [0x80000, 0x80000 | 1 | 0x40 | 0x200, 0x80000 | 1 | 0x40 | 0x400];
    // O_CLOEXEC, O_CREAT, O_TRUNC, O_APPEND, O_EXCL
    #[cfg(target_os = "macos")]
    pub const O: [i32; 5] = [0x1000000, 0x200, 0x400, 0x8, 0x800];
    #[cfg(target_os = "linux")]
    pub const O: [i32; 5] = [0x80000, 0x40, 0x200, 0x400, 0x80];
}

/// runtime/sys.c's open_flags: mode 0x100 | OpenOptions' bits (read 1,
/// write 2, append 4, truncate 8, create 16, create_new 32) as open(2)
/// flags, None for what std rejects.
fn open_flags(b: u32) -> Option<i32> {
    let (rd, wr, ap, tr, cr, cn) = (b & 1 != 0, b & 2 != 0, b & 4 != 0, b & 8 != 0, b & 16 != 0, b & 32 != 0);
    let [cloexec, creat, trunc, append, excl] = libc::O;
    let f = if ap {
        (if rd { 2 } else { 1 }) | append
    } else if wr {
        if rd { 2 } else { 1 }
    } else if rd {
        0
    } else {
        return None;
    };
    if if !wr && !ap { tr || cr || cn } else { ap && tr && !cn } {
        return None;
    }
    let f = f | cloexec;
    Some(if cn { f | creat | excl } else { f | if cr { creat } else { 0 } | if tr { trunc } else { 0 } })
}

fn errno() -> i32 {
    #[cfg(target_os = "macos")]
    unsafe {
        *libc::__error()
    }
    #[cfg(target_os = "linux")]
    unsafe {
        *libc::__errno_location()
    }
}

fn eintr() -> i32 {
    4
}

fn einval() -> i32 {
    22
}

/// A C string of `path` (no NUL inside: std-lite checks first).
fn c_path(path: *const u8, len: usize) -> alloc::vec::Vec<u8> {
    let mut v = alloc::vec::Vec::with_capacity(len + 1);
    v.extend_from_slice(unsafe { core::slice::from_raw_parts(path, len) });
    v.push(0);
    v
}

fn std_err(e: std::io::Error) -> i32 {
    -e.raw_os_error().unwrap_or(5)
}

pub unsafe fn rs_read(fd: i32, p: *mut u8, n: usize) -> i32 {
    loop {
        let r = unsafe { libc::read(fd, p, n) };
        if r >= 0 {
            return r as i32;
        }
        if errno() != eintr() {
            return -errno();
        }
    }
}

pub unsafe fn rs_write_fd(fd: i32, p: *const u8, n: usize) -> i32 {
    let mut done = 0;
    while done < n {
        let r = unsafe { libc::write(fd, p.add(done), n - done) };
        if r >= 0 {
            done += r as usize;
        } else if errno() != eintr() {
            return -errno();
        }
    }
    n as i32
}

pub unsafe fn rs_open(path: *const u8, len: usize, mode: u32) -> i32 {
    let c = c_path(path, len);
    loop {
        let flags = if mode < 3 {
            libc::FLAGS[mode as usize]
        } else if mode & !0x3f == 0x100 {
            match open_flags(mode) {
                Some(f) => f,
                None => return -einval(),
            }
        } else {
            return -einval();
        };
        let r = unsafe { libc::open(c.as_ptr(), flags, 0o666u32) };
        if r >= 0 {
            return r;
        }
        if errno() != eintr() {
            return -errno();
        }
    }
}

pub fn rs_close(fd: i32) -> i32 {
    dirs().retain(|d| d.0 != fd);
    if unsafe { libc::close(fd) } < 0 { -errno() } else { 0 }
}

pub unsafe fn rs_unlink(path: *const u8, len: usize) -> i32 {
    let c = c_path(path, len);
    if unsafe { libc::unlink(c.as_ptr()) } < 0 { -errno() } else { 0 }
}

/// std's own stdin buffer (which stays put between calls).
pub unsafe fn rs_stdin_fill(len: *mut usize) -> *const u8 {
    use std::io::BufRead;
    let stdin = std::io::stdin();
    let mut lock = stdin.lock();
    match lock.fill_buf() {
        Ok(b) => {
            unsafe { *len = b.len() };
            b.as_ptr()
        }
        Err(e) => {
            unsafe { *len = -std_err(e) as usize };
            core::ptr::null()
        }
    }
}

pub fn rs_stdin_consume(n: usize) {
    use std::io::BufRead;
    std::io::stdin().lock().consume(n)
}

/// Into std's stdout, which print! shares.
pub unsafe fn rs_stdout_write(p: *const u8, n: usize) -> i32 {
    use std::io::Write;
    let b = unsafe { core::slice::from_raw_parts(p, n) };
    match std::io::stdout().write_all(b) {
        Ok(()) => n as i32,
        Err(e) => std_err(e),
    }
}

pub fn rs_stdout_try_flush() -> i32 {
    use std::io::Write;
    match std::io::stdout().flush() {
        Ok(()) => 0,
        Err(e) => std_err(e),
    }
}

pub unsafe fn rs_stderr_write(p: *const u8, n: usize) -> i32 {
    use std::io::Write;
    let b = unsafe { core::slice::from_raw_parts(p, n) };
    match std::io::stderr().write_all(b) {
        Ok(()) => n as i32,
        Err(e) => std_err(e),
    }
}

fn argv() -> &'static [alloc::vec::Vec<u8>] {
    use std::os::unix::ffi::OsStringExt;
    static ARGS: std::sync::OnceLock<alloc::vec::Vec<alloc::vec::Vec<u8>>> = std::sync::OnceLock::new();
    ARGS.get_or_init(|| std::env::args_os().map(|a| a.into_vec()).collect())
}

pub fn rs_args_len() -> usize {
    argv().len()
}

pub unsafe fn rs_arg(i: usize, len: *mut usize) -> *const u8 {
    let a = &argv()[i];
    unsafe { *len = a.len() };
    a.as_ptr()
}

/// G110: getenv through std's (the value kept, as environ's would be).
pub unsafe fn rs_getenv(name: *const u8, len: usize, out: *mut *const u8) -> isize {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let n = unsafe { std::slice::from_raw_parts(name, len) };
    if n.is_empty() || n.contains(&b'=') || n.contains(&0) {
        return -1;
    }
    match std::env::var_os(std::ffi::OsStr::from_bytes(n)) {
        None => -1,
        Some(v) => {
            let b: &'static [u8] = std::boxed::Box::leak(v.into_vec().into_boxed_slice());
            unsafe { *out = b.as_ptr() };
            b.len() as isize
        }
    }
}

// ---- G195: env::set_var/remove_var, directories, readlink, fcntl ----

fn bytes<'a>(p: *const u8, n: usize) -> &'a [u8] {
    unsafe { core::slice::from_raw_parts(p, n) }
}

fn os_path(p: *const u8, n: usize) -> &'static std::path::Path {
    use std::os::unix::ffi::OsStrExt;
    std::path::Path::new(std::ffi::OsStr::from_bytes(bytes(p, n)))
}

fn io_ret(r: std::io::Result<()>) -> i32 {
    match r {
        Ok(()) => 0,
        Err(e) => std_err(e),
    }
}

fn bad_key(k: &[u8]) -> bool {
    k.is_empty() || k.contains(&b'=') || k.contains(&0)
}

pub unsafe fn rs_setenv(k: *const u8, klen: usize, v: *const u8, vlen: usize) -> i32 {
    let (kb, vb) = (bytes(k, klen), bytes(v, vlen));
    if bad_key(kb) || vb.contains(&0) {
        return -einval();
    }
    let (kc, vc) = (c_path(k, klen), c_path(v, vlen));
    if unsafe { libc::setenv(kc.as_ptr(), vc.as_ptr(), 1) } < 0 { -errno() } else { 0 }
}

pub unsafe fn rs_unsetenv(k: *const u8, klen: usize) -> i32 {
    if bad_key(bytes(k, klen)) {
        return -einval();
    }
    let kc = c_path(k, klen);
    if unsafe { libc::unsetenv(kc.as_ptr()) } < 0 { -errno() } else { 0 }
}

pub unsafe fn rs_mkdir(path: *const u8, len: usize, mode: u32) -> i32 {
    use std::os::unix::fs::DirBuilderExt;
    io_ret(std::fs::DirBuilder::new().mode(mode).create(os_path(path, len)))
}

pub unsafe fn rs_rmdir(path: *const u8, len: usize) -> i32 {
    io_ret(std::fs::remove_dir(os_path(path, len)))
}

/// The open directories: fd, entries (ino, d_type, name; "." and ".."
/// first, as getdents64 has them), how many are taken.
type Dir = (i32, alloc::vec::Vec<(u64, u8, alloc::vec::Vec<u8>)>, usize);

fn dirs() -> std::sync::MutexGuard<'static, alloc::vec::Vec<Dir>> {
    static DIRS: std::sync::Mutex<alloc::vec::Vec<Dir>> = std::sync::Mutex::new(alloc::vec::Vec::new());
    DIRS.lock().unwrap_or_else(|e| e.into_inner())
}

/// read_dir's entries now (the host has no getdents64), and an fd for them.
pub unsafe fn rs_opendir(path: *const u8, len: usize) -> i32 {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::DirEntryExt;
    let rd = match std::fs::read_dir(os_path(path, len)) {
        Ok(r) => r,
        Err(e) => return std_err(e),
    };
    let mut es = alloc::vec![(0, 4, b".".to_vec()), (0, 4, b"..".to_vec())];
    for e in rd {
        let e = match e {
            Ok(e) => e,
            Err(e) => return std_err(e),
        };
        let t = match e.file_type() {
            Ok(t) if t.is_dir() => 4,
            Ok(t) if t.is_file() => 8,
            Ok(t) if t.is_symlink() => 10,
            _ => 0,
        };
        es.push((e.ino(), t, e.file_name().as_bytes().to_vec()));
    }
    let c = c_path(path, len);
    let fd = unsafe { libc::open(c.as_ptr(), libc::FLAGS[0], 0u32) };
    if fd < 0 {
        return -errno();
    }
    dirs().push((fd, es, 0));
    fd
}

/// getdents64's records (u64 ino, i64 off, u16 reclen, u8 type, the name
/// NUL-terminated, padded to 8).
pub unsafe fn rs_getdents(fd: i32, buf: *mut u8, cap: usize) -> i32 {
    let mut ds = dirs();
    let Some(d) = ds.iter_mut().find(|d| d.0 == fd) else { return -9 };
    let out = unsafe { core::slice::from_raw_parts_mut(buf, cap) };
    let mut n = 0;
    while let Some((ino, t, name)) = d.1.get(d.2) {
        let rl = (19 + name.len() + 1 + 7) & !7;
        if n + rl > cap {
            if n == 0 {
                return -einval();
            }
            break;
        }
        let r = &mut out[n..n + rl];
        r.fill(0);
        r[..8].copy_from_slice(&ino.to_le_bytes());
        r[8..16].copy_from_slice(&((d.2 + 1) as i64).to_le_bytes());
        r[16..18].copy_from_slice(&(rl as u16).to_le_bytes());
        r[18] = *t;
        r[19..19 + name.len()].copy_from_slice(name);
        n += rl;
        d.2 += 1;
    }
    n as i32
}

/// readlink(2); `/proc/self/fd/N` through F_GETPATH on macOS.
pub unsafe fn rs_readlink(path: *const u8, len: usize, out: *mut u8, cap: usize) -> i32 {
    use std::os::unix::ffi::OsStrExt;
    let p = bytes(path, len);
    let target: alloc::vec::Vec<u8> = match p.strip_prefix(b"/proc/self/fd/") {
        #[cfg(target_os = "macos")]
        Some(n) => {
            let fd: i32 = match core::str::from_utf8(n).ok().and_then(|s| s.parse().ok()) {
                Some(f) => f,
                None => return -2,
            };
            let mut b = [0u8; 1024];
            if unsafe { libc::fcntl(fd, 50, b.as_mut_ptr()) } < 0 {
                return -errno();
            }
            b[..b.iter().position(|&c| c == 0).unwrap_or(0)].to_vec()
        }
        _ => match std::fs::read_link(os_path(path, len)) {
            Ok(t) => t.as_os_str().as_bytes().to_vec(),
            Err(e) => return std_err(e),
        },
    };
    let k = target.len().min(cap);
    unsafe { core::ptr::copy_nonoverlapping(target.as_ptr(), out, k) };
    k as i32
}

pub fn rs_fcntl(fd: i32, cmd: i32, arg: i32) -> i32 {
    loop {
        let r = unsafe { libc::fcntl(fd, cmd, arg) };
        if r >= 0 {
            return r;
        }
        if errno() != eintr() {
            return -errno();
        }
    }
}

pub unsafe fn rs_strerror(code: i32, len: *mut usize) -> *const u8 {
    let p = unsafe { libc::strerror(code) };
    unsafe { *len = libc::strlen(p) };
    p
}

// ---- G244: threads (contract 3.5.7), on the host's std ----

/// Spawned threads by handle (index + 1): the host's handles don't fit u32.
static THREADS: std::sync::Mutex<std::vec::Vec<Option<std::thread::JoinHandle<()>>>> = std::sync::Mutex::new(std::vec::Vec::new());

/// The futexes: one lock and condvar for every address (a wake wakes all;
/// waiters recheck, as after a spurious wake-up).
static FUTEX: (std::sync::Mutex<()>, std::sync::Condvar) = (std::sync::Mutex::new(()), std::sync::Condvar::new());

pub unsafe fn rs_thread_spawn(f: fn(*mut u8), arg: *mut u8, stack: usize, name: *const u8, nlen: usize, h: *mut u32) -> i32 {
    let mut b = std::thread::Builder::new();
    if stack != 0 {
        b = b.stack_size(stack.max(16 << 10));
    }
    if nlen != 0 {
        let n = unsafe { core::slice::from_raw_parts(name, nlen) };
        b = b.name(std::string::String::from_utf8_lossy(n).into_owned());
    }
    let a = arg as usize;
    match b.spawn(move || f(a as *mut u8)) {
        Ok(j) => {
            let mut t = THREADS.lock().unwrap();
            t.push(Some(j));
            unsafe { *h = t.len() as u32 };
            0
        }
        Err(e) => e.raw_os_error().unwrap_or(11),
    }
}

fn take_thread(h: u32) -> Option<std::thread::JoinHandle<()>> {
    THREADS.lock().unwrap().get_mut(h as usize - 1).and_then(Option::take)
}

pub fn rs_thread_join(h: u32) -> i32 {
    match take_thread(h).map(|j| j.join()) {
        Some(Ok(())) => 0,
        _ => 22,
    }
}

pub fn rs_thread_drop(h: u32) {
    drop(take_thread(h));
}

/// 0, or Linux's EAGAIN (11) or ETIMEDOUT (110), as the board's.
pub unsafe fn rs_futex_wait(a: *const u32, expect: u32, timeout_ns: u64) -> u32 {
    let g = FUTEX.0.lock().unwrap();
    if unsafe { core::sync::atomic::AtomicU32::from_ptr(a as *mut u32) }.load(core::sync::atomic::Ordering::SeqCst) != expect {
        return 11;
    }
    if timeout_ns == u64::MAX {
        drop(FUTEX.1.wait(g).unwrap());
        return 0;
    }
    let (g, r) = FUTEX.1.wait_timeout(g, core::time::Duration::from_nanos(timeout_ns)).unwrap();
    drop(g);
    if r.timed_out() { 110 } else { 0 }
}

pub unsafe fn rs_futex_wake(_a: *const u32, _n: u32) {
    let _g = FUTEX.0.lock().unwrap();
    FUTEX.1.notify_all();
}

pub unsafe fn rs_atomic_cas(p: *mut u32, old: u32, new: u32) -> u32 {
    use core::sync::atomic::Ordering::SeqCst;
    match unsafe { core::sync::atomic::AtomicU32::from_ptr(p) }.compare_exchange(old, new, SeqCst, SeqCst) {
        Ok(v) | Err(v) => v,
    }
}

/// rsrt.h's RS_RMW_* ops: xchg add sub and or xor nand max min umax umin.
pub unsafe fn rs_atomic_rmw(p: *mut u32, op: u32, v: u32) -> u32 {
    use core::sync::atomic::Ordering::SeqCst;
    let a = unsafe { core::sync::atomic::AtomicU32::from_ptr(p) };
    let s = unsafe { core::sync::atomic::AtomicI32::from_ptr(p as *mut i32) };
    match op {
        0 => a.swap(v, SeqCst),
        1 => a.fetch_add(v, SeqCst),
        2 => a.fetch_sub(v, SeqCst),
        3 => a.fetch_and(v, SeqCst),
        4 => a.fetch_or(v, SeqCst),
        5 => a.fetch_xor(v, SeqCst),
        6 => a.fetch_nand(v, SeqCst),
        7 => s.fetch_max(v as i32, SeqCst) as u32,
        8 => s.fetch_min(v as i32, SeqCst) as u32,
        9 => a.fetch_max(v, SeqCst),
        _ => a.fetch_min(v, SeqCst),
    }
}

pub unsafe fn rs_atomic_load(p: *const u32) -> u32 {
    unsafe { core::sync::atomic::AtomicU32::from_ptr(p as *mut u32) }.load(core::sync::atomic::Ordering::SeqCst)
}

pub unsafe fn rs_atomic_store(p: *mut u32, v: u32) {
    unsafe { core::sync::atomic::AtomicU32::from_ptr(p) }.store(v, core::sync::atomic::Ordering::SeqCst)
}

pub unsafe fn rs_atomic_cas8(p: *mut u8, old: u32, new: u32) -> u32 {
    use core::sync::atomic::Ordering::SeqCst;
    match unsafe { core::sync::atomic::AtomicU8::from_ptr(p) }.compare_exchange(old as u8, new as u8, SeqCst, SeqCst) {
        Ok(v) | Err(v) => v as u32,
    }
}

pub unsafe fn rs_atomic_rmw8(p: *mut u8, op: u32, v: u32) -> u32 {
    use core::sync::atomic::Ordering::SeqCst;
    let a = unsafe { core::sync::atomic::AtomicU8::from_ptr(p) };
    let s = unsafe { core::sync::atomic::AtomicI8::from_ptr(p as *mut i8) };
    let v8 = v as u8;
    (match op {
        0 => a.swap(v8, SeqCst),
        1 => a.fetch_add(v8, SeqCst),
        2 => a.fetch_sub(v8, SeqCst),
        3 => a.fetch_and(v8, SeqCst),
        4 => a.fetch_or(v8, SeqCst),
        5 => a.fetch_xor(v8, SeqCst),
        6 => a.fetch_nand(v8, SeqCst),
        7 => s.fetch_max(v8 as i8, SeqCst) as u8,
        8 => s.fetch_min(v8 as i8, SeqCst) as u8,
        9 => a.fetch_max(v8, SeqCst),
        _ => a.fetch_min(v8, SeqCst),
    }) as u32
}

pub unsafe fn rs_atomic_load8(p: *const u8) -> u32 {
    unsafe { core::sync::atomic::AtomicU8::from_ptr(p as *mut u8) }.load(core::sync::atomic::Ordering::SeqCst) as u32
}

pub unsafe fn rs_atomic_store8(p: *mut u8, v: u32) {
    unsafe { core::sync::atomic::AtomicU8::from_ptr(p) }.store(v as u8, core::sync::atomic::Ordering::SeqCst)
}

pub fn rs_sleep(secs: u64, nanos: u32) {
    std::thread::sleep(core::time::Duration::new(secs, nanos));
}

pub fn rs_yield() {
    std::thread::yield_now();
}
