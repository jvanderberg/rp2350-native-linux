//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/nll/user-annotations/method-ufcs-inherent-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Check that substitutions given on the self type (here, `A`) carry
// through to NLL.

struct A<'a> { x: &'a u32 }

impl<'a> A<'a> {
    fn new<'b, T>(x: &'a u32, y: T) -> Self {
        Self { x }
    }
}

fn foo<'a>() {
    let v = 22;
    let x = A::<'a>::new(&v, 22);
}

fn main() {}
