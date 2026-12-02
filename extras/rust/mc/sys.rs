//! sys.rs - safe wrappers over the C library (os_linux.rs / os_macos.rs).
//!
//! Paths and names are byte strings (`&[u8]`), as in C: file names on the
//! board's FAT card come in ISO 8859-1 and need not be UTF-8. Failures
//! return `Err(errno)`.

use crate::os;

/// A NUL-terminated copy of `s`, for passing to C.
pub fn cstr(s: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(s.len() + 1);
    v.extend_from_slice(s);
    v.push(0);
    v
}

/// The bytes of a C string (empty for NULL).
pub fn from_cstr(p: *const u8) -> Vec<u8> {
    if p.is_null() {
        return Vec::new();
    }
    unsafe {
        let n = os::strlen(p);
        std::slice::from_raw_parts(p, n).to_vec()
    }
}

pub fn errno() -> i32 {
    unsafe { *os::errno_ptr() }
}

pub fn strerror(e: i32) -> Vec<u8> {
    from_cstr(unsafe { os::strerror(e) })
}

fn check(r: i32) -> Result<(), i32> {
    if r == 0 {
        Ok(())
    } else {
        Err(errno())
    }
}

// ---- file status --------------------------------------------------------

pub const S_IFMT: u32 = 0o170000;
pub const S_IFDIR: u32 = 0o040000;
pub const S_IFREG: u32 = 0o100000;
pub const S_IFLNK: u32 = 0o120000;
pub const S_IFCHR: u32 = 0o020000;
pub const S_IFBLK: u32 = 0o060000;
pub const S_IFIFO: u32 = 0o010000;
pub const S_IFSOCK: u32 = 0o140000;

pub fn s_isdir(m: u32) -> bool {
    m & S_IFMT == S_IFDIR
}
pub fn s_isreg(m: u32) -> bool {
    m & S_IFMT == S_IFREG
}
pub fn s_islnk(m: u32) -> bool {
    m & S_IFMT == S_IFLNK
}
pub fn s_ischr(m: u32) -> bool {
    m & S_IFMT == S_IFCHR
}
pub fn s_isblk(m: u32) -> bool {
    m & S_IFMT == S_IFBLK
}
pub fn s_isfifo(m: u32) -> bool {
    m & S_IFMT == S_IFIFO
}
pub fn s_issock(m: u32) -> bool {
    m & S_IFMT == S_IFSOCK
}

#[derive(Clone, Copy)]
pub struct Stat {
    pub dev: u64,
    pub ino: u64,
    pub mode: u32,
    pub size: i64,
    pub atime: i64,
    pub mtime: i64,
}

fn stat_of(b: &[u8]) -> Stat {
    let (dev, ino, mode, size, atime, mtime) = os::stat_fields(b);
    Stat { dev, ino, mode, size, atime, mtime }
}

pub fn stat(path: &[u8]) -> Result<Stat, i32> {
    let p = cstr(path);
    let mut b = [0u8; 256];
    check(unsafe { os::stat(p.as_ptr(), b.as_mut_ptr()) })?;
    Ok(stat_of(&b))
}

pub fn lstat(path: &[u8]) -> Result<Stat, i32> {
    let p = cstr(path);
    let mut b = [0u8; 256];
    check(unsafe { os::lstat(p.as_ptr(), b.as_mut_ptr()) })?;
    Ok(stat_of(&b))
}

pub fn fstat(fd: i32) -> Result<Stat, i32> {
    let mut b = [0u8; 256];
    check(unsafe { os::fstat(fd, b.as_mut_ptr()) })?;
    Ok(stat_of(&b))
}

/// (free, total) bytes of the filesystem holding `path`.
pub fn fs_space(path: &[u8]) -> Option<(i64, i64)> {
    let p = cstr(path);
    let mut b = [0u8; 256];
    if unsafe { os::statvfs(p.as_ptr(), b.as_mut_ptr()) } != 0 {
        return None;
    }
    Some(os::statvfs_space(&b))
}

pub fn on_fat(path: &[u8]) -> bool {
    let p = cstr(path);
    os::is_fat(p.as_ptr())
}

pub fn is_dir(path: &[u8]) -> bool {
    match stat(path) {
        Ok(st) => s_isdir(st.mode),
        Err(_) => false,
    }
}

// ---- directories ----------------------------------------------------------

/// The names in a directory, in readdir order, "." and ".." included.
pub fn read_dir(path: &[u8]) -> Result<Vec<Vec<u8>>, i32> {
    let p = cstr(path);
    let d = unsafe { os::opendir(p.as_ptr()) };
    if d.is_null() {
        return Err(errno());
    }
    let mut names = Vec::new();
    loop {
        let de = unsafe { os::readdir(d) };
        if de.is_null() {
            break;
        }
        names.push(from_cstr(unsafe { de.add(os::DIRENT_NAME) } as *const u8));
    }
    unsafe { os::closedir(d) };
    Ok(names)
}

pub fn mkdir(path: &[u8], mode: u32) -> Result<(), i32> {
    let p = cstr(path);
    check(unsafe { os::mkdir(p.as_ptr(), mode) })
}

