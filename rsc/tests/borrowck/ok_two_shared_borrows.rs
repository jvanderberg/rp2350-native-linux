//@ milestone: M3
//@ expect: accept
// Several shared borrows alive together.
fn main() {
    let a = [1, 2, 3];
    let r1 = &a;
    let r2 = &a[1];
    let r3 = r1;
    println!("{} {} {}", r1[0], r2, r3[2]);
}
