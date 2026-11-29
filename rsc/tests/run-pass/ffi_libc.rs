//@ milestone: M6
// Contract 3.8: `extern "C"` declarations (scalars and raw pointers),
// libc's own functions: `#[link_name]`, `unsafe extern`, a call inside an
// `unsafe fn` and a closure in an unsafe block.
extern "C" {
    fn abs(x: i32) -> i32;
    fn strlen(s: *const u8) -> usize;
    #[link_name = "getpid"]
    fn my_pid() -> i32;
}
unsafe extern "C" {
    fn llabs(x: i64) -> i64;
}
unsafe fn wrap(x: i32) -> i32 { abs(x) }
fn main() {
    let a = unsafe { abs(-5) };
    let s = b"hello\0"; let n = unsafe { strlen(&s[0] as *const u8) }; let v = vec![b'a', 0]; let m = unsafe { strlen(v.as_ptr()) };
    let p = unsafe { my_pid() };
    let l = unsafe { llabs(-7_000_000_000) };
    let w = unsafe { wrap(-3) };
    let c = unsafe { (|| abs(-9))() };
    println!("{} {} {} {} {} {} {}", a, n, m, p > 0, l, w, c);
}
