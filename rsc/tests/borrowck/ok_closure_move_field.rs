//@ milestone: M6
//@ expect: accept
//@ known: E: closures not supported (M6)
// Closure probe 7 (docs/rsc-m6-closures-borrowck.md 1.1): moving `x.a` into a closure leaves `x.b` usable.

#[allow(dead_code)]
struct S { a: String, b: String, n: i32 }

fn main() {
    let x = S { a: String::new(), b: String::new(), n: 0 };
    let c = || drop(x.a);
    let _ = &x.b;
    c();
}
