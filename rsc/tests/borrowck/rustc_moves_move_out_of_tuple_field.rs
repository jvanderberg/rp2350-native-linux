//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/moves/move-out-of-tuple-field.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Foo(Box<isize>);



fn main() {
    let x: (Box<_>,) = (Box::new(1),);
    let y = x.0;
    let z = x.0;

    let x = Foo(Box::new(1));
    let y = x.0;
    let z = x.0;
}
