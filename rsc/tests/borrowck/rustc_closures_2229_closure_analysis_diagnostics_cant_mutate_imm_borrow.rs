//@ milestone: M6
//@ expect: E0596
// From rustc's tests/ui/closures/2229_closure_analysis/diagnostics/cant-mutate-imm-borrow.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that if we deref an immutable borrow to access a Place,
// then we can't mutate the final place.

fn main() {
    let mut x = (format!(""), format!("X2"));
    let mut y = (&x, "Y");
    let z = (&mut y, "Z");

    // `x.0` is mutable but we access `x` via `*z.0.0`, which is an immutable reference and
    // therefore can't be mutated.
    let mut c = || {
        z.0.0.0 = format!("X1");
    };

    c();
}
