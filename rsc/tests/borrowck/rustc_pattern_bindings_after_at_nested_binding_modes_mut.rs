//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/pattern/bindings-after-at/nested-binding-modes-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let mut is_mut @ not_mut = 42;
    &mut is_mut;
    &mut not_mut;

    let not_mut @ mut is_mut = 42;
    &mut is_mut;
    &mut not_mut;
}
