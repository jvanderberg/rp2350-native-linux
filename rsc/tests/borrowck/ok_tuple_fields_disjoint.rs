//@ milestone: M3
//@ expect: accept
// Disjoint tuple fields borrowed mutably together.
fn main() {
    let mut t = (1, 2, 3);
    let a = &mut t.0;
    let c = &mut t.2;
    *a += 10;
    *c += 30;
    println!("{:?}", t);
}
