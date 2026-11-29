//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/regions/regions-ret.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn id<T>(x: T) -> T { x }

fn f(_x: &isize) -> &isize {
    return &id(3);
}

fn main() {
}
