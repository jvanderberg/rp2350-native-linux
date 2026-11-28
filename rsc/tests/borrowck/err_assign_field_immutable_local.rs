//@ milestone: M3
//@ expect: E0594
// Assigning a field of an immutable local.
struct P {
    a: i32,
}

fn main() {
    let p = P { a: 1 };
    p.a = 2;
    println!("{}", p.a);
}
