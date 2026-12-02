//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/borrowck-uninit-in-assignop.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Tests that the use of uninitialized variable in assignment operator
// expression is detected.

pub fn main() {
    let x: isize;
    x += 1;

    let x: isize;
    x -= 1;

    let x: isize;
    x *= 1;

    let x: isize;
    x /= 1;

    let x: isize;
    x %= 1;

    let x: isize;
    x ^= 1;

    let x: isize;
    x &= 1;

    let x: isize;
    x |= 1;

    let x: isize;
    x <<= 1;

    let x: isize;
    x >>= 1;
}
