//@ milestone: M5
//@ expect: E0506
// From rustc's tests/ui/regions/regions-pattern-typing-issue-19997.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let a0 = 0;
    let f = 1;
    let mut a1 = &a0;
    match (&a1,) {
        (&ref b0,) => {
            a1 = &f;
            drop(b0);
        }
    }
}
