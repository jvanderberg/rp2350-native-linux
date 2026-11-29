//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/nll/self-assign-ref-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Check that `*y` isn't borrowed after `y = y`.


fn main() {
    let mut x = 1;
    {
        let mut y = &mut x;
        y = y;
        y;
    }
    x;
    {
        let mut y = &mut x;
        y = y;
        y = y;
        y;
    }
    x;
}
