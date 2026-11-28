//@ milestone: M3
//@ expect: E0505
// Moving a struct into a function while a field is borrowed.
struct S {
    v: i32,
}

fn sink(_s: S) {}

fn main() {
    let s = S { v: 1 };
    let r = &s.v;
    sink(s);
    println!("{}", r);
}
