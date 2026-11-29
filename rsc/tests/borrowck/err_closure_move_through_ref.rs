//@ milestone: M6
//@ expect: E0382
//@ known: E: closures not supported (M6)
// Closure probe 3 (docs/rsc-m6-closures-borrowck.md 1.1): a `move` closure is cut at the first deref: it captures `r` itself, by value, so `r` is moved.

fn main() {
    let mut x = (1, 2);
    let r = &mut x;
    let mut c = move || (*r).0 += 1;
    let _ = &(*r).1;
    c();
}
