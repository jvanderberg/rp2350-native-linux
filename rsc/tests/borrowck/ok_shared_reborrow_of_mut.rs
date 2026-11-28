//@ milestone: M3
//@ expect: accept
// A shared reborrow of a `&mut`, used, then the `&mut` used again.
fn main() {
    let mut x = 5;
    let m = &mut x;
    let s = &*m;
    let v = *s;
    *m += v;
    println!("{}", x);
}
