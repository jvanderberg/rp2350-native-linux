//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/borrowed-ptr-pattern.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo<T:Clone>(x: &T) -> T{
    match x {
        &ref a => (*a).clone()
    }
}

pub fn main() {
    assert_eq!(foo(&3), 3);
    assert_eq!(foo(&'a'), 'a');
}
