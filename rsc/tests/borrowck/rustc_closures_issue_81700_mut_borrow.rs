//@ milestone: M6
//@ expect: E0596
// From rustc's tests/ui/closures/issue-81700-mut-borrow.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo(x: &mut u32) {
    let bar = || { foo(x); };
    bar();
}
fn main() {}
