//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/2229_closure_analysis/migrations/nested-copy-drops-83176.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for https://github.com/rust-lang/rust/issues/83176.

#![warn(rust_2021_incompatible_closure_captures)]
#![allow(dropping_references, dropping_copy_types)]

fn main() {
    if let a = "" {
        drop(|_: ()| drop(a));
    }
}
