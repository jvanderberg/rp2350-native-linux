//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/regions/regions-reborrow-from-shorter-mut-ref-mut-ref.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Issue #8624. Test for reborrowing with 3 levels, not just two.

fn copy_borrowed_ptr<'a, 'b, 'c>(p: &'a mut &'b mut &'c mut isize) -> &'b mut isize {
    &mut ***p
}

fn main() {
}
