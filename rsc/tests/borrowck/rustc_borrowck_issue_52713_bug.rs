//@ milestone: M5
//@ expect: E0506
// From rustc's tests/ui/borrowck/issue-52713-bug.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for a bug in #52713: this was an optimization for
// computing liveness that wound up accidentally causing the program
// below to be accepted.

fn foo<'a>(x: &'a mut u32) -> u32 {
    let mut x = 22;
    let y = &x;
    if false {
        return x;
    }

    x += 1;
    println!("{}", y);
    return 0;
}

fn main() { }
