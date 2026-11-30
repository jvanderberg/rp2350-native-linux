//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/break.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let mut i = 0;
    while i < 20 { i += 1; if i == 10 { break; } }
    assert_eq!(i, 10);
    loop { i += 1; if i == 20 { break; } }
    assert_eq!(i, 20);
    let xs = [1, 2, 3, 4, 5, 6];
    for x in &xs {
        if *x == 3 { break; } assert!(*x <= 3);
    }
    i = 0;
    while i < 10 { i += 1; if i % 2 == 0 { continue; } assert!(i % 2 != 0); }
    i = 0;
    loop {
        i += 1; if i % 2 == 0 { continue; } assert!(i % 2 != 0);
        if i >= 10 { break; }
    }
    let ys = vec![1, 2, 3, 4, 5, 6];
    for x in &ys {
        if *x % 2 == 0 { continue; }
        assert!(*x % 2 != 0);
    }
}
