//@ milestone: M2
// Beside constant divisors, a divisor passed in keeps the zero check.
fn d(x: u16, y: u16) -> u16 {
    x / 7 + x % 3 + x / y
}

fn main() {
    println!("{}", d(100, 9));
    println!("{}", d(u16::MAX, 1000));
    println!("{}", d(10, 0));
}
