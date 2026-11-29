//@ milestone: M6
//@ expect: E0382
// From rustc's tests/ui/closures/print/closure-print-generic-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn to_fn_once<F: FnOnce()>(f: F) -> F {
    f
}

fn f<T: std::fmt::Display>(y: T) {
    struct Foo<U: std::fmt::Display> {
        x: U,
    };

    let foo = Foo { x: "x" };

    let c = to_fn_once(move || {
        println!("{} {}", foo.x, y);
    });

    c();
    c();
}

fn main() {
    f("S");
}
