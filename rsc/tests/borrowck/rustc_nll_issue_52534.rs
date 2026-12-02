//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/nll/issue-52534.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo(_: impl FnOnce(&u32) -> &u32) {
}

fn baz(_: impl FnOnce(&u32, u32) -> &u32) {
}

fn bar() {
    let x = 22;
    foo(|a| &x)
}

fn foobar() {
    let y = 22;
    baz(|first, second| &y)
}

fn main() { }
