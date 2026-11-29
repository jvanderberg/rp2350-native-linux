//@ milestone: M6
//@ expect: accept
//@ known: E: closures not supported (M6)
// Closure probe 5 (docs/rsc-m6-closures-borrowck.md 1.1): `let _ = x` in a closure captures nothing (2021).

fn main() {
    let mut x = 1;
    let c = || {
        let _ = x;
    };
    let m = &mut x;
    c();
    let _ = m;
}
