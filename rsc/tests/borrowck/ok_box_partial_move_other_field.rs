//@ milestone: M5
//@ expect: accept
// M5 5b: one field moved out of a Box, the other still used; the Box is
// then freed without dropping the moved field.

struct P {
    a: String,
    s: String,
}

fn main() {
    let p = Box::new(P { a: String::from("x"), s: String::from("y") });
    let a = p.a;
    let n = p.s.len();
    let _ = a.len() + n;
}
