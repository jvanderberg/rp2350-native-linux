//@ milestone: M3
//@ expect: E0506
// Assigning a field that is borrowed.
struct P {
    a: i32,
    b: i32,
}

fn main() {
    let mut p = P { a: 1, b: 2 };
    let r = &p.a;
    p.a = 5;
    println!("{} {}", r, p.b);
}
