//! os_linux.rs - the C library on the board: musl, 32-bit Arm, 64-bit
//! time_t. This is the half of the system interface tinyrust compiles.
//!
//! C structures are `#[repr(C)]` structs laid out as in musl's arm headers
//! (/usr/lib/atrans/include). musl's 32-bit ports keep the old 32-bit-time
//! functions under the plain names and redirect the headers to
//! `__*_time64` versions (`__REDIR` in time.h); `#[link_name]` does the
//! same here. tinyrust has no variadic declarations, so `ioctl` and `fcntl` are
//! declared with three fixed arguments: on the board's EABI a variadic
//! call passes them the same way.
#![allow(dead_code)]

pub type CLong = i32;
pub type CULong = u32;
pub type Tcflag = u32;

/// struct timespec under _REDIR_TIME64: a 64-bit tv_sec, a long tv_nsec,
/// then padding (the struct is 8-aligned, so repr(C) adds it).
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
    pub line: u8,
    pub cc: [u8; 32],
    pub ispeed: u32,
    pub ospeed: u32,
}

impl Termios {
    pub fn zero() -> Termios {
        Termios { iflag: 0, oflag: 0, cflag: 0, lflag: 0, line: 0, cc: [0; 32], ispeed: 0, ospeed: 0 }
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

/// struct sigaction: the handler union, a 128-byte sigset_t, sa_flags and
/// sa_restorer (which musl fills in itself).
#[repr(C)]
pub struct Sigaction {
    pub handler: extern "C" fn(i32),
    pub mask: [u32; 32],
    pub flags: i32,
    pub restorer: usize,
}

impl Sigaction {
    pub fn new(handler: extern "C" fn(i32)) -> Sigaction {
        Sigaction { handler, mask: [0; 32], flags: 0, restorer: 0 }
    }
}

#[repr(C)]
pub struct Utsname {
    pub sysname: [u8; 65],
    pub nodename: [u8; 65],
    pub release: [u8; 65],
    pub version: [u8; 65],
    pub machine: [u8; 65],
    pub domainname: [u8; 65],
}

impl Utsname {
    pub fn zero() -> Utsname {
        Utsname {
            sysname: [0; 65],
            nodename: [0; 65],
            release: [0; 65],
            version: [0; 65],
            machine: [0; 65],
            domainname: [0; 65],
        }
    }
}

/// struct statvfs: fsblkcnt_t and fsfilcnt_t are 64-bit in musl; after
/// f_fsid comes an unnamed bit-field that pads it to two ints.
#[repr(C)]
pub struct Statvfs {
    pub bsize: CULong,
    pub frsize: CULong,
    pub blocks: u64,
    pub bfree: u64,
    pub bavail: u64,
    pub files: u64,
    pub ffree: u64,
    pub favail: u64,
    pub fsid: CULong,
    pub fsid_pad: u32,
    pub flag: CULong,
    pub namemax: CULong,
    pub fstype: u32,
    pub reserved: [i32; 5],
}

impl Statvfs {
    pub fn zero() -> Statvfs {
        Statvfs {
            bsize: 0,
            frsize: 0,
            blocks: 0,
            bfree: 0,
            bavail: 0,
            files: 0,
            ffree: 0,
            favail: 0,
            fsid: 0,
            fsid_pad: 0,
            flag: 0,
            namemax: 0,
            fstype: 0,
            reserved: [0; 5],
        }
    }
}

extern "C" {
    pub fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    pub fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    pub fn poll(fds: *mut Pollfd, n: u32, timeout: i32) -> i32;
    pub fn isatty(fd: i32) -> i32;
    pub fn tcgetattr(fd: i32, t: *mut Termios) -> i32;
    pub fn tcsetattr(fd: i32, act: i32, t: *const Termios) -> i32;
    pub fn ioctl(fd: i32, req: u32, arg: *mut Winsize) -> i32;
    pub fn fcntl(fd: i32, cmd: i32, arg: i32) -> i32;
    pub fn sigaction(sig: i32, act: *const Sigaction, old: *mut Sigaction) -> i32;
    pub fn uname(u: *mut Utsname) -> i32;
    pub fn sysconf(name: i32) -> CLong;
    pub fn statvfs(path: *const u8, s: *mut Statvfs) -> i32;
    #[link_name = "__clock_gettime64"]
    pub fn clock_gettime(clock: i32, ts: *mut Timespec) -> i32;
    #[link_name = "__nanosleep_time64"]
    pub fn nanosleep(req: *const Timespec, rem: *mut Timespec) -> i32;
}

pub const SIGHUP: i32 = 1;
pub const SIGINT: i32 = 2;
pub const SIGTERM: i32 = 15;
pub const SIGWINCH: i32 = 28;

pub const TIOCGWINSZ: u32 = 0x5413;
pub const TCSANOW: i32 = 0;
pub const ICANON: Tcflag = 0o2;
pub const ECHO: Tcflag = 0o10;
pub const VTIME: usize = 5;
pub const VMIN: usize = 6;
pub const F_GETFL: i32 = 3;
pub const F_SETFL: i32 = 4;
pub const O_NONBLOCK: i32 = 0o4000;
pub const POLLIN: i16 = 1;
pub const CLOCK_MONOTONIC: i32 = 1;
pub const SC_PAGESIZE: i32 = 30;
