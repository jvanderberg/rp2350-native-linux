//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/let-else/let-else.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let Some(x) = Some(1) else {
        return;
    };
    assert_eq!(x, 1);
}
