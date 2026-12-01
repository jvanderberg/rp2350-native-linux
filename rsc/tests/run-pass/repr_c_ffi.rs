//@ milestone: M6
// G235: #[repr(C)] structs passed to libc by pointer (musl's arm struct
// stat, termios, winsize), and enums with a C or an integer repr
#[repr(C)]
struct Timespec { tv_sec: i64, tv_nsec: i32 }
/// musl arm (time64) bits/stat.h: 152 bytes
#[repr(C)]
struct Stat {
    st_dev: u64, __st_dev_padding: i32, __st_ino_truncated: i32,
    st_mode: u32, st_nlink: u32, st_uid: u32, st_gid: u32,
    st_rdev: u64, __st_rdev_padding: i32,
    st_size: i64, st_blksize: i32, st_blocks: i64,
    __st_atim32: [i32; 2], __st_mtim32: [i32; 2], __st_ctim32: [i32; 2],
    st_ino: u64, st_atim: Timespec, st_mtim: Timespec, st_ctim: Timespec,
}
#[repr(C)]
struct Termios { c_iflag: u32, c_oflag: u32, c_cflag: u32, c_lflag: u32, c_line: u8, c_cc: [u8; 32], ispeed: u32, ospeed: u32 }
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Winsize { ws_row: u16, ws_col: u16, ws_xpixel: u16, ws_ypixel: u16 }
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Whence { Set = 0, Cur = 1, End = 2 }
#[repr(u16)]
#[derive(Clone, Copy, Debug)]
enum Tag { A = 3, B, C = 700 }
#[repr(i32)]
#[derive(Debug)]
enum Signed { Neg = -1, Pos = 1 }
#[repr(C)]
#[derive(Debug)]
enum One { Only = 7 }
#[repr(transparent)]
struct Fd(i32);
#[repr(C)]
struct Pair { w: Whence, b: u8 }

extern "C" {
    fn open(path: *const u8, flags: i32) -> i32;
    fn close(fd: i32) -> i32;
    fn fstat(fd: i32, st: *mut Stat) -> i32;
    fn lseek(fd: i32, off: i64, whence: Whence) -> i64;
    fn unlink(path: *const u8) -> i32;
}

fn off<T, F>(base: &T, f: &F) -> usize { f as *const F as usize - base as *const T as usize }
fn zeroed_stat() -> Stat {
    let t = Timespec { tv_sec: 0, tv_nsec: 0 };
    Stat { st_dev: 0, __st_dev_padding: 0, __st_ino_truncated: 0, st_mode: 0, st_nlink: 0, st_uid: 0, st_gid: 0, st_rdev: 0, __st_rdev_padding: 0, st_size: 0, st_blksize: 0, st_blocks: 0, __st_atim32: [0; 2], __st_mtim32: [0; 2], __st_ctim32: [0; 2], st_ino: 0, st_atim: Timespec { ..t }, st_mtim: Timespec { ..t }, st_ctim: t }
}

fn main() {
    use core::mem::{align_of, size_of};
    let st = zeroed_stat();
    println!("stat {} {}", size_of::<Stat>(), align_of::<Stat>());
    println!("{} {} {} {} {} {}", off(&st, &st.st_mode), off(&st, &st.st_size), off(&st, &st.st_blocks), off(&st, &st.st_ino), off(&st, &st.st_atim), off(&st, &st.st_mtim.tv_nsec));
    let t = Termios { c_iflag: 0, c_oflag: 0, c_cflag: 0, c_lflag: 0, c_line: 0, c_cc: [0; 32], ispeed: 0, ospeed: 0 };
    println!("termios {} {} {} {}", size_of::<Termios>(), off(&t, &t.c_lflag), off(&t, &t.c_cc), off(&t, &t.ispeed));
    println!("winsize {} {:?}", size_of::<Winsize>(), Winsize::default());
    println!("enums {} {} {} {} {}", size_of::<Whence>(), size_of::<Tag>(), size_of::<Signed>(), size_of::<One>(), size_of::<Pair>());
    println!("{} {} {} {:?} {:?} {}", Whence::End as i32, Tag::B as u16, Tag::C as u16, Tag::A, Signed::Neg, Signed::Neg as i32);
    println!("{:?} {}", One::Only, One::Only as i32);
    println!("{}", size_of::<Option<Whence>>());

    // a real file through libc: fstat fills the 152 bytes, lseek takes a C enum
    std::fs::write("repr_c_ffi.tmp", vec![7u8; 1234]).unwrap();
    let mut st = zeroed_stat();
    unsafe {
        let fd = open(b"repr_c_ffi.tmp\0".as_ptr(), 0);
        println!("{}", fstat(fd, &mut st) == 0);
        println!("{} {} {}", st.st_size, st.st_mode & 0o170000 == 0o100000, st.st_nlink);
        println!("{} {}", lseek(fd, 0, Whence::End), lseek(fd, 10, Whence::Set));
        let f = Fd(fd);
        println!("{}", close(f.0));
        unlink(b"repr_c_ffi.tmp\0".as_ptr());
    }
}
