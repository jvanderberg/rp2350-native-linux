//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/borrowck-borrow-immut-deref-of-box-as-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct A;

impl A {
    fn foo(&mut self) {
    }
}



pub fn main() {
    let a: Box<_> = Box::new(A);
    a.foo();
}
