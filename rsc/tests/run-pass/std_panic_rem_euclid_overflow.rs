//@ milestone: M6
// i8::MIN.rem_euclid(-1) overflows, at its caller.
fn f(a: i8, b: i8) -> i8 {
    a.rem_euclid(b)
}
fn main() {
    println!("{}", f(-7, 3));
    println!("{}", f(i8::MIN, -1));
}
