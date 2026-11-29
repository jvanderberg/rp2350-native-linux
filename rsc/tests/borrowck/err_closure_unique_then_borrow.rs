//@ milestone: M6
//@ expect: E0501
//@ known: E: closures not supported (M6)
// Closure probe 16 (docs/rsc-m6-closures-borrowck.md 1.1): borrowing `r` while a closure holds it uniquely.

fn main() {
    let mut x = (1, 2);
    let r = &mut x;
    let mut c = || *r = (3, 4);
    let _ = &r;
    c();
}
