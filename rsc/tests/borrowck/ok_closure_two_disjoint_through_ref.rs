//@ milestone: M6
//@ expect: accept
//@ known: E: closures not supported (M6)
// Closure probe 19 (docs/rsc-m6-closures-borrowck.md 1.1): two closures writing `(*r).0` and `(*r).1`.

fn main() {
    let mut x = (1, 2);
    let r = &mut x;
    let mut c1 = || (*r).0 = 1;
    let mut c2 = || (*r).1 = 2;
    c1();
    c2();
}
