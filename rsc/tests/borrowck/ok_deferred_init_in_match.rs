//@ milestone: M3
//@ expect: accept
// An immutable binding initialized once in each match arm.
enum Kind {
    A,
    B,
    C,
}

fn main() {
    let k = Kind::B;
    let n: i32;
    match k {
        Kind::A => n = 1,
        Kind::B => n = 2,
        Kind::C => n = 3,
    }
    println!("{}", n);
}
