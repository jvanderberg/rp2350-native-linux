//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/pattern/bindings-after-at/borrowck-move-and-move.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that moving on both sides of an `@` pattern is not allowed.

fn main() {
    struct U; // Not copy!

    // Prevent promotion:
    fn u() -> U {
        U
    }

    let a @ b = U;

    let a @ (b, c) = (U, U);

    let a @ (b, c) = (u(), u());

    match Ok(U) {
        a @ Ok(b) | a @ Err(b) => {}
    }

    fn fun(a @ b: U) {}

    match [u(), u(), u(), u()] {
        xs @ [a, .., b] => {}
    }

    match [u(), u(), u(), u()] {
        xs @ [_, ys @ .., _] => {}
    }
}
