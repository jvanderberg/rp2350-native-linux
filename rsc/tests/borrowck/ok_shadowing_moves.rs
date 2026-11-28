//@ milestone: M3
//@ expect: accept
// Shadowing a moved variable with a new binding.
struct S {
    v: i32,
}

fn f(s: S) -> S {
    S { v: s.v + 1 }
}

fn main() {
    let s = S { v: 0 };
    let s = f(s);
    let s = f(s);
    println!("{}", s.v);
}
