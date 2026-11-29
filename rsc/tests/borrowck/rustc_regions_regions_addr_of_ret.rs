//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-addr-of-ret.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn f(x: &isize) -> &isize {
    return &*x;
}

pub fn main() {
    let three = &3;
    println!("{}", *f(three));
}
