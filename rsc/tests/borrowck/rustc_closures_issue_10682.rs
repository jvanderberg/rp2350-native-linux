//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/issue-10682.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for issue #10682
// Nested `proc` usage can't use outer owned data


fn work(_: Box<isize>) {}
fn foo<F:FnOnce()>(_: F) {}

pub fn main() {
  let a = Box::new(1);
  foo(move|| { foo(move|| { work(a) }) })
}
