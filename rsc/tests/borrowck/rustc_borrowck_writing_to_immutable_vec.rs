//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/writing-to-immutable-vec.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let v: Vec<isize> = vec![1, 2, 3];
    v[1] = 4;
}
