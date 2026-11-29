//@ milestone: M6
//@ expect: accept
//@ known: E: closures not supported (M6)
// Closure probe 12 (docs/rsc-m6-closures-borrowck.md 1.1): `&x.a` and `&mut x.n` captured with `&x.b` held.

#[allow(dead_code)]
struct S { a: String, b: String, n: i32 }

fn main() {
    let mut x = S { a: String::new(), b: String::new(), n: 0 };
    let rb = &x.b;
    let mut c = || {
        let _ = &x.a;
        let _ = &mut x.n;
    };
    c();
    let _ = rb;
}
