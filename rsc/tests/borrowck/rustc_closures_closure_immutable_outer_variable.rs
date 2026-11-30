//@ milestone: M6
//@ expect: E0594
// From rustc's tests/ui/closures/closure-immutable-outer-variable.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Point at the captured immutable outer variable

fn foo(mut f: Box<dyn FnMut()>) {
    f();
}

fn main() {
    let y = true;
    foo(Box::new(move || y = !y) as Box<_>);
}
