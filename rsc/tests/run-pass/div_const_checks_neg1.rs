//@ milestone: M2
// A constant -1 divisor keeps the overflow check: i32::MIN / -1 panics.
fn d(x: i32) -> i32 {
    x / -1
}

fn main() {
    println!("{}", d(5));
    println!("{}", d(i32::MIN + 1));
    println!("{}", d(i32::MIN));
}
