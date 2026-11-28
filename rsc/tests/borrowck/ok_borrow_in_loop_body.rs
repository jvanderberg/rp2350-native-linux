//@ milestone: M3
//@ expect: accept
// A fresh mutable borrow in each iteration, dead by the end of it.
fn main() {
    let mut a = [1, 2, 3, 4];
    for i in 0..4 {
        let r = &mut a[i];
        *r *= 10;
    }
    let s = &a;
    println!("{} {}", s[0], s[3]);
}
