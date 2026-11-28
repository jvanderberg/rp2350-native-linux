//@ milestone: M3
//@ expect: E0596
// `&mut` of a place behind a shared reference.
struct S {
    v: i32,
}

fn f(s: &S) -> i32 {
    let m = &mut s.v;
    *m += 1;
    *m
}

fn main() {
    let s = S { v: 1 };
    println!("{}", f(&s));
}
