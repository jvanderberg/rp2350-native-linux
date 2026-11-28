//@ milestone: M3
//@ expect: E0507
// Moving a non-Copy field out from behind `&mut`.
struct In {
    v: i32,
}

struct S {
    i: In,
}

fn take(s: &mut S) -> In {
    s.i
}

fn main() {
    let mut s = S { i: In { v: 1 } };
    let i = take(&mut s);
    println!("{}", i.v);
}
