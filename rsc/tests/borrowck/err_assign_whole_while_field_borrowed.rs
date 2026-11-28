//@ milestone: M3
//@ expect: E0506
// Assigning the whole struct while a field is borrowed.
struct P {
    a: i32,
    b: i32,
}

fn main() {
    let mut p = P { a: 1, b: 2 };
    let r = &p.b;
    p = P { a: 3, b: 4 };
    println!("{} {}", r, p.a);
}
