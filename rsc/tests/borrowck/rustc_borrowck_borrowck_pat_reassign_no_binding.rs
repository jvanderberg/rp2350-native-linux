//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/borrowck/borrowck-pat-reassign-no-binding.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let mut x = None;
    match x {
      None => {
        // It is ok to reassign x here, because there is in
        // fact no outstanding loan of x!
        x = Some(0);
      }
      Some(_) => { }
    }
    assert_eq!(x, Some(0));
}
