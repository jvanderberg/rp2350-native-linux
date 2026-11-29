//@ milestone: M6
//@ expect: E0382
// From rustc's tests/ui/closures/issue-67123.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo<T>(t: T) {
    || { t; t; };
}

fn main() {}
