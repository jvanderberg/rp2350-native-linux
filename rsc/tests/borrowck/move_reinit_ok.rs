//@ milestone: M3
//@ expect: accept
// Moved, then assigned again: usable.
struct S {
    v: i32,
}

fn sink(s: S) -> i32 {
    s.v
}

fn main() {
    let mut s = S { v: 1 };
    let a = sink(s);
    s = S { v: a + 1 };
    println!("{}", s.v);
}
