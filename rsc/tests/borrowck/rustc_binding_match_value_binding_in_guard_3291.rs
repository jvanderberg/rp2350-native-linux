//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-value-binding-in-guard-3291.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo(x: Option<Box<isize>>, b: bool) -> isize {
    match x {
      None => { 1 }
      Some(ref x) if b => { *x.clone() }
      Some(_) => { 0 }
    }
}

pub fn main() {
    foo(Some(Box::new(22)), true);
    foo(Some(Box::new(22)), false);
    foo(None, true);
    foo(None, false);
}
