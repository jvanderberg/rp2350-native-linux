//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/nll/user-annotations/closure-sig.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// This test fails if #104478 is fixed before #104477.


struct Printer<'a, 'b>(&'a (), &'b ());

impl Printer<'_, '_> {
    fn test(self) {
        let clo = |_: &'_ Self| {};
        clo(&self);
        clo(&self);
    }
}

fn main() {}
