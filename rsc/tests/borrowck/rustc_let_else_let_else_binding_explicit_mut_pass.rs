//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/let-else/let-else-binding-explicit-mut-pass.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let Some(n) = &mut &mut Some(5i32) else { return; };
    *n += 1; // OK
    let _ = n;

    let Some(n): &mut Option<i32> = &mut &mut Some(5i32) else { return; };
    *n += 1; // OK
    let _ = n;
}
