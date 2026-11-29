//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/lifetimes/ref-pattern-lifetime-annotation-13665.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/13665


fn foo<'r>() {
  let maybe_value_ref: Option<&'r u8> = None;

  let _ = maybe_value_ref.map(|& ref v| v);
  let _ = maybe_value_ref.map(|& ref v| -> &'r u8 {v});
  let _ = maybe_value_ref.map(|& ref v: &'r u8| -> &'r u8 {v});
  let _ = maybe_value_ref.map(|& ref v: &'r u8| {v});
}

fn main() {
  foo();
}
