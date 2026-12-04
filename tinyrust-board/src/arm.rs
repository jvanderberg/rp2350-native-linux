//! Linux system calls for the board: 32-bit Arm EABI, 64-bit time only, as
//! claude-remote/src/sys.rs has them. And `ArmSys`, the `Sys` the driver
//! runs on.

use alloc::string::String;
use alloc::vec::Vec;
use core::arch::asm;
use tinyrust::sys::{Errno, FileAt, Sys, EINVAL, EIO, ENOMEM};

const AT_FDCWD: isize = -100;
const O_RDONLY: usize = 0;
const O_WRONLY: usize = 1;
const O_RDWR: usize = 2;
const O_EXCL: usize = 0o200;
const O_CREAT: usize = 0o100;
const O_TRUNC: usize = 0o1000;
const O_CLOEXEC: usize = 0o2000000;
const EINTR: i32 = 4;

mod nr {
    pub const READ: usize = 3;
    pub const GETPID: usize = 20;
    pub const EXECVE: usize = 11;
    pub const PREAD64: usize = 180;
    pub const WRITE: usize = 4;
    pub const CLOSE: usize = 6;
    pub const GETRUSAGE: usize = 77;
    pub const MUNMAP: usize = 91;
    pub const MMAP2: usize = 192;
    pub const EXIT_GROUP: usize = 248;
    pub const WAITID: usize = 280;
    pub const OPENAT: usize = 322;
    pub const MKDIRAT: usize = 323;
    pub const READLINKAT: usize = 332;
    pub const UNLINKAT: usize = 328;
    pub const STATX: usize = 397;
    pub const CLOCK_GETTIME64: usize = 403;
}

/// svc 0 with the number in r7. r7 is the Thumb frame pointer, which asm!
/// may not name, so the number goes in through another register.
#[inline(always)]
unsafe fn raw(nr: usize, a: [usize; 6]) -> isize {
    let ret: isize;
    unsafe {
        asm!("mov {t}, r7", "mov r7, {n}", "svc 0", "mov r7, {t}",
            n = in(reg) nr, t = out(reg) _,
            inlateout("r0") a[0] as isize => ret,
            in("r1") a[1], in("r2") a[2], in("r3") a[3], in("r4") a[4], in("r5") a[5],
            options(nostack));
    }
    ret
}

fn sc(nr: usize, a: [usize; 6]) -> Result<usize, i32> {
    let r = unsafe { raw(nr, a) };
    if (-4095..0).contains(&r) {
        Err(-r as i32)
    } else {
        Ok(r as usize)
    }
}

fn cstr(s: &str) -> Vec<u8> {
    let mut v = Vec::with_capacity(s.len() + 1);
    v.extend_from_slice(s.as_bytes());
    v.push(0);
    v
}

