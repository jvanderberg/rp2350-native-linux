//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/2229_closure_analysis/migrations/old_name.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Ensure that the old name for `rust_2021_incompatible_closure_captures` is still
// accepted by the compiler

#![allow(disjoint_capture_migration)]

fn main() {}
