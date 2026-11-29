//@ milestone: M2
// Division by zero inside parens reports the `(`.
fn f(n: i32, d: i32) -> i32 {
    10 + (n / d)
}

fn main() {
    println!("{}", f(7, 2));
    println!("{}", f(7, 0));
}
