//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/unboxed-closures/unboxed-closures-single-word-env.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Ensures that single-word environments work right in unboxed closures.
// These take a different path in codegen.

fn a<F:Fn(isize, isize) -> isize>(f: F) -> isize {
    f(1, 2)
}

fn b<F:FnMut(isize, isize) -> isize>(mut f: F) -> isize {
    f(3, 4)
}

fn c<F:FnOnce(isize, isize) -> isize>(f: F) -> isize {
    f(5, 6)
}

fn main() {
    let z = 10;
    assert_eq!(a(move |x: isize, y| x + y + z), 13);
    assert_eq!(b(move |x: isize, y| x + y + z), 17);
    assert_eq!(c(move |x: isize, y| x + y + z), 21);
}
