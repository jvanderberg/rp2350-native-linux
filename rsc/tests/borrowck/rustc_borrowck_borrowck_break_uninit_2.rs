//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/borrowck-break-uninit-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo() -> isize {
    let x: isize;

    while 1 != 2  {
        break;
        x = 0;
    }

    println!("{}", x);

    return 17;
}

fn main() { println!("{}", foo()); }
