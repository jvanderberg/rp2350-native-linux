//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/2229_closure_analysis/issue-92724-needsdrop-query-cycle.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// ICEs if checking if there is a significant destructor causes a query cycle

#![warn(rust_2021_incompatible_closure_captures)]
pub struct Foo(Bar);
pub struct Bar(Baz);
pub struct Baz(Vec<Foo>);

impl Foo {
    pub fn baz(self, v: Baz) -> Baz {
        (|| v)()
    }
}
fn main() {}
