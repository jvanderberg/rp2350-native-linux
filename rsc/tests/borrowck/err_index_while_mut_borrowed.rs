//@ milestone: M3
//@ expect: E0503
// Using an index variable while it is mutably borrowed.
fn main() {
    let a = [1, 2, 3];
    let mut i = 0;
    let r = &mut i;
    let v = a[i];
    *r += 1;
    println!("{} {}", v, i);
}
