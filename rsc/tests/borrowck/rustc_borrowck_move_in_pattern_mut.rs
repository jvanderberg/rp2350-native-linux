//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/borrowck/move-in-pattern-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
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
    if let Some(mut x) = s {
        x = S;
    }
    foo(s);
    let mut e = E::V { s: S };
    let E::V { s: mut x } = e;
    x = S;
    bar(e);
}
