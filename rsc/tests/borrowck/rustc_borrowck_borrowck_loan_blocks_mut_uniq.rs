//@ milestone: M5
//@ expect: E0502
// From rustc's tests/ui/borrowck/borrowck-loan-blocks-mut-uniq.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn borrow<F>(v: &isize, f: F) where F: FnOnce(&isize) {
    f(v);
}



fn box_imm() {
    let mut v: Box<_> = Box::new(3);
    borrow(&*v,
           |w| {
            v = Box::new(4);
            assert_eq!(*v, 3);
            assert_eq!(*w, 4);
        })
}

fn main() {
}
