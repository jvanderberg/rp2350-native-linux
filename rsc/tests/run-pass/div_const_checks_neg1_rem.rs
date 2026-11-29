//@ milestone: M2
// A constant -1 divisor keeps the overflow check: i8::MIN % -1 panics.
fn r(x: i8) -> i8 {
    x % -1
}

fn main() {
    println!("{}", r(-7));
    println!("{}", r(i8::MAX));
    println!("{}", r(i8::MIN));
}
