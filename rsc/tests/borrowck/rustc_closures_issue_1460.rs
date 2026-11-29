//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/issue-1460.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    {|i: u32| if 1 == i { }};
}
