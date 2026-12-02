//@ milestone: M3
//@ expect: E0515
// Returning a reference to a field of a local struct.
struct P {
    a: i32,
}

fn make() -> &'static i32 {
    let p = P { a: 3 };
    &p.a
}

fn main() {
    println!("{}", make());
}
