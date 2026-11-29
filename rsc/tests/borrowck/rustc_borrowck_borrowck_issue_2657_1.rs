//@ milestone: M5
//@ expect: E0505
// From rustc's tests/ui/borrowck/borrowck-issue-2657-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
trait Fake { fn use_mut(&mut self) { } fn use_ref(&self) { }  }
impl<T> Fake for T { }


fn main() {
    let x: Option<Box<_>> = Some(Box::new(1));
    match x {
      Some(ref _y) => {
        let _a = x;
        _y.use_ref();
      }
      _ => {}
    }
}
