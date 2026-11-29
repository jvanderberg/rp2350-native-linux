//@ milestone: M6
//@ expect: accept
//@ known: E: closures not supported (M6)
// Closure probe 14 (docs/rsc-m6-closures-borrowck.md 1.1): `move || x.n` copies the Copy field only, with `&x.a` held.

#[allow(dead_code)]
struct S { a: String, b: String, n: i32 }

fn main() {
    let x = S { a: String::new(), b: String::new(), n: 0 };
    let ra = &x.a;
    let c = move || x.n;
    c();
    let _ = ra;
}
