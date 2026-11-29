//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/foreach-external-iterators-nested.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let x = [1; 100];
    let y = [2; 100];
    let mut p = 0;
    let mut q = 0;
    for i in &x[..] {
        for j in &y[..] {
            p += *j;
        }
        q += *i + p;
    }
    assert_eq!(q, 1010100);
}
