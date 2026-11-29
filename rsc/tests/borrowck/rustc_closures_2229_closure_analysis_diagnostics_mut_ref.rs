//@ milestone: M6
//@ expect: E0596
// From rustc's tests/ui/closures/2229_closure_analysis/diagnostics/mut_ref.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that we can't mutate a place if we need to deref an imm-borrow
// to reach it.

fn imm_mut_ref() {
    let mut x = String::new();
    let y = String::new();
    let mref_x = &mut x;
    let ref_mref_x = &mref_x;

    let c = || {
        **ref_mref_x = y;
    };

    c();
}

fn mut_imm_ref() {
    let x = String::new();
    let y = String::new();
    let mut ref_x = &x;
    let mref_ref_x = &mut ref_x;

    let c = || {
        **mref_ref_x = y;
    };

    c();
}

fn main() {
    imm_mut_ref();
    mut_imm_ref();
}
