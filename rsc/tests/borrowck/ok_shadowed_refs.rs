//@ milestone: M3
//@ expect: accept
// Shadowing a reference with a reborrow of the same data.
fn main() {
    let mut a = [1, 2, 3];
    let r = &mut a;
    let r = &mut r[1];
    *r += 5;
    let r = &a;
    println!("{:?}", r);
}
