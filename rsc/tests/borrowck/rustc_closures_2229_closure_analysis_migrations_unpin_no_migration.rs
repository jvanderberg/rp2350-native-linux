//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/2229_closure_analysis/migrations/unpin_no_migration.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![deny(rust_2021_incompatible_closure_captures)]
#![allow(unused_must_use)]

fn filter_try_fold(
    predicate: &mut impl FnMut() -> bool,
) -> impl FnMut() -> bool + '_ {
    move || predicate()
}

fn main() {
    filter_try_fold(&mut || true);
}
