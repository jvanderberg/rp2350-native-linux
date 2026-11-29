//@ milestone: M2
// Negation overflow inside parens reports the `(`.
fn f(n: i32) -> i32 {
    let y = (-n);
    y
}

fn main() {
    println!("{}", f(5));
    println!("{}", f(i32::MIN));
}
