//! The operating system interface. The board implementation uses raw ARM
//! EABI system calls (`src/bin/rsc/arm.rs`, as claude-remote/src/sys.rs
//! does); the host one uses std (`src/bin/host.rs`). Owner: the infra
//! workstream (rsc/README.md).

use alloc::string::String;
use alloc::vec::Vec;

/// An errno-style failure: the Linux errno value (2 = ENOENT, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Errno(pub i32);

pub const ENOENT: Errno = Errno(2);
pub const EIO: Errno = Errno(5);
pub const ENOMEM: Errno = Errno(12);
pub const EINVAL: Errno = Errno(22);
pub const ENOSYS: Errno = Errno(38);

/// A file open for reading at offsets (std.rmeta, read on demand rather
/// than kept whole in memory). Closed when dropped.
pub trait FileAt {
    /// Its size in bytes, when it was opened.
    fn len(&mut self) -> u64;
    /// Fill `buf` from offset `off`; a short read is an error (EIO).
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<(), Errno>;
    /// Write `data` at the end ([`Sys::scratch_file`]'s); ENOSYS for a
    /// file opened to read.
    fn append(&mut self, _data: &[u8]) -> Result<(), Errno> {
        Err(ENOSYS)
    }
}

pub trait Sys {
    /// The whole file.
    fn read_file(&mut self, path: &str) -> Result<Vec<u8>, Errno>;
    /// Creates or truncates the file (mode 0644) and writes all of `data`.
    fn write_file(&mut self, path: &str, data: &[u8]) -> Result<(), Errno>;
    /// Creates or truncates the file (mode 0644) and writes what `f` hands
    /// its writer, in pieces (an object streamed from its tables, never
    /// whole in memory on the board). By default the pieces are collected
    /// and [`write_file`](Sys::write_file)n.
    fn write_file_with(&mut self, path: &str, f: &mut dyn FnMut(&mut dyn FnMut(&[u8]))) -> Result<(), Errno> {
        let mut v = Vec::new();
        f(&mut |b: &[u8]| v.extend_from_slice(b));
        self.write_file(path, &v)
    }
    /// Removes a file; a missing one is not an error.
    fn remove_file(&mut self, path: &str) -> Result<(), Errno>;
    /// Unbuffered writes to fd 1 and fd 2. The caller does the buffering.
    fn stdout(&mut self, s: &[u8]);
    fn stderr(&mut self, s: &str);
    fn getenv(&mut self, name: &str) -> Option<String>;
    /// Run a program (the linker) and wait for it: its exit status, or
    /// 128 + the signal that ended it. `argv[0]` is the path to execute.
    /// The child gets this process's environment plus `env` on top.
    fn spawn_wait(&mut self, argv: &[&str], env: &[(&str, &str)]) -> Result<i32, Errno>;
    /// Replace this process with `argv` (as [`spawn_wait`](Sys::spawn_wait)
    /// runs it): returns only on failure, ENOSYS where there is no exec
    /// (the caller spawns instead).
    fn exec(&mut self, _argv: &[&str], _env: &[(&str, &str)]) -> Errno {
        ENOSYS
    }
    /// Peak memory in KiB (getrusage `ru_maxrss` on Linux), for
    /// `-Z time-passes`; 0 when unknown.
    fn peak_kib(&mut self) -> u32;
    /// A monotonic clock in microseconds, for `-Z time-passes`.
    fn now_us(&mut self) -> u64;
    /// The allocator's (bytes mapped now, most ever mapped), where rsc has
    /// its own allocator (the board); None on the host.
    fn heap_stats(&mut self) -> Option<(usize, usize)>;
    /// The running executable's path (`/proc/self/exe`), to find the
    /// runtime relative to it (plan 6.1); None when unknown.
    fn exe_path(&mut self) -> Option<String> {
        None
    }
    /// Make a directory (mode 0755); one that already exists is fine.
    fn mkdir(&mut self, _path: &str) -> Result<(), Errno> {
        Err(EINVAL)
    }
    /// A new scratch file in `dir` (plan 4.1), to append to and read back:
    /// removed as it is made (the open file stays), so it is gone however
    /// the process ends. ENOSYS where there is none (the caller keeps the
    /// data in memory).
    fn scratch_file(&mut self, _dir: &str) -> Result<alloc::boxed::Box<dyn FileAt>, Errno> {
        Err(ENOSYS)
    }
    /// Open a file to read at offsets ([`FileAt`]); ENOSYS where there is
    /// none (the caller reads the whole file instead).
    fn open_at(&mut self, _path: &str) -> Result<alloc::boxed::Box<dyn FileAt>, Errno> {
        Err(ENOSYS)
    }
}

/// Called at each level of the recursions over a program's expressions
/// (typeck's, the IR builder's): on the board, when less than
/// `STACK_RESERVE` of the stack is left, rsc stops with an error
/// (`rsc_stack_full`, the board binary's) instead of faulting below the data
/// window. The stack is [0x11000000, the data): 64 KiB (link-arm.x). The
/// parser's MAX_DEPTH bounds nesting; this catches what it lets through but
/// the later passes can't hold (about 1.2 KiB of stack a level). The host's
/// stack is large: nothing.
#[inline(always)]
pub fn stack_check() {
    #[cfg(all(feature = "board", target_arch = "arm"))]
    {
        const STACK_BOTTOM: usize = 0x1100_0000;
        const STACK_RESERVE: usize = 12 << 10;
        let sp: usize;
        unsafe { core::arch::asm!("mov {}, sp", out(reg) sp, options(nomem, nostack, preserves_flags)) };
        if sp < STACK_BOTTOM + STACK_RESERVE {
            extern "Rust" {
                fn rsc_stack_full() -> !;
            }
            unsafe { rsc_stack_full() }
        }
    }
}

/// A short description of an errno value, for messages.
pub fn errno_text(e: Errno) -> &'static str {
    match e.0 {
        1 => "operation not permitted",
        2 => "no such file or directory",
        5 => "I/O error",
        8 => "exec format error",
        9 => "bad file descriptor",
        12 => "out of memory",
        13 => "permission denied",
        17 => "file exists",
        20 => "not a directory",
        21 => "is a directory",
        22 => "invalid argument",
        24 => "too many open files",
        26 => "text file busy",
        27 => "file too large",
        28 => "no space left on device",
        30 => "read-only file system",
        36 => "file name too long",
        _ => "error",
    }
}
