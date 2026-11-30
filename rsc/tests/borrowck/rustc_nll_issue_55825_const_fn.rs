//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/nll/issue-55825-const-fn.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for issue #55825
// Tests that we don't emit a spurious warning in NLL mode


const fn no_dyn_trait_ret() -> &'static dyn std::fmt::Debug { &() }

fn main() { }
