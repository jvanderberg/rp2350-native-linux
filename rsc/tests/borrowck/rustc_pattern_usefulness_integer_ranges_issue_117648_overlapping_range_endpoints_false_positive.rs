//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/pattern/usefulness/integer-ranges/issue-117648-overlapping_range_endpoints-false-positive.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    match (0i8, 0i8) {
        (0, _) => {}
        (..=-1, ..=0) => {}
        (1.., 0..) => {}
        (1.., ..=-1) | (..=-1, 1..) => {}
    }
}
