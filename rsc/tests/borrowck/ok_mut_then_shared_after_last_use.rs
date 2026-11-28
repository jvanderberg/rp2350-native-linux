//@ milestone: M3
//@ expect: accept
// A `&mut` whose last use precedes a shared borrow.
fn main() {
    let mut a = [0; 3];
    let m = &mut a;
    m[0] = 1;
    m[1] = 2;
    let s = &a;
    println!("{} {}", s[0], s[1]);
}
