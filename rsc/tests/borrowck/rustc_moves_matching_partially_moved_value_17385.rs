//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/moves/matching-partially-moved-value-17385.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/17385
struct X(isize);

enum Enum {
    Variant1,
    Variant2
}

impl Drop for X {
    fn drop(&mut self) {}
}
impl Drop for Enum {
    fn drop(&mut self) {}
}

fn main() {
    let foo = X(1);
    drop(foo);
    match foo {
        X(1) => (),
        _ => unreachable!()
    }

    let e = Enum::Variant2;
    drop(e);
    match e {
        Enum::Variant1 => unreachable!(),
        Enum::Variant2 => ()
    }
}
