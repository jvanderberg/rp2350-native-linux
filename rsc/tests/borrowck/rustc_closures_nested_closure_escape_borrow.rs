//@ milestone: M6
//@ expect: reject
// From rustc's tests/ui/closures/nested-closure-escape-borrow.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for <https://github.com/rust-lang/rust/issues/49824>
fn main() {
    let mut x = 0;
    || {
        || {
            let _y = &mut x;
        }
    };
}
