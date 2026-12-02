// armrun test (G258): statvfs and fstatvfs (musl: statfs64, fstatfs64)
#[repr(C)]
struct Statvfs {
    bsize: u32, frsize: u32, blocks: u64, bfree: u64, bavail: u64,
    files: u64, ffree: u64, favail: u64, fsid: u32, fsid_pad: u32,
    flag: u32, namemax: u32, fstype: u32, reserved: [i32; 5],
}
extern "C" {
    fn statvfs(path: *const u8, s: *mut Statvfs) -> i32;
    fn fstatvfs(fd: i32, s: *mut Statvfs) -> i32;
}
fn zero() -> Statvfs {
    Statvfs { bsize: 0, frsize: 0, blocks: 0, bfree: 0, bavail: 0, files: 0, ffree: 0,
        favail: 0, fsid: 0, fsid_pad: 0, flag: 0, namemax: 0, fstype: 0, reserved: [0; 5] }
}
fn show(what: &str, r: i32, s: &Statvfs) {
    println!("{}: {}; frsize > 0: {}, bsize == frsize: {}, blocks > 0: {}, bfree <= blocks: {}, bavail <= bfree: {}, namemax >= 255: {}",
        what, r, s.frsize > 0, s.bsize == s.frsize, s.blocks > 0, s.bfree <= s.blocks, s.bavail <= s.bfree, s.namemax >= 255);
}
fn main() {
    use std::os::unix::io::AsRawFd;
    let mut s = zero();
    let r = unsafe { statvfs(b"/\0".as_ptr(), &mut s) };
    show("statvfs /", r, &s);
    let f = std::fs::File::open("/").unwrap();
    let mut t = zero();
    let r = unsafe { fstatvfs(f.as_raw_fd(), &mut t) };
    show("fstatvfs /", r, &t);
    println!("same blocks: {}", s.blocks == t.blocks);
    let r = unsafe { statvfs(b"/no/such/dir\0".as_ptr(), &mut s) };
    println!("missing: {} {:?}", r, std::io::Error::last_os_error().raw_os_error());
}
