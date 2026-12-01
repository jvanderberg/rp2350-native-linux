//@ milestone: M6
// G226: `extern "C" fn` definitions and `extern "C" fn(..)` pointer types of
// scalars (rsc's own convention is AAPCS's there): libc calls back into
// them (qsort's comparator, an atexit handler), and Rust calls them, by
// name and through a pointer (i64s in register pairs).
extern "C" {
    fn qsort(base: *mut u8, n: usize, size: usize, cmp: extern "C" fn(*const u8, *const u8) -> i32);
    fn atexit(f: extern "C" fn()) -> i32;
}
extern "C" fn by_value(a: *const u8, b: *const u8) -> i32 {
    let (x, y) = unsafe { (*(a as *const i32), *(b as *const i32)) };
    if x < y { -1 } else if x > y { 1 } else { 0 }
}
extern "C" fn desc(a: *const u8, b: *const u8) -> i32 {
    -by_value(a, b)
}
extern "C" fn bye() {
    println!("bye");
}
extern "C" fn wide(a: i64, b: u8, c: i64) -> i64 {
    a * b as i64 + c
}
fn main() {
    let mut v = [5i32, -2, 9, 0, 3];
    let f: extern "C" fn(*const u8, *const u8) -> i32 = by_value;
    unsafe { qsort(v.as_mut_ptr() as *mut u8, v.len(), 4, f) };
    println!("{:?}", v);
    unsafe { qsort(v.as_mut_ptr() as *mut u8, v.len(), 4, desc) };
    println!("{:?}", v);
    let g: extern "C" fn(i64, u8, i64) -> i64 = wide;
    println!("{} {}", wide(1 << 40, 3, -1), g(-5, 2, 7));
    unsafe { atexit(bye) };
    println!("end");
}
