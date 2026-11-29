//@ milestone: M6
//@ expect: E0499
//@ known: E: closures not supported (M6)
// Closure probe 18 (docs/rsc-m6-closures-borrowck.md 1.1): two closures that both mutate `x`.

fn main() {
    let mut x = 1;
    let mut c1 = || x += 1;
    let mut c2 = || x += 1;
    c1();
    c2();
}
