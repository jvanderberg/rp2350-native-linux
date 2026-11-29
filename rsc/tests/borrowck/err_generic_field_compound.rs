//@ milestone: M5
//@ expect: E0502
// A generic ADT's field of a compound type with its parameter ((T, u8)),
// assigned a borrow in a non-generic body: the field's place type is
// W<&mut i32>'s, found with Tcx::lookup.
struct W<T> {
    p: (T, u8),
}

fn f(a: &mut i32) {
    let mut x = 1;
    let mut w = W { p: (a, 0u8) };
    w.p = (&mut x, 1);
    let y = &x;
    *w.p.0 = 2;
    let _ = y;
}

fn main() {
    let mut a = 0;
    f(&mut a);
}
