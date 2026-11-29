//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/regions/regions-escape-method.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test a method call where the parameter `B` would (illegally) be
// inferred to a region bound in the method argument. If this program
// were accepted, then the closure passed to `s.f` could escape its
// argument.

struct S;

impl S {
    fn f<B, F>(&self, _: F) where F: FnOnce(&i32) -> B {
    }
}

fn main() {
    let s = S;
    s.f(|p| p)
}
