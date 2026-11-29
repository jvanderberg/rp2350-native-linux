//@ milestone: M5
//@ expect: E0594
// From rustc's tests/ui/let-else/let-else-binding-explicit-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// from rfc2005 test suite



// Verify the binding mode shifts - only when no `&` are auto-dereferenced is the
// final default binding mode mutable.

fn main() {
    let Some(n) = &&Some(5i32) else { return };
    *n += 1;
    let _ = n;

    let Some(n) = &mut &Some(5i32) else { return };
    *n += 1;
    let _ = n;

    let Some(n) = &&mut Some(5i32) else { return };
    *n += 1;
    let _ = n;
}
