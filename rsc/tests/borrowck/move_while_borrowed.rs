//@ milestone: M3
//@ expect: E0505
struct S {
    v: i32,
}

fn sink(_s: S) {}

fn main() {
    let s = S { v: 1 };
    let r = &s;
    sink(s);
    println!("{}", r.v);
}
