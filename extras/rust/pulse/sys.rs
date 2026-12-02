//! sys.rs - safe wrappers over the C library (os_linux.rs / os_macos.rs)
//! and std's file reading.

use crate::os;
use std::fs::File;
use std::io::Read;

/// CLOCK_MONOTONIC in microseconds.
pub fn now_us() -> i64 {
    let mut ts = os::Timespec { sec: 0, nsec: 0 };
    unsafe { os::clock_gettime(os::CLOCK_MONOTONIC, &mut ts) };
    ts.sec * 1000000 + ts.nsec as i64 / 1000
}

pub fn sleep_ms(ms: i64) {
    let ts = os::Timespec { sec: ms / 1000, nsec: (ms % 1000 * 1000000) as os::CLong };
    let mut rem = os::Timespec { sec: 0, nsec: 0 };
    unsafe { os::nanosleep(&ts, &mut rem) };
}

/// Up to n - 1 bytes of a file, as C pulse reads it into a char[n]; None
/// if it can't be opened.
pub fn read_file(path: &str, n: usize) -> Option<Vec<u8>> {
    let mut f = match File::open(path) {
        Ok(f) => f,
        Err(_) => return None,
    };
    let mut buf = vec![0u8; n - 1];
    let mut len = 0;
    while len < n - 1 {
        match f.read(&mut buf[len..]) {
            Ok(0) | Err(_) => break,
            Ok(r) => len += r,
        }
    }
    buf.truncate(len);
    Some(buf)
}

/// The page size in KiB (4 if sysconf doesn't know).
pub fn page_kb() -> u64 {
    let pg = unsafe { os::sysconf(os::SC_PAGESIZE) };
    if pg > 0 {
        pg as u64 / 1024
    } else {
        4
    }
}

/// A NUL-terminated C char array as a String.
fn c_field(b: &[u8]) -> String {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    // tinyrust gap G253: see data.rs clip()
    String::from_utf8_lossy(&b[..n]).to_string()
}

pub struct Uts {
    pub nodename: String,
    pub release: String,
    pub machine: String,
}

pub fn uname() -> Uts {
    let mut u = os::Utsname::zero();
    unsafe { os::uname(&mut u) };
    Uts { nodename: c_field(&u.nodename), release: c_field(&u.release), machine: c_field(&u.machine) }
}

/// (total, used) bytes of the filesystem holding `path`.
pub fn fs_usage(path: &str) -> Option<(u64, u64)> {
    let mut p = Vec::with_capacity(path.len() + 1);
    p.extend_from_slice(path.as_bytes());
    p.push(0);
    let mut s = os::Statvfs::zero();
    if unsafe { os::statvfs(p.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let fr = s.frsize as u64;
    Some((s.blocks as u64 * fr, (s.blocks as u64 - s.bfree as u64) * fr))
}

/// C's atoi: optional blanks and sign, then digits.
pub fn atoi(s: &[u8]) -> i64 {
    let mut i = 0;
    while i < s.len() && (s[i] == b' ' || s[i] == b'\t' || s[i] == b'\n') {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        neg = s[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    while i < s.len() && s[i].is_ascii_digit() {
        v = v.wrapping_mul(10).wrapping_add((s[i] - b'0') as i64);
        i += 1;
    }
    if neg {
        -v
    } else {
        v
    }
}