pub fn rmdir(path: &[u8]) -> Result<(), i32> {
    let p = cstr(path);
    check(unsafe { os::rmdir(p.as_ptr()) })
}

pub fn unlink(path: &[u8]) -> Result<(), i32> {
    let p = cstr(path);
    check(unsafe { os::unlink(p.as_ptr()) })
}

pub fn rename(from: &[u8], to: &[u8]) -> Result<(), i32> {
    let a = cstr(from);
    let b = cstr(to);
    check(unsafe { os::rename(a.as_ptr(), b.as_ptr()) })
}

pub fn chmod(path: &[u8], mode: u32) -> Result<(), i32> {
    let p = cstr(path);
    check(unsafe { os::chmod(p.as_ptr(), mode) })
}

pub fn symlink(target: &[u8], path: &[u8]) -> Result<(), i32> {
    let t = cstr(target);
    let p = cstr(path);
    check(unsafe { os::symlink(t.as_ptr(), p.as_ptr()) })
}

pub fn mkfifo(path: &[u8], mode: u32) -> Result<(), i32> {
    let p = cstr(path);
    check(unsafe { os::mkfifo(p.as_ptr(), mode) })
}

pub fn readlink(path: &[u8]) -> Result<Vec<u8>, i32> {
    let p = cstr(path);
    let mut buf = vec![0u8; 4096];
    let n = unsafe { os::readlink(p.as_ptr(), buf.as_mut_ptr(), buf.len() - 1) };
    if n < 0 {
        return Err(errno());
    }
    buf.truncate(n as usize);
    Ok(buf)
}

/// Set the access and modification times (whole seconds).
pub fn utimes(path: &[u8], atime: i64, mtime: i64) {
    let p = cstr(path);
    let tv: [i64; 4] = [atime, 0, mtime, 0];
    unsafe { os::utimes(p.as_ptr(), tv.as_ptr()) };
}

pub fn access_x(path: &[u8]) -> Result<(), i32> {
    let p = cstr(path);
    check(unsafe { os::access(p.as_ptr(), 1) })
}

pub fn getcwd() -> Option<Vec<u8>> {
    let mut buf = vec![0u8; 4096];
    let r = unsafe { os::getcwd(buf.as_mut_ptr(), buf.len()) };
    if r.is_null() {
        return None;
    }
    Some(from_cstr(buf.as_ptr()))
}

pub fn geteuid() -> u32 {
    unsafe { os::geteuid() }
}

/// Shell wildcard match (fnmatch(3) with no flags).
pub fn fnmatch(pattern: &[u8], name: &[u8]) -> bool {
    let p = cstr(pattern);
    let n = cstr(name);
    unsafe { os::fnmatch(p.as_ptr(), n.as_ptr(), 0) == 0 }
}

// ---- files --------------------------------------------------------------

pub fn open_read(path: &[u8]) -> Result<i32, i32> {
    let p = cstr(path);
    let fd = unsafe { os::open(p.as_ptr(), 0) };
    if fd < 0 {
        Err(errno())
    } else {
        Ok(fd)
    }
}

/// open(path, O_WRONLY | O_CREAT | O_TRUNC, mode), which is creat(2).
pub fn create(path: &[u8], mode: u32) -> Result<i32, i32> {
    let p = cstr(path);
    let fd = unsafe { os::creat(p.as_ptr(), mode) };
    if fd < 0 {
        Err(errno())
    } else {
        Ok(fd)
    }
}

/// read(2), retried on EINTR.
pub fn read(fd: i32, buf: &mut [u8]) -> Result<usize, i32> {
    loop {
        let n = unsafe { os::read(fd, buf.as_mut_ptr(), buf.len()) };
        if n >= 0 {
            return Ok(n as usize);
        }
        let e = errno();
        if e != os::EINTR {
            return Err(e);
        }
    }
}

/// write(2) of all of buf, retried on EINTR; Err on a short write.
pub fn write_all(fd: i32, buf: &[u8]) -> Result<(), i32> {
    let mut off = 0;
    while off < buf.len() {
        let n = unsafe { os::write(fd, buf[off..].as_ptr(), buf.len() - off) };
        if n < 0 {
            let e = errno();
            if e == os::EINTR {
                continue;
            }
            return Err(e);
        }
        if n == 0 {
            return Err(os::EINVAL);
        }
        off += n as usize;
    }
    Ok(())
}

pub fn close(fd: i32) -> Result<(), i32> {
    check(unsafe { os::close(fd) })
}

// ---- time ---------------------------------------------------------------

pub fn now() -> i64 {
    unsafe { os::time(std::ptr::null_mut()) }
}

/// Local time: [sec, min, hour, mday, mon, year].
pub fn localtime(t: i64) -> Option<[i32; 6]> {
    let p = unsafe { os::localtime(&t) };
    if p.is_null() {
        return None;
    }
    let f = unsafe { std::slice::from_raw_parts(p, 6) };
    Some([f[0], f[1], f[2], f[3], f[4], f[5]])
}

/// Monotonic time in microseconds.
pub fn now_us() -> i64 {
    let mut b = [0u8; 16];
    unsafe { os::clock_gettime(os::CLOCK_MONOTONIC, b.as_mut_ptr()) };
    os::timespec_us(&b)
}
