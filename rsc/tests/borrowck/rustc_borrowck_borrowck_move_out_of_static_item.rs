//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/borrowck/borrowck-move-out-of-static-item.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Ensure that moves out of static items is forbidden

struct Foo {
    foo: isize,
}

static BAR: Foo = Foo { foo: 5 };


fn test(f: Foo) {
    let f = Foo { foo: 4, ..f };
    println!("{}", f.foo);
}

fn main() {
    test(BAR);
}
