//@ milestone: M3
//@ expect: E0502
// Reading through a shared borrow while a mutable one is alive.
fn main() {
    let mut a = [1, 2];
    let m = &mut a;
    let s = &a;
    m[0] = 5;
    println!("{}", s[0]);
}
