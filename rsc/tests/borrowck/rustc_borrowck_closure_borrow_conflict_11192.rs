//@ milestone: M5
//@ expect: E0502
// From rustc's tests/ui/borrowck/closure-borrow-conflict-11192.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/11192

struct Foo {
    x: isize
}


impl Drop for Foo {
    fn drop(&mut self) {
        println!("drop {}", self.x);
    }
}


fn main() {
    let mut ptr: Box<_> = Box::new(Foo { x: 0 });
    let mut test = |foo: &Foo| {
        println!("access {}", foo.x);
        ptr = Box::new(Foo { x: ptr.x + 1 });
        println!("access {}", foo.x);
    };
    test(&*ptr);
}
