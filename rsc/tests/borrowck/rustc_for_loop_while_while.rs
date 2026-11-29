//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/while.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let mut x: isize = 10;
    let mut y: isize = 0;
    while y < x { println!("{}", y); println!("hello"); y = y + 1; }
    while x > 0 {
        println!("goodbye");
        x = x - 1;
        println!("{}", x);
    }
}
