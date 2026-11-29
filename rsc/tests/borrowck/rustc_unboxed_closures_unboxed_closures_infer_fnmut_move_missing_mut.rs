//@ milestone: M6
//@ expect: E0596
// From rustc's tests/ui/unboxed-closures/unboxed-closures-infer-fnmut-move-missing-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that we are able to infer a suitable kind for this closure
// that is just called (`FnMut`).

fn main() {
    let mut counter = 0;
    let tick = move || counter += 1;
    tick();
}
