//@ milestone: M6
//@ expect: E0502
//@ known: E: closures not supported (M6)
// Closure probe 13 (docs/rsc-m6-closures-borrowck.md 1.1): min-capture: `x.n += 1; &x` captures `x` by mutable reference, which conflicts with `&x.b`.

#[allow(dead_code)]
struct S { a: String, b: String, n: i32 }

fn main() {
    let mut x = S { a: String::new(), b: String::new(), n: 0 };
    let rb = &x.b;
    let mut c = || {
        x.n += 1;
        let _ = &x;
    };
    c();
    let _ = rb;
}
