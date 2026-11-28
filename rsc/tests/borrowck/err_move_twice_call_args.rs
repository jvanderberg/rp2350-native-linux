//@ milestone: M5
//@ expect: E0382
// One value moved twice in a single call's arguments.
struct S {
    v: i32,
}

fn take2(a: S, b: S) -> i32 {
    a.v + b.v
}

fn main() {
    let s = S { v: 1 };
    println!("{}", take2(s, s));
}
