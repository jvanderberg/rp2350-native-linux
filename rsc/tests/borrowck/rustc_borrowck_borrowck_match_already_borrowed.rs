//@ milestone: M5
//@ expect: E0503
// From rustc's tests/ui/borrowck/borrowck-match-already-borrowed.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
enum Foo {
    A(i32),
    B
}

fn match_enum() {
    let mut foo = Foo::B;
    let p = &mut foo;
    let _ = match foo {
        Foo::B => 1,
        _ => 2,
        Foo::A(x) => x
    };
    drop(p);
}


fn main() {
    let mut x = 1;
    let r = &mut x;
    let _ = match x {
        x => x + 1,
        y => y + 2,
    };
    drop(r);
}
