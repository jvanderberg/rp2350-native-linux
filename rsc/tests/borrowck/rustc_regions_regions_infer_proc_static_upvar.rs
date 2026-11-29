//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/regions/regions-infer-proc-static-upvar.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that, when a variable of type `&T` is captured inside a proc,
// we correctly infer/require that its lifetime is 'static.

fn foo<F:FnOnce()+'static>(_p: F) { }

static i: isize = 3;

fn capture_local() {
    let x = 3;
    let y = &x;
    foo(move|| {
        let _a = *y;
    });
}

fn capture_static() {
    // Legal because &i can have static lifetime:
    let y = &i;
    foo(move|| {
        let _a = *y;
    });
}

fn main() { }
