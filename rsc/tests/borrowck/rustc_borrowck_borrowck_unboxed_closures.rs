//@ milestone: M5
//@ expect: E0382,E0502,E0596
// From rustc's tests/ui/borrowck/borrowck-unboxed-closures.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn a<F:Fn(isize, isize) -> isize>(mut f: F) {
    let g = &mut f;
    f(1, 2);
    use_mut(g);
}
fn b<F:FnMut(isize, isize) -> isize>(f: F) {
    f(1, 2);
}

fn c<F:FnOnce(isize, isize) -> isize>(f: F) {
    f(1, 2);
    f(1, 2);
}

fn main() {}

fn use_mut<T>(_: &mut T) { }
