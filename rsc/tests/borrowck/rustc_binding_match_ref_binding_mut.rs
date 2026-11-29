//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-ref-binding-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(non_shorthand_field_patterns)]

struct Rec {
    f: isize
}

fn destructure(x: &mut Rec) {
    match *x {
      Rec {f: ref mut f} => *f += 1
    }
}

pub fn main() {
    let mut v = Rec {f: 22};
    destructure(&mut v);
    assert_eq!(v.f, 23);
}
