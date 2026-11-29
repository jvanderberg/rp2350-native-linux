//@ milestone: M6
// rem_euclid by zero panics at its caller.
fn f(a: i64, b: i64) -> i64 {
    a.rem_euclid(b)
}
fn main() {
    println!("{}", f(-7, 2));
    println!("{}", f(7, 0));
}
