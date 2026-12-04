//! os_macos.rs - the same interface as os_linux.rs for macOS on arm64,
//! only so the port can be checked with rustc on the Mac against an X
//! server there. tinyrust never sees this file.
#![allow(dead_code)]

pub type CLong = i64;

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

/// struct sockaddr_un: BSD's length byte, then the family
#[repr(C)]
pub struct SockaddrUn {
    pub len: u8,
    pub family: u8,
    pub path: [u8; 104],
}

impl SockaddrUn {
    pub fn new() -> SockaddrUn {
        SockaddrUn { len: 106, family: AF_UNIX as u8, path: [0; 104] }
    }
}

/// struct addrinfo (BSD: ai_canonname before ai_addr)
#[repr(C)]
pub struct Addrinfo {
    pub flags: i32,
    pub family: i32,
    pub socktype: i32,
    pub protocol: i32,
    pub addrlen: u32,
    pub canonname: *mut u8,
    pub addr: *mut u8,
    pub next: *mut Addrinfo,
}

pub fn sa_family(b: &[u8]) -> i32 {
    b[1] as i32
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
    #[link_name = "open"]
    fn open_v(path: *const u8, flags: i32, ...) -> i32;
    pub fn execvp(file: *const u8, argv: *const *const u8) -> i32;
    pub fn _exit(status: i32);
    pub fn clock_gettime(clock: i32, ts: *mut Timespec) -> i32;
    pub fn nanosleep(req: *const Timespec, rem: *mut Timespec) -> i32;
}

pub unsafe fn open(path: *const u8, flags: i32, mode: i32) -> i32 {
    unsafe { open_v(path, flags, mode) }
}

pub const AF_UNIX: i32 = 1;
pub const AF_INET: i32 = 2;
pub const AF_INET6: i32 = 30;
pub const SOCK_STREAM: i32 = 1;
pub const IPPROTO_TCP: i32 = 6;
pub const TCP_NODELAY: i32 = 1;
pub const POLLIN: i16 = 1;
pub const O_RDWR: i32 = 2;
pub const CLOCK_MONOTONIC: i32 = 6;
