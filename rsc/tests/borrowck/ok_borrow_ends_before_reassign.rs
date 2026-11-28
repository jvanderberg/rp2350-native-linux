//@ milestone: M3
//@ expect: accept
// A shared borrow's last use comes before the variable is reassigned.
fn main() {
    let mut x = 10;
    let r = &x;
    let y = *r + 1;
    x = y * 2;
    println!("{} {}", x, y);
}
