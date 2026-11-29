//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/mir/mir_call_with_associated_type.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
trait Trait {
    type Type;
}

impl<'a> Trait for &'a () {
    type Type = u32;
}

fn foo<'a>(t: <&'a () as Trait>::Type) -> <&'a () as Trait>::Type {
    t
}

fn main() {
    assert_eq!(foo(4), 4);
}
