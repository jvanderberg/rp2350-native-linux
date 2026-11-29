//@ milestone: M5
//@ expect: accept
// M5 5b: borrows of a Box's contents, used while the Box lives.

struct P {
    a: String,
    n: u32,
}

fn main() {
    let mut b = Box::new(P { a: String::from("x"), n: 1 });
    let r = &b.a;
    let k = r.len();
    b.n += 1;
    let m = &mut b.n;
    *m += k as u32;
    let _ = b.n;
}
