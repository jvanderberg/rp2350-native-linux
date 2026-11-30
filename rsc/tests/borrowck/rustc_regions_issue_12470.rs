//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/regions/issue-12470.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
trait X {
    fn get_i(&self) -> isize;
}




struct B {
    i: isize
}

impl X for B {
    fn get_i(&self) -> isize {
        self.i
    }
}

struct A<'a> {
    p: &'a (dyn X + 'a)
}

fn make_a<'a>(p: &'a dyn X) -> A<'a> {
    A { p: p }
}

fn make_make_a<'a>() -> A<'a> {
    let b: Box<B> = Box::new(B { i: 1 });
    let bb: &B = &*b;
    make_a(bb)
}

fn main() {
    let _a = make_make_a();
}
