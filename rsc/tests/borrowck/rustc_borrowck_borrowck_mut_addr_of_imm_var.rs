//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/borrowck-mut-addr-of-imm-var.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let x: isize = 3;
    let y: &mut isize = &mut x;
    *y = 5;
    println!("{}", *y);
}
