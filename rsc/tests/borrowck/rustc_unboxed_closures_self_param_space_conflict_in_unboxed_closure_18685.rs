//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/unboxed-closures/self-param-space-conflict-in-unboxed-closure-18685.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/18685
// Test that the self param space is not used in a conflicting
// manner by unboxed closures within a default method on a trait

trait Tr {
    fn foo(&self);

    fn bar(&self) {
        (|| { self.foo() })()
    }
}

impl Tr for () {
    fn foo(&self) {}
}

fn main() {
    ().bar();
}
