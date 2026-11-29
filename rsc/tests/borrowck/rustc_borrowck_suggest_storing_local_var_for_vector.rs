//@ milestone: M5
//@ expect: E0502
// From rustc's tests/ui/borrowck/suggest-storing-local-var-for-vector.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let mut vec = vec![0u32; 420];
    vec[vec.len() - 1] = 123;
}
