//@ milestone: M6
//@ expect: E0594
// From rustc's tests/ui/unboxed-closures/unboxed-closures-mutated-upvar-from-fn-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that a by-ref `FnMut` closure gets an error when it tries to
// mutate a value.

fn call<F>(f: F) where F : Fn() {
    f();
}

fn main() {
    let mut counter = 0;
    call(|| {
        counter += 1;
    });
}
