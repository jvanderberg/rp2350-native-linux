//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/nll/issue-27282-move-match-input-into-guard.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Issue 27282: Example 2: This sidesteps the AST checks disallowing
// mutable borrows in match guards by hiding the mutable borrow in a
// guard behind a move (of the mutably borrowed match input) within a
// closure.
//
// This example is not rejected by AST borrowck (and then reliably
// reaches the panic code when executed, despite the compiler warning
// about that match arm being unreachable.

fn main() {
    let b = &mut true;
    match b {
        &mut false => {},
        _ if { (|| { let bar = b; *bar = false; })();
                     false } => { },
        &mut true => { println!("You might think we should get here"); },
        _ => panic!("surely we could never get here, since rustc warns it is unreachable."),
    }

    let b = &mut true;
    match b {
        &mut false => {}
        _ if let Some(()) = {
            (|| { let bar = b; *bar = false; })();
            None
        } => {}
        &mut true => {}
        _ => {}
    }
}
