//@ milestone: M2
// A constant MIN dividend with a divisor passed in keeps the overflow
// check: i16::MIN % -1 panics.
fn r(y: i16) -> i16 {
    i16::MIN % y + i16::MIN / 2
}

fn main() {
    println!("{}", r(3));
    println!("{}", r(-2));
    println!("{}", r(-1));
}
