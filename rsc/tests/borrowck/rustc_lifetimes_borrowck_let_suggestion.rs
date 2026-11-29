//@ milestone: M5
//@ expect: E0716
// From rustc's tests/ui/lifetimes/borrowck-let-suggestion.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn f() {
    let mut x = vec![1].iter();
    x.use_mut();
}

fn main() {
    f();
}

trait Fake { fn use_mut(&mut self) { } fn use_ref(&self) { }  }
impl<T> Fake for T { }
