//@ milestone: M5
//@ expect: E0594
// From rustc's tests/ui/let-else/let-else-binding-immutable.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// from rfc2005 test suite



pub fn main() {
    let Some(x) = &Some(3) else {
        panic!();
    };
    *x += 1;
}
