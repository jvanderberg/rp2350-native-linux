//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/borrowck/borrowck-move-by-capture-ok.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let bar: Box<_> = Box::new(3);
    let h = || -> isize { *bar };
    assert_eq!(h(), 3);
}
