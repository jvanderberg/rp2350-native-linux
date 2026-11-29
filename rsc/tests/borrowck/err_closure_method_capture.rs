//@ milestone: M6
//@ expect: E0502
//@ known: E: closures not supported (M6)
// Closure probe 17 (docs/rsc-m6-closures-borrowck.md 1.1): `v.push` while a closure that reads `v` is still to be called.

fn main() {
    let mut v = vec![1];
    let c = || v.len();
    v.push(2);
    c();
}
