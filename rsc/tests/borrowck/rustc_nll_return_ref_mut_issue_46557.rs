//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/nll/return-ref-mut-issue-46557.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for issue #46557

fn gimme_static_mut() -> &'static mut u32 {
    let ref mut x = 1234543;
    x
}

fn main() {}
