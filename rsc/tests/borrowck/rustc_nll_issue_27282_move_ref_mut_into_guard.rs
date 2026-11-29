//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/nll/issue-27282-move-ref-mut-into-guard.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Issue 27282: Example 1: This sidesteps the AST checks disallowing
// mutable borrows in match guards by hiding the mutable borrow in a
// guard behind a move (of the ref mut pattern id) within a closure.

fn main() {
    match Some(&4) {
        None => {},
        ref mut foo
            if { (|| { let mut bar = foo; bar.take() })(); false } => {},
        Some(s) => std::process::exit(*s),
    }

    match Some(&4) {
        None => {},
        ref mut foo
            if let Some(()) = { (|| { let mut bar = foo; bar.take() })(); None } => {},
        Some(s) => std::process::exit(*s),
    }
}
