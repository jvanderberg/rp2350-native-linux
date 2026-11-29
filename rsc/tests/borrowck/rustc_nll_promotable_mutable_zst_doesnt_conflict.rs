//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/nll/promotable-mutable-zst-doesnt-conflict.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Check that mutable promoted length zero arrays don't check for conflicting
// access


pub fn main() {
    let mut x: Vec<&[i32; 0]> = Vec::new();
    for _ in 0..10 {
        x.push(&[]);
    }
}
