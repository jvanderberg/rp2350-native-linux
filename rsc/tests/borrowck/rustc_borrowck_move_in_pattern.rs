//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/borrowck/move-in-pattern.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Issue #63988
#[derive(Debug)]
struct S;
fn foo(_: Option<S>) {}

enum E {
    V {
        s: S,
    }
}
fn bar(_: E) {}

fn main() {
    let s = Some(S);
    if let Some(x) = s {
        let _ = x;
    }
    foo(s);
    let e = E::V { s: S };
    let E::V { s: x } = e;
    let _ = x;
    bar(e);
}
