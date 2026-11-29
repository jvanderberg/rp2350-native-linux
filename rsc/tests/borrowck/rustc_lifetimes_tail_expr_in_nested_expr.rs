//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/lifetimes/tail-expr-in-nested-expr.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let _ = { String::new().as_str() }.len();
}
