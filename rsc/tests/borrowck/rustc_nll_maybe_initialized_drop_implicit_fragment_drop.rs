//@ milestone: M5
//@ expect: E0506
// From rustc's tests/ui/nll/maybe-initialized-drop-implicit-fragment-drop.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Wrap<'p> { p: &'p mut i32 }

impl<'p> Drop for Wrap<'p> {
    fn drop(&mut self) {
        *self.p += 1;
    }
}

struct Foo<'p> { a: String, b: Wrap<'p> }

fn main() {
    let mut x = 0;
    let wrap = Wrap { p: &mut x };
    let s = String::from("str");
    let foo = Foo { a: s, b: wrap };
    std::mem::drop(foo.b);
    x = 1;
    // FIXME ^ Should not error in the future with implicit dtors, only manually implemented ones
}
