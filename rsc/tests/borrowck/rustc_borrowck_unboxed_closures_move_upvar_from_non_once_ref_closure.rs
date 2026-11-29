//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/borrowck/unboxed-closures-move-upvar-from-non-once-ref-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that a by-ref `FnMut` closure gets an error when it tries to
// consume a value.

fn call<F>(f: F) where F : Fn() {
    f();
}

fn main() {
    let y = vec![format!("World")];
    call(|| {
        y.into_iter();
    });
}
