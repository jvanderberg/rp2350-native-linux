//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/lifetimes/nested.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn method<'a>(_i: &'a i32) {
    fn inner<'a>(_j: &'a f32) {}
}

fn main() {}
