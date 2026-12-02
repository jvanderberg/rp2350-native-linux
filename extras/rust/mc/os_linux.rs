//! os_linux.rs - the C library on the board: musl, 32-bit Arm, 64-bit
//! time_t. This is the half of the system interface tinyrust compiles.
//!
//! Every call is an `extern "C"` declaration whose parameters are scalars
//! or raw pointers (tinyrust has no `#[repr(C)]` structs), so C structures are
//! plain byte buffers and the functions below read their fields at the
//! offsets of musl's arm headers (/usr/lib/atrans/include/bits/*.h).
//!
//! musl's 32-bit ports keep the old 32-bit-time functions under the plain
//! names and redirect the headers to `__*_time64` versions (`__REDIR` in
//! sys/stat.h, time.h, sys/time.h); `#[link_name]` does the same here.
#![allow(dead_code)]

extern "C" {
    pub fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    pub fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    pub fn close(fd: i32) -> i32;
    /// The two-argument form only (no O_CREAT): open(2) is variadic.
    pub fn open(path: *const u8, flags: i32) -> i32;
    pub fn creat(path: *const u8, mode: u32) -> i32;
    pub fn poll(fds: *mut u8, n: u32, timeout: i32) -> i32;
    pub fn isatty(fd: i32) -> i32;
    pub fn tcgetattr(fd: i32, t: *mut u8) -> i32;
    pub fn tcsetattr(fd: i32, act: i32, t: *const u8) -> i32;
    pub fn ioctl(fd: i32, req: u32, arg: *mut u8) -> i32;
    #[link_name = "__stat_time64"]
    pub fn stat(path: *const u8, buf: *mut u8) -> i32;
    #[link_name = "__lstat_time64"]
    pub fn lstat(path: *const u8, buf: *mut u8) -> i32;
    #[link_name = "__fstat_time64"]
    pub fn fstat(fd: i32, buf: *mut u8) -> i32;
    pub fn statvfs(path: *const u8, buf: *mut u8) -> i32;
    pub fn statfs(path: *const u8, buf: *mut u8) -> i32;
    pub fn opendir(path: *const u8) -> *mut u8;
    pub fn readdir(d: *mut u8) -> *mut u8;
    pub fn closedir(d: *mut u8) -> i32;
    pub fn readlink(path: *const u8, buf: *mut u8, n: usize) -> isize;
    pub fn symlink(target: *const u8, path: *const u8) -> i32;
    pub fn mkfifo(path: *const u8, mode: u32) -> i32;
    pub fn mkdir(path: *const u8, mode: u32) -> i32;
    pub fn rmdir(path: *const u8) -> i32;
    pub fn unlink(path: *const u8) -> i32;
    pub fn rename(from: *const u8, to: *const u8) -> i32;
    pub fn chmod(path: *const u8, mode: u32) -> i32;
    /// tv: two struct timevals, {i64 sec, i64 usec} each.
    #[link_name = "__utimes_time64"]
    pub fn utimes(path: *const u8, tv: *const i64) -> i32;
    pub fn access(path: *const u8, mode: i32) -> i32;
    pub fn chdir(path: *const u8) -> i32;
    pub fn getcwd(buf: *mut u8, n: usize) -> *mut u8;
    pub fn geteuid() -> u32;
    pub fn fork() -> i32;
    pub fn execvp(file: *const u8, argv: *const *const u8) -> i32;
    pub fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    pub fn _exit(code: i32) -> !;
    /// SIG_DFL (0) or SIG_IGN (1); `signal_fn` installs a handler.
    pub fn signal(sig: i32, handler: usize) -> usize;
    #[allow(clashing_extern_declarations)]
    #[link_name = "signal"]
    pub fn signal_fn(sig: i32, handler: extern "C" fn(i32)) -> usize;
    pub fn strerror(e: i32) -> *const u8;
    pub fn strlen(s: *const u8) -> usize;
    pub fn __errno_location() -> *mut i32;
    pub fn fnmatch(pattern: *const u8, s: *const u8, flags: i32) -> i32;
    #[link_name = "__time64"]
    pub fn time(t: *mut i64) -> i64;
    /// Returns a struct tm: ints sec, min, hour, mday, mon, year, ...
    #[link_name = "__localtime64"]
    pub fn localtime(t: *const i64) -> *const i32;
    #[link_name = "__clock_gettime64"]
    pub fn clock_gettime(clock: i32, ts: *mut u8) -> i32;
    pub fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    pub fn munmap(addr: *mut u8, len: usize) -> i32;
    /// regex_t is a byte buffer (128 bytes is room enough).
    pub fn regcomp(re: *mut u8, pattern: *const u8, flags: i32) -> i32;
    pub fn regexec(re: *const u8, s: *const u8, nmatch: usize, pmatch: *mut u8, flags: i32) -> i32;
    pub fn regfree(re: *mut u8);
}

