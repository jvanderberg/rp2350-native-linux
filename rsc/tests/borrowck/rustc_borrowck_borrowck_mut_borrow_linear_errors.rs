//@ milestone: M5
//@ expect: E0499
// From rustc's tests/ui/borrowck/borrowck-mut-borrow-linear-errors.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test to ensure we only report an error for the first issued loan that
// conflicts with a new loan, as opposed to every issued loan.  This keeps us
// down to O(n) errors (for n problem lines), instead of O(n^2) errors.

fn main() {
    let mut x = 1;
    let mut addr = vec![];
    loop {
        match 1 {
            1 => { addr.push(&mut x); }
            2 => { addr.push(&mut x); }
            _ => { addr.push(&mut x); }
        }
    }
}
