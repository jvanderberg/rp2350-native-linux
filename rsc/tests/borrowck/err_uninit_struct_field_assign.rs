//@ milestone: M3
//@ expect: E0381
// Assigning a field of an uninitialized struct.
struct P {
    a: i32,
    b: i32,
}

fn main() {
    let mut p: P;
    p.a = 1;
    p.b = 2;
    println!("{}", p.a);
}
