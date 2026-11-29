//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/unboxed-closures/unboxed-closures-static-call-fn-once.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let onetime = |x| x;
    onetime(0);
}
