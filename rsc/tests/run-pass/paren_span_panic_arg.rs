//@ milestone: M2
// An overflow in parens as a call argument reports the inner `(`, not
// the call's.
fn id(x: i32) -> i32 {
    x
}

fn f(b: i32) -> i32 {
    id((b + 1))
}

fn main() {
    println!("{}", f(1));
    println!("{}", f(i32::MAX));
}
