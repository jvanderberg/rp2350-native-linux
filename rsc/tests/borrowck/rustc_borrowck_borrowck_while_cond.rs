//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/borrowck-while-cond.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let x: bool;
    while x { }
}
