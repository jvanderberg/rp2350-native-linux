//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/issue-111554.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Foo {}

impl Foo {
    pub fn foo(&mut self) {
        || bar(&mut self);
    }

    pub fn baz(&self) {
        || bar(&mut self);
    }

    pub fn qux(mut self) {
        || bar(&mut self);
        // OK
    }

    pub fn quux(self) {
        || bar(&mut self);
    }
}

fn bar(_: &mut Foo) {}

fn main() {}
