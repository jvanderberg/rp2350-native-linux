//@ milestone: M2
// Overflow checks are on by default: i32 addition past MAX panics.
fn add(a: i32, b: i32) -> i32 {
    a + b
}

fn main() {
    println!("{}", add(2147483000, 600));
    println!("{}", add(2147483000, 700));
    println!("not reached");
}
