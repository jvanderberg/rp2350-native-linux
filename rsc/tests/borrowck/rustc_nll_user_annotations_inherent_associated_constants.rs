//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/user-annotations/inherent-associated-constants.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct A<'a>(&'a ());

impl A<'static> {
    const IC: i32 = 10;
}

fn non_wf_associated_const<'a>(x: i32) {
    A::<'a>::IC;
}

fn wf_associated_const<'a>(x: i32) {
    A::<'static>::IC;
}

fn main() {}
