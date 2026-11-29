//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/closure-bounds-static-cant-capture-borrowed.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn bar<F>(blk: F) where F: FnOnce() + 'static {
}

fn foo(x: &()) {
    bar(|| {
        let _ = x;
    })
}

fn main() {
}
