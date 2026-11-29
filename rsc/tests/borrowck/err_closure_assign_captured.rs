//@ milestone: M6
//@ expect: E0506
//@ known: E: closures not supported (M6)
// Closure probe 6 (docs/rsc-m6-closures-borrowck.md 1.1): assigning `x.0` while a closure that reads it is still to be called.

fn main() {
    let mut x = (1, 2);
    let c = || x.0 + 1;
    x.0 = 3;
    c();
}
