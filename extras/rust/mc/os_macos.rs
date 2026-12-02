//! os_macos.rs - the same interface as os_linux.rs for macOS on arm64,
//! only so the port can be checked with rustc on the Mac. tinyrust never sees
//! this file (it is behind `#[cfg(target_os = "macos")]`), so it may use
//! what tinyrust can't, such as variadic declarations (ioctl).
#![allow(dead_code)]

extern "C" {
    pub fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    pub fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    pub fn close(fd: i32) -> i32;
    pub fn open(path: *const u8, flags: i32, ...) -> i32;
    pub fn creat(path: *const u8, mode: u32) -> i32;
    pub fn poll(fds: *mut u8, n: u32, timeout: i32) -> i32;
    pub fn isatty(fd: i32) -> i32;
    pub fn tcgetattr(fd: i32, t: *mut u8) -> i32;
    pub fn tcsetattr(fd: i32, act: i32, t: *const u8) -> i32;
    #[link_name = "ioctl"]
    fn ioctl_v(fd: i32, req: u64, ...) -> i32;
    pub fn stat(path: *const u8, buf: *mut u8) -> i32;
    pub fn lstat(path: *const u8, buf: *mut u8) -> i32;
    pub fn fstat(fd: i32, buf: *mut u8) -> i32;
    pub fn statvfs(path: *const u8, buf: *mut u8) -> i32;
    pub fn opendir(path: *const u8) -> *mut u8;
    pub fn readdir(d: *mut u8) -> *mut u8;
    pub fn closedir(d: *mut u8) -> i32;
    pub fn readlink(path: *const u8, buf: *mut u8, n: usize) -> isize;
    pub fn symlink(target: *const u8, path: *const u8) -> i32;
    pub fn mkfifo(path: *const u8, mode: u32) -> i32;
    #[link_name = "mkdir"]
    fn mkdir16(path: *const u8, mode: u16) -> i32;
    pub fn rmdir(path: *const u8) -> i32;
    pub fn unlink(path: *const u8) -> i32;
    pub fn rename(from: *const u8, to: *const u8) -> i32;
    #[link_name = "chmod"]
    fn chmod16(path: *const u8, mode: u16) -> i32;
    pub fn utimes(path: *const u8, tv: *const i64) -> i32;
    pub fn access(path: *const u8, mode: i32) -> i32;
    pub fn chdir(path: *const u8) -> i32;
    pub fn getcwd(buf: *mut u8, n: usize) -> *mut u8;
    pub fn geteuid() -> u32;
    pub fn fork() -> i32;
    pub fn execvp(file: *const u8, argv: *const *const u8) -> i32;
    pub fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    pub fn _exit(code: i32) -> !;
    pub fn signal(sig: i32, handler: usize) -> usize;
    #[allow(clashing_extern_declarations)]
    #[link_name = "signal"]
    pub fn signal_fn(sig: i32, handler: extern "C" fn(i32)) -> usize;
    pub fn strerror(e: i32) -> *const u8;
    pub fn strlen(s: *const u8) -> usize;
    fn __error() -> *mut i32;
    pub fn fnmatch(pattern: *const u8, s: *const u8, flags: i32) -> i32;
    pub fn time(t: *mut i64) -> i64;
    pub fn localtime(t: *const i64) -> *const i32;
    pub fn clock_gettime(clock: i32, ts: *mut u8) -> i32;
    pub fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    pub fn munmap(addr: *mut u8, len: usize) -> i32;
    /// regex_t is a byte buffer (128 bytes is room enough).
    pub fn regcomp(re: *mut u8, pattern: *const u8, flags: i32) -> i32;
    pub fn regexec(re: *const u8, s: *const u8, nmatch: usize, pmatch: *mut u8, flags: i32) -> i32;
    pub fn regfree(re: *mut u8);
}

pub unsafe fn ioctl(fd: i32, req: u32, arg: *mut u8) -> i32 {
    ioctl_v(fd, req as u64, arg)
}

pub unsafe fn mkdir(path: *const u8, mode: u32) -> i32 {
    mkdir16(path, mode as u16)
}

pub unsafe fn chmod(path: *const u8, mode: u32) -> i32 {
    chmod16(path, mode as u16)
}

pub unsafe fn errno_ptr() -> *mut i32 {
    __error()
}

pub const EINTR: i32 = 4;
pub const EAGAIN: i32 = 35;
pub const EEXIST: i32 = 17;
pub const EXDEV: i32 = 18;
pub const ENOTDIR: i32 = 20;
pub const EISDIR: i32 = 21;
pub const EINVAL: i32 = 22;
pub const ENAMETOOLONG: i32 = 63;
pub const ENOTSUP: i32 = 45;

pub const SIGHUP: i32 = 1;
pub const SIGINT: i32 = 2;
pub const SIGQUIT: i32 = 3;
pub const SIGPIPE: i32 = 13;
pub const SIGTERM: i32 = 15;
pub const SIGWINCH: i32 = 28;

pub const TIOCGWINSZ: u32 = 0x40087468;
pub const TCSANOW: i32 = 0;
pub const TCSAFLUSH: i32 = 2;
pub const REG_EXTENDED: i32 = 1;
pub const REG_NOSUB: i32 = 4;
pub const CLOCK_MONOTONIC: i32 = 6;

pub const TERMIOS_SIZE: usize = 72;
pub const STAT_SIZE: usize = 144;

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

/// struct stat (64-bit inodes): st_dev i32 @0, st_mode u16 @4, st_ino
/// @8, st_atimespec @32, st_mtimespec @48, st_size @96.
pub fn stat_fields(b: &[u8]) -> (u64, u64, u32, i64, i64, i64) {
    (
        get_u32(b, 0) as u64,
        get_u64(b, 8),
        get_u16(b, 4),
        get_u64(b, 96) as i64,
        get_u64(b, 32) as i64,
        get_u64(b, 48) as i64,
    )
}

/// struct statvfs: f_bsize, f_frsize (unsigned long), then f_blocks,
/// f_bfree, f_bavail (u32).
pub fn statvfs_space(b: &[u8]) -> (i64, i64) {
    let frsize = get_u64(b, 8) as i64;
    (get_u32(b, 24) as i64 * frsize, get_u32(b, 16) as i64 * frsize)
}

pub fn is_fat(_path: *const u8) -> bool {
    false
}

/// struct dirent: d_ino, d_seekoff (u64), d_reclen, d_namlen (u16),
/// d_type, d_name.
pub const DIRENT_NAME: usize = 21;

/// struct termios: tcflag_t is 8 bytes; c_iflag @0, c_lflag @24, c_cc[20]
/// @32 (VMIN 16, VTIME 17).
pub fn make_raw(t: &mut [u8]) {
    let lflag = get_u32(t, 24) & !(0x100 | 0x8 | 0x80 | 0x400);
    set_u32(t, 24, lflag);
    let iflag = get_u32(t, 0) & !(0x200 | 0x100 | 0x40 | 0x20 | 0x2);
    set_u32(t, 0, iflag);
    t[32 + 16] = 1;
    t[32 + 17] = 0;
}

pub fn make_cbreak(t: &mut [u8]) {
    let lflag = get_u32(t, 24) & !(0x100 | 0x8);
    set_u32(t, 24, lflag);
    t[32 + 16] = 1;
    t[32 + 17] = 0;
}

pub fn winsize(b: &[u8]) -> (i32, i32) {
    (get_u16(b, 0) as i32, get_u16(b, 2) as i32)
}

pub fn timespec_us(b: &[u8]) -> i64 {
    get_u64(b, 0) as i64 * 1000000 + get_u64(b, 8) as i64 / 1000
}
