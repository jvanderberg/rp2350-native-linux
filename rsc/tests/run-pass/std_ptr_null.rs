//@ milestone: M6
// std::ptr::null, null_mut, is_null, and add/offset/sub on raw pointers.
use std::ptr;
fn first_or_null(v: &[u32]) -> *const u32 {
    if v.len() == 0 { ptr::null() } else { &v[0] as *const u32 }
}
fn main() {
    let v = [7u32, 8];
    let p = first_or_null(&v);
    let q = first_or_null(&[]);
    println!("{} {} {}", p.is_null(), q.is_null(), unsafe { *p });
    let mut m: *mut u8 = ptr::null_mut();
    println!("{}", m.is_null());
    let mut b = 9u8;
    m = &mut b;
    unsafe { *m += 1 };
    println!("{} {} {}", m.is_null(), b, ptr::null::<u16>() == ptr::null());
    let arr = [10u16, 20, 30, 40];
    let p = arr.as_ptr();
    unsafe {
        let q = p.add(3);
        println!("{} {} {} {}", *p.add(1), *q, *q.sub(2), *q.offset(-3));
    }
    let mut w = [1i64, 2, 3];
    let pw = w.as_mut_ptr();
    unsafe {
        *pw.add(2) = 99;
        *pw.offset(1) += 5;
        let e = pw.add(3);
        *e.sub(3) = -1;
    }
    println!("{:?}", w);
}
