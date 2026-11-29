//@ milestone: M6
//@ expect: accept
//@ known: E: closures not supported (M6)
// Closure probe 4 (docs/rsc-m6-closures-borrowck.md 1.1): the same without `move`: `(*r).0` captured by unique borrow, `(*r).1` free.

fn main() {
    let mut x = (1, 2);
    let r = &mut x;
    let mut c = || (*r).0 += 1;
    let _ = &(*r).1;
    c();
}
