//@ milestone: M5
//@ expect: E0505
//@ known: E: `let z = *a` out of a Box gives E0507; Box moves not in M5
// From rustc's tests/ui/borrowck/borrowck-move-from-subpath-of-borrowed-path.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// verify that an error is raised when trying to move out of a
// borrowed path.





fn main() {
    let a: Box<Box<_>> = Box::new(Box::new(2));
    let b = &a;

    let z = *a;
    b.use_ref();
}

trait Fake { fn use_mut(&mut self) { } fn use_ref(&self) { }  }
impl<T> Fake for T { }
