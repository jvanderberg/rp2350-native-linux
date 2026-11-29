// The panic location of an operation inside parentheses: rustc's span of
// a parenthesized expression includes the `(`, rsc's starts at the operand.
// rustc: panicked at 5:14; rsc: 5:15.
fn f(b: i32) -> i32 {
    let y = ((b + 1) * 2);
    y
}

fn main() {
    println!("{}", f(i32::MAX));
}
