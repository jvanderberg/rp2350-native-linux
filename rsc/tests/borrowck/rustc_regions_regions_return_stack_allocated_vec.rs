//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/regions/regions-return-stack-allocated-vec.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that we cannot return a stack allocated slice

fn function(x: isize) -> &'static [isize] {
    &[x]
}

fn main() {
    let x = function(1);
    let y = x[0];
}
