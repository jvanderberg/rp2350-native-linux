//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/let-assignability.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn f() {
    let a: Box<_> = Box::new(1);
    let b: &isize = &*a;
    println!("{}", b);
}

pub fn main() {
    f();
}
