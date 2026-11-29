//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-simple.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let mut x: isize = 3;
    let y: &mut isize = &mut x;
    *y = 5;
    println!("{}", *y);
}
