//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-ref-binding-mut-option.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let mut v = Some(22);
    match v {
      None => {}
      Some(ref mut p) => { *p += 1; }
    }
    assert_eq!(v, Some(23));
}
