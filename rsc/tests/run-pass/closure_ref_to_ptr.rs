//@ milestone: M6
// G24: a reference coerces to a raw pointer without `as` (`&mut T` to
// `*mut T` or `*const T`, `&T` to `*const T`), and `*mut T` to
// `*const T`; the `&mut` place is reborrowed, not moved.
fn bump(p: *mut i32) {
    unsafe { *p += 1 }
}
fn read(p: *const i32) -> i32 {
    unsafe { *p }
}
struct Node {
    v: i32,
    next: Option<*const Node>,
}
fn main() {
    let mut x = 5;
    let r = &mut x;
    bump(r);
    bump(r);
    *r += 10;
    println!("{}", read(r));
    let p: *mut i32 = &mut x;
    let q: *const i32 = p;
    println!("{}", read(q) + read(&x));
    let a = Node { v: 1, next: None };
    let b = Node { v: 2, next: Some(&a) };
    let mut s = 0;
    let mut n: Option<*const Node> = Some(&b);
    while let Some(p) = n {
        unsafe {
            s += (*p).v;
            n = (*p).next;
        }
    }
    println!("{}", s);
}
