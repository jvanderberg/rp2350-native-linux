//@ milestone: M6
//@ expect: E0382
//@ known: E: closures not supported (M6)
// Closure probe 8 (docs/rsc-m6-closures-borrowck.md 1.1): moving `x.a` into a closure, then borrowing `x.a`.

#[allow(dead_code)]
struct S { a: String, b: String, n: i32 }

fn main() {
    let x = S { a: String::new(), b: String::new(), n: 0 };
    let c = || drop(x.a);
    let _ = &x.a;
    c();
}
