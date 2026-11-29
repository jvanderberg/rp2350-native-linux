//@ milestone: M6
//@ expect: E0594
//@ known: borrowck: E0596 for E0594 (a capture the body assigns; the creator sees only its &mut)
// From rustc's tests/ui/closures/2229_closure_analysis/diagnostics/cant-mutate-imm.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Ensure that diagnostics for mutability error (because the root variable
// isn't mutable) work with `capture_disjoint_fields` enabled.

fn mut_error_struct() {
    let x = (10, 10);
    let y = (x, 10);
    let z = (y, 10);

    let mut c = || {
        z.0.0.0 = 20;
    };

    c();
}

fn mut_error_box() {
    let x = (10, 10);
    let bx = Box::new(x);

    let mut c = || {
        bx.0 = 20;
    };

    c();
}

fn main() {
    mut_error_struct();
    mut_error_box();
}
