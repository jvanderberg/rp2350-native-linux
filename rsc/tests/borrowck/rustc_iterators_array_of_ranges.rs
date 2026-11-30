//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/iterators/array-of-ranges.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    for _ in [0..1] {}
    for _ in [0..=1] {}
    for _ in [0..] {}
    for _ in [..1] {}
    for _ in [..=1] {}
    let start = 0;
    let end = 0;
    for _ in [start..end] {}
    let array_of_range = [start..end];
    for _ in array_of_range {}
    for _ in [0..1, 2..3] {}
    for _ in [0..=1] {}
}
