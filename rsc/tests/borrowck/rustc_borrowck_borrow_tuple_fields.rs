//@ milestone: M5
//@ expect: E0499,E0502,E0505
// From rustc's tests/ui/borrowck/borrow-tuple-fields.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Foo(Box<isize>, isize);

struct Bar(isize, isize);





fn main() {
    let x: (Box<_>, _) = (Box::new(1), 2);
    let r = &x.0;
    let y = x;

    r.use_ref();

    let mut x = (1, 2);
    let a = &x.0;
    let b = &mut x.0;
    a.use_ref();

    let mut x = (1, 2);
    let a = &mut x.0;
    let b = &mut x.0;
    a.use_ref();

    let x = Foo(Box::new(1), 2);
    let r = &x.0;
    let y = x;
    r.use_ref();

    let mut x = Bar(1, 2);
    let a = &x.0;
    let b = &mut x.0;
    a.use_ref();

    let mut x = Bar(1, 2);
    let a = &mut x.0;
    let b = &mut x.0;
    a.use_mut();
}

trait Fake { fn use_mut(&mut self) { } fn use_ref(&self) { }  }
impl<T> Fake for T { }
