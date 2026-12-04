//! os_linux.rs - the C library on the board: musl, 32-bit Arm, 64-bit
//! time_t. This is the half of the system interface tinyrust compiles.
//!
//! C structures are `#[repr(C)]` structs laid out as in musl's arm
//! headers. musl's 32-bit ports redirect the time functions to
//! `__*_time64` versions; `#[link_name]` does the same here.
#![allow(dead_code)]

pub type CLong = i32;

/// struct timespec under _REDIR_TIME64: a 64-bit tv_sec, a long tv_nsec.
#[repr(C)]
pub struct Timespec {
    pub sec: i64,
    pub nsec: CLong,
}

#[repr(C)]
pub struct Pollfd {
    pub fd: i32,
    pub events: i16,
    pub revents: i16,
}

/// struct sockaddr_un
#[repr(C)]
pub struct SockaddrUn {
    pub family: u16,
    pub path: [u8; 108],
}

impl SockaddrUn {
    pub fn new() -> SockaddrUn {
        SockaddrUn { family: AF_UNIX as u16, path: [0; 108] }
    }
}

/// struct addrinfo (musl: ai_addr before ai_canonname)
#[repr(C)]
pub struct Addrinfo {
    pub flags: i32,
    pub family: i32,
    pub socktype: i32,
    pub protocol: i32,
    pub addrlen: u32,
    pub addr: *mut u8,
    pub canonname: *mut u8,
    pub next: *mut Addrinfo,
}

/// The family of a sockaddr in a buffer (getpeername's): its first two
/// bytes, native order.
pub fn sa_family(b: &[u8]) -> i32 {
    (b[0] as i32) | (b[1] as i32) << 8
}

extern "C" {
    pub fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    pub fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    pub fn close(fd: i32) -> i32;
    pub fn poll(fds: *mut Pollfd, n: u32, timeout: i32) -> i32;
    pub fn socket(domain: i32, kind: i32, protocol: i32) -> i32;
    pub fn connect(fd: i32, addr: *const u8, len: u32) -> i32;
    pub fn setsockopt(fd: i32, level: i32, name: i32, val: *const i32, len: u32) -> i32;
    pub fn getpeername(fd: i32, addr: *mut u8, len: *mut u32) -> i32;
    pub fn getaddrinfo(host: *const u8, service: *const u8, hints: *const Addrinfo, res: *mut *mut Addrinfo) -> i32;
    pub fn freeaddrinfo(res: *mut Addrinfo);
    pub fn gethostname(name: *mut u8, len: usize) -> i32;
    pub fn ttyname_r(fd: i32, buf: *mut u8, len: usize) -> i32;
    pub fn kill(pid: i32, sig: i32) -> i32;
    pub fn fork() -> i32;
    pub fn setsid() -> i32;
    pub fn dup2(old: i32, new: i32) -> i32;
    pub fn open(path: *const u8, flags: i32, mode: i32) -> i32;
    pub fn execvp(file: *const u8, argv: *const *const u8) -> i32;
    pub fn _exit(status: i32);
    #[link_name = "__clock_gettime64"]
    pub fn clock_gettime(clock: i32, ts: *mut Timespec) -> i32;
    #[link_name = "__nanosleep_time64"]
    pub fn nanosleep(req: *const Timespec, rem: *mut Timespec) -> i32;
}

pub const AF_UNIX: i32 = 1;
pub const AF_INET: i32 = 2;
pub const AF_INET6: i32 = 10;
pub const SOCK_STREAM: i32 = 1;
pub const IPPROTO_TCP: i32 = 6;
pub const TCP_NODELAY: i32 = 1;
pub const POLLIN: i16 = 1;
pub const O_RDWR: i32 = 2;
pub const CLOCK_MONOTONIC: i32 = 1;
