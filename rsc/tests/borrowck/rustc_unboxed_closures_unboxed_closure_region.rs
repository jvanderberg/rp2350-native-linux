//@ milestone: M6
//@ expect: E0373
// From rustc's tests/ui/unboxed-closures/unboxed-closure-region.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that an unboxed closure that captures a free variable by
// reference cannot escape the region of that variable.


fn main() {
    let _f = {
        let x = 0;
        || x
    };
    _f;
}
