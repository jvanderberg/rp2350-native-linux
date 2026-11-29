//@ milestone: M6
//@ expect: accept
//@ known: E: closures not supported (M6)
// Closure probe 1 (docs/rsc-m6-closures-borrowck.md 1.1): a closure mutating `x.1` while `x.0` is assigned (2021 disjoint captures).

fn main() {
    let mut x = (1, 2);
    let mut c = || x.1 += 1;
    x.0 = 5;
    c();
}
