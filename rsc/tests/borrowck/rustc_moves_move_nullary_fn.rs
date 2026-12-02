//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/moves/move-nullary-fn.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Issue #922

fn f2<F>(_thing: F) where F: FnOnce() { }

fn f<F>(thing: F) where F: FnOnce() {
    f2(thing);
}

pub fn main() {
    f(|| {});
}