pub fn write_all(fd: i32, mut data: &[u8]) -> Result<(), i32> {
    while !data.is_empty() {
        match sc(
            nr::WRITE,
            [fd as usize, data.as_ptr() as usize, data.len(), 0, 0, 0],
        ) {
            Ok(0) => return Err(5),
            Ok(n) => data = &data[n..],
            Err(EINTR) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub fn exit(code: i32) -> ! {
    loop {
        let _ = sc(nr::EXIT_GROUP, [code as usize, 0, 0, 0, 0, 0]);
    }
}

pub fn mmap(len: usize) -> Result<*mut u8, i32> {
    // PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANONYMOUS, fd -1
    sc(nr::MMAP2, [0, len, 3, 0x22, usize::MAX, 0]).map(|p| p as *mut u8)
}

pub fn munmap(p: *mut u8, len: usize) {
    let _ = sc(nr::MUNMAP, [p as usize, len, 0, 0, 0, 0]);
}

fn open(path: &str, flags: usize, mode: usize) -> Result<i32, i32> {
    let p = cstr(path);
    sc(
        nr::OPENAT,
        [
            AT_FDCWD as usize,
            p.as_ptr() as usize,
            flags | O_CLOEXEC,
            mode,
            0,
            0,
        ],
    )
    .map(|fd| fd as i32)
}

fn close(fd: i32) {
    let _ = sc(nr::CLOSE, [fd as usize, 0, 0, 0, 0, 0]);
}

/// The size of an open file, through statx (AT_EMPTY_PATH on the fd).
fn fd_size(fd: i32) -> Result<usize, i32> {
    const AT_EMPTY_PATH: usize = 0x1000;
    const STATX_SIZE: usize = 0x200;
    let mut buf = [0u64; 32];
    sc(
        nr::STATX,
        [
            fd as usize,
            b"\0".as_ptr() as usize,
            AT_EMPTY_PATH,
            STATX_SIZE,
            buf.as_mut_ptr() as usize,
            0,
        ],
    )?;
    // stx_size is at byte 0x28
    Ok(buf[5] as usize)
}

/// An open file read at offsets (pread64; the EABI puts the 64-bit offset
/// in an even register pair, r4:r5).
struct Fd {
    fd: i32,
    len: u64,
}

impl FileAt for Fd {
    fn len(&mut self) -> u64 {
        self.len
    }

    fn read_at(&mut self, mut off: u64, mut buf: &mut [u8]) -> Result<(), Errno> {
        while !buf.is_empty() {
            let a = [
                self.fd as usize,
                buf.as_mut_ptr() as usize,
                buf.len(),
                0,
                off as usize,
                (off >> 32) as usize,
            ];
            match sc(nr::PREAD64, a) {
                Ok(0) => return Err(EIO),
                Ok(n) => {
                    buf = &mut buf[n..];
                    off += n as u64;
                }
                Err(EINTR) => {}
                Err(e) => return Err(Errno(e)),
            }
        }
        Ok(())
    }

    fn append(&mut self, data: &[u8]) -> Result<(), Errno> {
        // (only appends move the offset: reads are preads)
        write_all(self.fd, data).map_err(Errno)?;
        self.len += data.len() as u64;
        Ok(())
    }
}

impl Drop for Fd {
    fn drop(&mut self) {
        close(self.fd);
    }
}

fn read_fd(fd: i32) -> Result<Vec<u8>, i32> {
    // the size is a hint: files in /proc say 0
    let hint = fd_size(fd).unwrap_or(0);
    let mut v: Vec<u8> = Vec::new();
    v.try_reserve_exact(hint + 1).map_err(|_| ENOMEM.0)?;
    loop {
        if v.len() == v.capacity() {
            v.try_reserve(v.capacity().max(4096))
                .map_err(|_| ENOMEM.0)?;
        }
        let room = v.capacity() - v.len();
        let at = unsafe { v.as_mut_ptr().add(v.len()) } as usize;
        match sc(nr::READ, [fd as usize, at, room, 0, 0, 0]) {
            Ok(0) => return Ok(v),
            Ok(n) => unsafe { v.set_len(v.len() + n) },
            Err(EINTR) => {}
            Err(e) => return Err(e),
        }
    }
}

/// `argv` and the environment (this process's, less what `env` replaces,
/// plus `env`) as execve takes them: NUL-terminated strings and
/// null-terminated pointer arrays (the pointers are into `args` and `extra`,
/// whose bytes don't move with them).
struct CArgv {
    args: Vec<Vec<u8>>,
    _extra: Vec<Vec<u8>>,
    argp: Vec<*const u8>,
    envp: Vec<*const u8>,
}

impl ArmSys {
    fn c_argv(&self, argv: &[&str], env: &[(&str, &str)]) -> Result<CArgv, Errno> {
        if argv.is_empty() {
            return Err(EINVAL);
        }
        let args: Vec<Vec<u8>> = argv.iter().map(|a| cstr(a)).collect();
        let extra: Vec<Vec<u8>> = env
            .iter()
            .map(|(k, v)| {
                let mut s = Vec::with_capacity(k.len() + v.len() + 2);
                s.extend_from_slice(k.as_bytes());
                s.push(b'=');
                s.extend_from_slice(v.as_bytes());
                s.push(0);
                s
            })
            .collect();
        let mut argp: Vec<*const u8> = args.iter().map(|a| a.as_ptr()).collect();
        argp.push(core::ptr::null());
        let mut envp: Vec<*const u8> = Vec::new();
        for e in self.env() {
            let replaced = env.iter().any(|(k, _)| {
                e.len() > k.len() && e.starts_with(k.as_bytes()) && e[k.len()] == b'='
            });
            if !replaced {
                envp.push(e.as_ptr());
            }
        }
        envp.extend(extra.iter().map(|e| e.as_ptr()));
        envp.push(core::ptr::null());
        Ok(CArgv {
            args,
            _extra: extra,
            argp,
            envp,
        })
    }
}

/// Forks with CLONE_VM|CLONE_VFORK (what musl's posix_spawn does, and what
/// ATRANS supports without copying the block) and execs `path` in the
/// child. The child runs on the parent's stack until the exec, so it is all
/// one asm block that touches no memory but `*err`, where a failed exec
/// leaves its errno. Returns the child's pid. qemu-user turns this into a
/// plain fork, where `*err` stays 0.
unsafe fn vfork_exec(
    path: *const u8,
    argv: *const *const u8,
    envp: *const *const u8,
    err: *mut i32,
) -> isize {
    const FLAGS: usize = 0x100 | 0x4000 | 17; // CLONE_VM | CLONE_VFORK | SIGCHLD
    let ret: isize;
    unsafe {
        asm!(
            "mov {t}, r7",
            "movs r7, #120",            // clone(flags, 0, 0, 0, 0): same stack
            "svc 0",
            "cmp r0, #0",
            "bne 2f",
            "mov r0, r5",               // child: execve(path, argv, envp)
            "mov r1, r8",
            "mov r2, r10",
            "movs r7, #11",
            "svc 0",
            "rsbs r0, r0, #0",
            "str r0, [r11]",
            "movs r0, #127",
            "movs r7, #248",            // exit_group(127)
            "svc 0",
            "2:",
            "mov r7, {t}",
            t = out(reg) _,
            inlateout("r0") FLAGS as isize => ret,
            in("r1") 0usize, in("r2") 0usize, in("r3") 0usize, in("r4") 0usize,
            in("r5") path, in("r8") argv, in("r10") envp, in("r11") err,
            options(nostack));
    }
    ret
}

/// Waits for the child: its exit status, or 128 + the signal.
fn wait(pid: i32) -> Result<i32, i32> {
    const P_PID: usize = 1;
    const WEXITED: usize = 4;
    const CLD_EXITED: i32 = 1;
    // siginfo_t: si_signo, si_errno, si_code, si_pid, si_uid, si_status, ...
    let mut info = [0i32; 32];
    loop {
        match sc(
            nr::WAITID,
            [
                P_PID,
                pid as usize,
                info.as_mut_ptr() as usize,
                WEXITED,
                0,
                0,
            ],
        ) {
            Err(EINTR) => {}
            Err(e) => return Err(e),
            Ok(_) if info[2] == CLD_EXITED => return Ok(info[5] & 0xff),
            Ok(_) => return Ok(128 + (info[5] & 0x7f)),
        }
    }
}

/// The board's operating system interface.
pub struct ArmSys {
    pub envp: *const *const u8,
}

unsafe fn c_len(p: *const u8) -> usize {
    let mut n = 0;
    while unsafe { *p.add(n) } != 0 {
        n += 1;
    }
    n
}

impl ArmSys {
    /// The environment as NUL-terminated byte strings.
    fn env(&self) -> impl Iterator<Item = &'static [u8]> + '_ {
        let mut i = 0;
        core::iter::from_fn(move || {
            if self.envp.is_null() {
                return None;
            }
            let p = unsafe { *self.envp.add(i) };
            if p.is_null() {
                return None;
            }
            i += 1;
            Some(unsafe { core::slice::from_raw_parts(p, c_len(p) + 1) })
        })
    }
}

impl Sys for ArmSys {
    fn scratch_file(&mut self, dir: &str) -> Result<alloc::boxed::Box<dyn FileAt>, Errno> {
        let mut p = String::from(dir);
        p.push_str("/.tinyrust-spill-");
        let mut n = sc(nr::GETPID, [0; 6]).unwrap_or(0);
        let at = p.len();
        loop {
            p.insert(at, (b'0' + (n % 10) as u8) as char);
            n /= 10;
            if n == 0 {
                break;
            }
        }
        let fd = open(&p, O_RDWR | O_CREAT | O_EXCL, 0o600).map_err(Errno)?;
        let f = Fd { fd, len: 0 };
        // gone now; the open file lives until it is dropped or tinyrust exits
        self.remove_file(&p)?;
        Ok(alloc::boxed::Box::new(f))
    }

    fn open_at(&mut self, path: &str) -> Result<alloc::boxed::Box<dyn FileAt>, Errno> {
        let fd = open(path, O_RDONLY, 0).map_err(Errno)?;
        // the Fd closes it on an error too
        let mut f = Fd { fd, len: 0 };
        f.len = fd_size(fd).map_err(Errno)? as u64;
        Ok(alloc::boxed::Box::new(f))
    }

    fn read_file(&mut self, path: &str) -> Result<Vec<u8>, Errno> {
        let fd = open(path, O_RDONLY, 0).map_err(Errno)?;
        let r = read_fd(fd);
        close(fd);
        r.map_err(Errno)
    }

    fn write_file(&mut self, path: &str, data: &[u8]) -> Result<(), Errno> {
        let fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0o644).map_err(Errno)?;
        let r = write_all(fd, data);
        close(fd);
        r.map_err(Errno)
    }

    fn write_file_with(
        &mut self,
        path: &str,
        f: &mut dyn FnMut(&mut dyn FnMut(&[u8])),
    ) -> Result<(), Errno> {
        let fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0o644).map_err(Errno)?;
        // the pieces are small (a header field, padding) or big (a
        // section): the small ones through a page on the stack; the first
        // error is kept and the rest skipped
        let mut buf = [0u8; 4096];
        let (mut n, mut r) = (0usize, Ok(()));
        f(&mut |b: &[u8]| {
            if r.is_err() {
                return;
            }
            if n + b.len() > buf.len() {
                r = write_all(fd, &buf[..n]);
                n = 0;
            }
            if b.len() >= buf.len() {
                r = r.and_then(|()| write_all(fd, b));
            } else if r.is_ok() {
                buf[n..n + b.len()].copy_from_slice(b);
                n += b.len();
            }
        });
        let r = r.and_then(|()| write_all(fd, &buf[..n]));
        close(fd);
        r.map_err(Errno)
    }

    fn remove_file(&mut self, path: &str) -> Result<(), Errno> {
        let p = cstr(path);
        match sc(
            nr::UNLINKAT,
            [AT_FDCWD as usize, p.as_ptr() as usize, 0, 0, 0, 0],
        ) {
            Ok(_) | Err(2) => Ok(()),
            Err(e) => Err(Errno(e)),
        }
    }

    fn exe_path(&mut self) -> Option<String> {
        let mut buf = [0u8; 256];
        let p = b"/proc/self/exe\0";
        let n = sc(
            nr::READLINKAT,
            [
                AT_FDCWD as usize,
                p.as_ptr() as usize,
                buf.as_mut_ptr() as usize,
                buf.len(),
                0,
                0,
            ],
        )
        .ok()?;
        if n == 0 || n >= buf.len() {
            return None;
        }
        core::str::from_utf8(&buf[..n]).ok().map(String::from)
    }

    fn default_lib_dir(&mut self) -> Option<String> {
        Some(String::from("/mnt/sd/extras/tinyrust/lib"))
    }

    /// /mnt/sd/.tinyrust-tmp when the SD card is mounted: never /tmp, a
    /// small RAM disk.
    fn default_scratch_dir(&mut self) -> Option<String> {
        let m = self.read_file("/proc/mounts").ok()?;
        if !m
            .split(|&b| b == b'\n')
            .any(|l| l.split(|&b| b == b' ').nth(1) == Some(b"/mnt/sd"))
        {
            return None;
        }
        let d = "/mnt/sd/.tinyrust-tmp";
        self.mkdir(d).ok()?;
        Some(String::from(d))
    }

    fn mkdir(&mut self, path: &str) -> Result<(), Errno> {
        let p = cstr(path);
        match sc(
            nr::MKDIRAT,
            [AT_FDCWD as usize, p.as_ptr() as usize, 0o755, 0, 0, 0],
        ) {
            Ok(_) | Err(17) => Ok(()),
            Err(e) => Err(Errno(e)),
        }
    }

    fn stdout(&mut self, s: &[u8]) {
        let _ = write_all(1, s);
    }

    fn stderr(&mut self, s: &str) {
        let _ = write_all(2, s.as_bytes());
    }

    fn getenv(&mut self, name: &str) -> Option<String> {
        for e in self.env() {
            let e = &e[..e.len() - 1];
            if e.len() > name.len() && e.starts_with(name.as_bytes()) && e[name.len()] == b'=' {
                return Some(String::from_utf8_lossy(&e[name.len() + 1..]).into_owned());
            }
        }
        None
    }

    fn spawn_wait(&mut self, argv: &[&str], env: &[(&str, &str)]) -> Result<i32, Errno> {
        let c = self.c_argv(argv, env)?;
        let mut err = 0i32;
        let pid = unsafe {
            vfork_exec(
                c.args[0].as_ptr(),
                c.argp.as_ptr(),
                c.envp.as_ptr(),
                &mut err,
            )
        };
        if (-4095..0).contains(&pid) {
            return Err(Errno(-pid as i32));
        }
        let st = wait(pid as i32).map_err(Errno)?;
        if err != 0 {
            return Err(Errno(err));
        }
        Ok(st)
    }

    fn exec(&mut self, argv: &[&str], env: &[(&str, &str)]) -> Errno {
        match self.c_argv(argv, env) {
            Ok(c) => match sc(
                nr::EXECVE,
                [
                    c.args[0].as_ptr() as usize,
                    c.argp.as_ptr() as usize,
                    c.envp.as_ptr() as usize,
                    0,
                    0,
                    0,
                ],
            ) {
                Err(e) => Errno(e),
                Ok(_) => EINVAL,
            },
            Err(e) => e,
        }
    }

    fn peak_kib(&mut self) -> u32 {
        // struct rusage: two 32-bit timevals, then ru_maxrss (KiB)
        let mut ru = [0u32; 18];
        match sc(nr::GETRUSAGE, [0, ru.as_mut_ptr() as usize, 0, 0, 0, 0]) {
            Ok(_) if ru[4] != 0 => ru[4],
            _ => (crate::heap::stats().1 / 1024) as u32,
        }
    }

    fn now_us(&mut self) -> u64 {
        let mut ts = [0i64; 2];
        let _ = sc(
            nr::CLOCK_GETTIME64,
            [1, ts.as_mut_ptr() as usize, 0, 0, 0, 0],
        );
        (ts[0] * 1_000_000 + ts[1] / 1000) as u64
    }

    fn heap_stats(&mut self) -> Option<(usize, usize)> {
        Some(crate::heap::stats())
    }
}
