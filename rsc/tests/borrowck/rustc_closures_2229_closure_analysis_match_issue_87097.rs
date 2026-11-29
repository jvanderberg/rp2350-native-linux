//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/2229_closure_analysis/match/issue-87097.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
enum Variant {
    A,
    B,
}

struct A {
    field: Variant,
}

fn discriminant_is_a_ref() {
    let here = A { field: Variant::A };
    let out_ref = &here.field;

    || match out_ref {
        Variant::A => (),
        Variant::B => (),
    };
}

fn discriminant_is_a_field() {
    let here = A { field: Variant::A };

    || match here.field {
        Variant::A => (),
        Variant::B => (),
    };
}

fn main() {
    discriminant_is_a_ref();
    discriminant_is_a_field();
}
