//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/borrowck/borrowck-issue-2657-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {

    let x: Option<Box<_>> = Some(Box::new(1));

    match x {
      Some(ref y) => {
        let _b = *y;
      }
      _ => {}
    }
}
