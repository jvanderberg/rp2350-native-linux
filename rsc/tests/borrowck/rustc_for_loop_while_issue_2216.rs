//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/issue-2216.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unreachable_code)]
pub fn main() {
    let mut x = 0;

    'foo: loop {
        'bar: loop {
            loop {
                if 1 == 2 {
                    break 'foo;
                }
                else {
                    break 'bar;
                }
            }
            continue 'foo;
        }
        x = 42;
        break;
    }

    println!("{}", x);
    assert_eq!(x, 42);
}
