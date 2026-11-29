//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/loop-break-cont-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
  let _i = 0_usize;
  loop {
    break;
  }
  assert!(true);
}
