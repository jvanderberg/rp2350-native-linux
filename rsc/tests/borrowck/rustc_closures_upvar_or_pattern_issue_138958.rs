//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/upvar-or-pattern-issue-138958.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn f(x: (u32, u32)) {
    let _ = || {
        let ((0, a) | (a, _)) = x;
        a
    };
}

fn main() {}
