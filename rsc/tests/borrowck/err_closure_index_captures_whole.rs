//@ milestone: M6
//@ expect: E0502
//@ known: E: closures not supported (M6)
// Closure probe 2 (docs/rsc-m6-closures-borrowck.md 1.1): an index ends the captured place: `a[0] += 1` captures `a`, so `&a[1]` conflicts.

fn main() {
    let mut a = [1, 2];
    let mut c = || a[0] += 1;
    let r = &a[1];
    c();
    let _ = r;
}
