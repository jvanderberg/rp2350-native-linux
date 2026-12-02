//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/borrowed-ptr-pattern-3.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo<'r>(s: &'r usize) -> bool {
    match s {
        &3 => true,
        _ => false
    }
}

pub fn main() {
    assert!(foo(&3));
    assert!(!foo(&4));
}
