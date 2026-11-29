//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-ref-binding.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn destructure(x: Option<isize>) -> isize {
    match x {
      None => 0,
      Some(ref v) => *v
    }
}

pub fn main() {
    assert_eq!(destructure(Some(22)), 22);
}
