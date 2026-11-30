//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/let-else/let-else-binding-explicit-mut-borrow.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Slightly different from explicit-mut-annotated -- this won't show an error until borrowck.
// Should it show a type error instead?



fn main() {
    let Some(n): &mut Option<i32> = &mut &Some(5i32) else {
        return
    };
    *n += 1;
    let _ = n;
}