pub unsafe fn errno_ptr() -> *mut i32 {
    __errno_location()
}

pub const EINTR: i32 = 4;
pub const EAGAIN: i32 = 11;
pub const EEXIST: i32 = 17;
pub const EXDEV: i32 = 18;
pub const ENOTDIR: i32 = 20;
pub const EISDIR: i32 = 21;
pub const EINVAL: i32 = 22;
pub const ENAMETOOLONG: i32 = 36;
pub const ENOTSUP: i32 = 95;

pub const SIGHUP: i32 = 1;
pub const SIGINT: i32 = 2;
pub const SIGQUIT: i32 = 3;
pub const SIGPIPE: i32 = 13;
pub const SIGTERM: i32 = 15;
pub const SIGWINCH: i32 = 28;

pub const TIOCGWINSZ: u32 = 0x5413;
pub const TCSANOW: i32 = 0;
pub const TCSAFLUSH: i32 = 2;
pub const REG_EXTENDED: i32 = 1;
pub const REG_NOSUB: i32 = 8;
pub const CLOCK_MONOTONIC: i32 = 1;

pub const TERMIOS_SIZE: usize = 60;
pub const STAT_SIZE: usize = 152;

fn get_u16(b: &[u8], at: usize) -> u32 {
    b[at] as u32 | (b[at + 1] as u32) << 8
}

fn get_u32(b: &[u8], at: usize) -> u32 {
    b[at] as u32 | (b[at + 1] as u32) << 8 | (b[at + 2] as u32) << 16 | (b[at + 3] as u32) << 24
}

fn set_u32(b: &mut [u8], at: usize, v: u32) {
    b[at] = v as u8;
    b[at + 1] = (v >> 8) as u8;
    b[at + 2] = (v >> 16) as u8;
    b[at + 3] = (v >> 24) as u8;
}

fn get_u64(b: &[u8], at: usize) -> u64 {
    get_u32(b, at) as u64 | (get_u32(b, at + 4) as u64) << 32
}

/// struct stat (bits/stat.h): st_dev u64 @0, st_mode @16, st_size @48,
/// st_ino @96, st_atim @104, st_mtim @120 (64-bit tv_sec first).
pub fn stat_fields(b: &[u8]) -> (u64, u64, u32, i64, i64, i64) {
    (
        get_u64(b, 0),
        get_u64(b, 96),
        get_u32(b, 16),
        get_u64(b, 48) as i64,
        get_u64(b, 104) as i64,
        get_u64(b, 120) as i64,
    )
}

/// struct statvfs: f_bsize, f_frsize (unsigned long), then f_blocks,
/// f_bfree, f_bavail (u64). Returns (free, total) bytes.
pub fn statvfs_space(b: &[u8]) -> (i64, i64) {
    let frsize = get_u32(b, 4) as i64;
    (get_u64(b, 24) as i64 * frsize, get_u64(b, 8) as i64 * frsize)
}

/// Is the filesystem FAT? struct statfs starts with f_type.
pub fn is_fat(path: *const u8) -> bool {
    let mut b = [0u8; 128];
    unsafe { statfs(path, b.as_mut_ptr()) == 0 && get_u32(&b, 0) == 0x4d44 }
}

/// struct dirent: d_ino u64, d_off i64, d_reclen u16, d_type u8, d_name.
pub const DIRENT_NAME: usize = 19;

/// struct termios: c_iflag @0, c_oflag, c_cflag, c_lflag @12, c_line,
/// c_cc[32] @17 (VTIME 5, VMIN 6).
/// mc's raw mode: no echo, no line editing, no signals from ^C/^Z, no
/// ^S/^Q flow control (^S is quick search), no CR->NL translation.
pub fn make_raw(t: &mut [u8]) {
    let lflag = get_u32(t, 12) & !(0o2 | 0o10 | 0o1 | 0o100000);
    set_u32(t, 12, lflag);
    let iflag = get_u32(t, 0) & !(0o2000 | 0o400 | 0o100 | 0o40 | 0o2);
    set_u32(t, 0, iflag);
    t[17 + 6] = 1;
    t[17 + 5] = 0;
}

/// Wait-for-a-key mode: no line editing, no echo, one byte at a time.
pub fn make_cbreak(t: &mut [u8]) {
    let lflag = get_u32(t, 12) & !(0o2 | 0o10);
    set_u32(t, 12, lflag);
    t[17 + 6] = 1;
    t[17 + 5] = 0;
}

/// struct winsize: ws_row, ws_col (u16).
pub fn winsize(b: &[u8]) -> (i32, i32) {
    (get_u16(b, 0) as i32, get_u16(b, 2) as i32)
}

/// struct timespec from clock_gettime: i64 tv_sec, long tv_nsec.
pub fn timespec_us(b: &[u8]) -> i64 {
    get_u64(b, 0) as i64 * 1000000 + get_u32(b, 8) as i64 / 1000
}
