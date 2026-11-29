//@ milestone: M5
//@ expect: E0716
// From rustc's tests/ui/borrowck/fn-item-check-trait-ref.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// The method `assert_static` should be callable only for static values,
// because the impl has an implied bound `where T: 'static`.


trait AnyStatic<Witness>: Sized {
    fn assert_static(self) {}
}

impl<T> AnyStatic<&'static T> for T {}

fn main() {
    (&String::new()).assert_static();
}
