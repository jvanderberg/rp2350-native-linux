//@ milestone: M6
// div_euclid by zero panics at its caller (core's is #[track_caller]).
fn f(a: i32, b: i32) -> i32 {
    a.div_euclid(b)
}
fn main() {
    println!("{}", f(-7, 2));
    println!("{}", f(7, 0));
}
