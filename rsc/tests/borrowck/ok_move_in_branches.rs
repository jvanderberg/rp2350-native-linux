//@ milestone: M3
//@ expect: accept
// Moved on both branches, reinitialized after.
struct S {
    v: i32,
}

fn sink(s: S) -> i32 {
    s.v
}

fn main() {
    let mut s = S { v: 1 };
    let c = s.v > 0;
    let r = if c { sink(s) } else { sink(s) + 1 };
    s = S { v: r };
    println!("{}", s.v);
}
