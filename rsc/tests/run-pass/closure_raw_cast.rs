//@ milestone: M6
// `r as *mut T` (and `as *const T`) from a `&mut T` place reborrows `*r`,
// as rustc's `&raw mut *r`: r stays usable after the cast (G16).
fn f(x: &mut i32) -> i32 {
    let p = x as *mut i32;
    unsafe { *p += 1 };
    let q = x as *const i32;
    let v = unsafe { *q };
    *x += v;
    *x
}
struct S { n: u32 }
fn g(s: &mut S) -> u32 {
    let p = s as *mut S;
    unsafe { (*p).n *= 3 };
    s.n += 1;
    s.n
}
fn main() {
    let mut a = 5;
    println!("{} {}", f(&mut a), a);
    let mut s = S { n: 2 };
    println!("{}", g(&mut s));
    let mut c = 1;
    let mut bump = || { let p = &mut c as *mut i32; unsafe { *p += 10 }; c };
    println!("{}", bump());
}
