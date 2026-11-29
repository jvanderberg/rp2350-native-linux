//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/unboxed-closures/issue-18661.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that param substitutions from the correct environment are
// used when codegenning unboxed closure calls.


pub fn inside<F: Fn()>(c: F) {
    c();
}

// Use different number of type parameters and closure type to trigger
// an obvious ICE when param environments are mixed up
pub fn outside<A,B>() {
    inside(|| {});
}

fn main() {
    outside::<(),()>();
}
