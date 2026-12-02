//@ milestone: M3
//@ expect: accept
// Compound assignment reading the target place.
fn main() {
    let mut a = [1, 2, 3];
    let i = 1;
    a[i] += a[0] + a[2];
    let mut x = 3;
    x += x * 2;
    println!("{:?} {}", a, x);
}
