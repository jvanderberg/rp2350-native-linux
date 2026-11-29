//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/pattern/bindings-after-at/copy-and-move-mixed.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that mixing `Copy` and non-`Copy` types in `@` patterns is forbidden.

#[derive(Copy, Clone)]
struct C;

struct NC<A, B>(A, B);

fn main() {
    // this compiles
    let a @ NC(b, c) = NC(C, C);

    let a @ NC(b, c @ NC(d, e)) = NC(C, NC(C, C));
}
