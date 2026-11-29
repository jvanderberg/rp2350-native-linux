//@ milestone: M2
// An overflow in parens under a cast in parens reports the inner `(`
// (the outer one wraps the cast).
fn f(b: i32) -> u8 {
    ((b * 2) as u8)
}

fn main() {
    println!("{}", f(100));
    println!("{}", f(i32::MAX));
}
