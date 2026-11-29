//@ milestone: M5
//@ expect: E0505
// M5 5b: moving a Box's contents while a field of them is borrowed.

struct P {
    a: String,
    n: u32,
}

fn main() {
    let b = Box::new(P { a: String::from("x"), n: 1 });
    let r = &b.a;
    let p = *b;
    let _ = r.len() + p.a.len();
}
