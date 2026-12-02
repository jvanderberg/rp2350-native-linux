//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/foreach-external-iterators-break.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let x = [1; 100];
    let mut y = 0;
    for i in &x[..] {
        if y > 10 {
            break;
        }
        y += *i;
    }
    assert_eq!(y, 11);
}
