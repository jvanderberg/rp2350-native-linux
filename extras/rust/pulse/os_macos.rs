//! os_macos.rs - the same interface as os_linux.rs for macOS on arm64,
//! only so the port can be checked with rustc on the Mac. tinyrust never sees
//! this file (it is behind `#[cfg(target_os = "macos")]`), so it may use
//! what tinyrust can't, such as variadic declarations (ioctl, fcntl: on arm64
//! macOS variadic arguments go on the stack, so fixed ones would not do).
#![allow(dead_code)]

pub type CLong = i64;
pub type CULong = u64;
pub type Tcflag = u64;

#[repr(C)]
pub struct Timespec {
    pub sec: i64,
    pub nsec: CLong,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Termios {
    pub iflag: Tcflag,
    pub oflag: Tcflag,
    pub cflag: Tcflag,
    pub lflag: Tcflag,
    pub cc: [u8; 20],
    pub ispeed: u64,
    pub ospeed: u64,
}

impl Termios {
    pub fn zero() -> Termios {
        Termios { iflag: 0, oflag: 0, cflag: 0, lflag: 0, cc: [0; 20], ispeed: 0, ospeed: 0 }
    }
}

#[repr(C)]
pub struct Winsize {
    pub row: u16,
    pub col: u16,
    pub xpixel: u16,
    pub ypixel: u16,
}

#[repr(C)]
pub struct Pollfd {
    pub fd: i32,
    pub events: i16,
    pub revents: i16,
}

#[repr(C)]
pub struct Sigaction {
    pub handler: extern "C" fn(i32),
    pub mask: u32,
    pub flags: i32,
}

impl Sigaction {
    pub fn new(handler: extern "C" fn(i32)) -> Sigaction {
        Sigaction { handler, mask: 0, flags: 0 }
    }
}

#[repr(C)]
pub struct Utsname {
    pub sysname: [u8; 256],
    pub nodename: [u8; 256],
    pub release: [u8; 256],
    pub version: [u8; 256],
    pub machine: [u8; 256],
}

impl Utsname {
    pub fn zero() -> Utsname {
        Utsname { sysname: [0; 256], nodename: [0; 256], release: [0; 256], version: [0; 256], machine: [0; 256] }
    }
}

#[repr(C)]
pub struct Statvfs {
    pub bsize: CULong,
    pub frsize: CULong,
    pub blocks: u32,
    pub bfree: u32,
    pub bavail: u32,
    pub files: u32,
    pub ffree: u32,
    pub favail: u32,
    pub fsid: CULong,
    pub flag: CULong,
    pub namemax: CULong,
}

impl Statvfs {
    pub fn zero() -> Statvfs {
        Statvfs { bsize: 0, frsize: 0, blocks: 0, bfree: 0, bavail: 0, files: 0, ffree: 0, favail: 0, fsid: 0, flag: 0, namemax: 0 }
    }
}

extern "C" {
    pub fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    pub fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    pub fn poll(fds: *mut Pollfd, n: u32, timeout: i32) -> i32;
    pub fn isatty(fd: i32) -> i32;
    pub fn tcgetattr(fd: i32, t: *mut Termios) -> i32;
    pub fn tcsetattr(fd: i32, act: i32, t: *const Termios) -> i32;
    #[link_name = "ioctl"]
    fn ioctl_v(fd: i32, req: u64, ...) -> i32;
    #[link_name = "fcntl"]
    fn fcntl_v(fd: i32, cmd: i32, ...) -> i32;
    pub fn sigaction(sig: i32, act: *const Sigaction, old: *mut Sigaction) -> i32;
    pub fn uname(u: *mut Utsname) -> i32;
    pub fn sysconf(name: i32) -> CLong;
    pub fn statvfs(path: *const u8, s: *mut Statvfs) -> i32;
    pub fn clock_gettime(clock: i32, ts: *mut Timespec) -> i32;
    pub fn nanosleep(req: *const Timespec, rem: *mut Timespec) -> i32;
}

pub unsafe fn ioctl(fd: i32, req: u32, arg: *mut Winsize) -> i32 {
    ioctl_v(fd, req as u64, arg)
}

pub unsafe fn fcntl(fd: i32, cmd: i32, arg: i32) -> i32 {
    fcntl_v(fd, cmd, arg)
}

pub const SIGHUP: i32 = 1;
pub const SIGINT: i32 = 2;
pub const SIGTERM: i32 = 15;
pub const SIGWINCH: i32 = 28;

pub const TIOCGWINSZ: u32 = 0x40087468;
pub const TCSANOW: i32 = 0;
pub const ICANON: Tcflag = 0x100;
pub const ECHO: Tcflag = 0x8;
pub const VMIN: usize = 16;
pub const VTIME: usize = 17;
pub const F_GETFL: i32 = 3;
pub const F_SETFL: i32 = 4;
pub const O_NONBLOCK: i32 = 4;
pub const POLLIN: i16 = 1;
pub const CLOCK_MONOTONIC: i32 = 6;
pub const SC_PAGESIZE: i32 = 29;
