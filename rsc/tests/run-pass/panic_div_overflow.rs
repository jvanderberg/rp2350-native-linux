//@ milestone: M2
// i32::MIN / -1 overflows.
fn div(a: i32, b: i32) -> i32 {
    a / b
}

fn main() {
    println!("{}", div(-2147483647 - 1, 2));
    println!("{}", div(-2147483647 - 1, -1));
}
