//@ milestone: M6
//@ expect: accept
//@ known: E: closures not supported (M6)
// Closure probe 10 (docs/rsc-m6-closures-borrowck.md 1.1): `(*r).0` captured, `(*r).1` borrowed beside it.

fn main() {
    let mut x = (1, 2);
    let r = &mut x;
    let mut c = || (*r).0 = 3;
    let _ = &(*r).1;
    c();
}
