//@ milestone: M5
//@ expect: E0499
// From rustc's tests/ui/borrowck/mut-borrow-outside-loop.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// ensure borrowck messages are correct outside special case

fn main() {
    let mut void = ();

    let first = &mut void;
    let second = &mut void;
    first.use_mut();
    second.use_mut();

    loop {
        let mut inner_void = ();

        let inner_first = &mut inner_void;
        let inner_second = &mut inner_void;
        inner_second.use_mut();
        inner_first.use_mut();
    }
}

trait Fake { fn use_mut(&mut self) { } fn use_ref(&self) { }  }
impl<T> Fake for T { }
