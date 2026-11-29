//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/issue-42574-diagnostic-in-nested-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// This test illustrates a case where full NLL (enabled by the feature
// switch below) produces superior diagnostics to the NLL-migrate
// mode.

fn doit(data: &'static mut ()) {
    || doit(data);
}

fn main() { }
