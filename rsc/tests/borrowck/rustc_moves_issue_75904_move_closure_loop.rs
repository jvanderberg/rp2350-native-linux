//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/moves/issue-75904-move-closure-loop.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for issue #75904
// Tests that we point at an expression
// that required the upvar to be moved, rather than just borrowed.

struct NotCopy;

fn main() {
    let mut a = NotCopy;
    loop {
        || {
            &mut a;
            a;
        };
    }
}
