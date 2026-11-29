//@ milestone: M6
// i32::MIN.div_euclid(-1) overflows, at its caller.
fn f(a: i32, b: i32) -> i32 {
    a.div_euclid(b)
}
fn main() {
    println!("{}", f(-7, -2));
    println!("{}", f(i32::MIN, -1));
}
