//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/borrowck/issue-46471.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo() -> &'static u32 {
    let x = 0;
    &x
}

fn main() { }
