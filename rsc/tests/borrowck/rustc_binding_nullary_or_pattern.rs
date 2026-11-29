//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/nullary-or-pattern.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(non_camel_case_types)]

enum blah { a, b, }

fn or_alt(q: blah) -> isize {
  match q { blah::a | blah::b => { 42 } }
}

pub fn main() {
    assert_eq!(or_alt(blah::a), 42);
    assert_eq!(or_alt(blah::b), 42);
}
