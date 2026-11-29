//@ milestone: M6
//@ expect: accept
//@ known: E: closures not supported (M6)
// Closure probe 9 (docs/rsc-m6-closures-borrowck.md 1.1): `*r = ..` with `r` an immutable binding of a `&mut`: a unique borrow, not E0596.

fn main() {
    let mut x = (1, 2);
    let r = &mut x;
    let mut c = || *r = (3, 4);
    c();
}
