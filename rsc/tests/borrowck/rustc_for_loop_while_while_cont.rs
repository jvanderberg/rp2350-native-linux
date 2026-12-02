//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/while-cont.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Issue #825: Should recheck the loop condition after continuing
pub fn main() {
    let mut i = 1;
    while i > 0 {
        assert!(i > 0);
        println!("{}", i);
        i -= 1;
        continue;
    }
}
