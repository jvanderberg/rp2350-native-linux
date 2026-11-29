//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/user-annotations/ascribed-type-wf.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for #101350.

trait Trait {
    type Ty;
}

impl Trait for &'static () {
    type Ty = ();
}

fn extend<'a>() {
    None::<<&'a () as Trait>::Ty>;
}

fn main() {}
