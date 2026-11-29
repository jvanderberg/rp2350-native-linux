//@ milestone: M5
//@ expect: E0506
// From rustc's tests/ui/borrowck/borrowck-pat-reassign-binding.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let mut x: Option<isize> = None;
    match x {
      None => {
          // Note: on this branch, no borrow has occurred.
          x = Some(0);
      }
      Some(ref i) => {
          // But on this branch, `i` is an outstanding borrow
          x = Some(*i+1);
          drop(i);
      }
    }
    x.clone(); // just to prevent liveness warnings
}
