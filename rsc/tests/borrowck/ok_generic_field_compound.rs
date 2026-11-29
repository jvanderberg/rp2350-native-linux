//@ milestone: M5
//@ expect: accept
// err_generic_field_compound with the borrow of x after the last use of w.
struct W<T> {
    p: (T, u8),
}

fn f(a: &mut i32) {
    let mut x = 1;
    let mut w = W { p: (a, 0u8) };
    w.p = (&mut x, 1);
    *w.p.0 = 2;
    let y = &x;
    let _ = y;
}

fn main() {
    let mut a = 0;
    f(&mut a);
}
