//@ milestone: M3
//@ expect: accept
// Reassigning a reference variable ends the old loan.
fn main() {
    let mut a = 1;
    let mut b = 2;
    let mut r = &mut a;
    *r += 1;
    r = &mut b;
    *r += 1;
    a += 10;
    println!("{} {}", a, r);
}
