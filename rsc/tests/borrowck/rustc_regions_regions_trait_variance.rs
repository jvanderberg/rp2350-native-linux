//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/regions/regions-trait-variance.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Issue #12470.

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

impl Drop for B {
    fn drop(&mut self) {
        println!("drop");
    }
}

struct A<'r> {
    p: &'r (dyn X + 'r)
}

fn make_a(p: &dyn X) -> A {
    A{p:p}
}

fn make_make_a<'a>() -> A<'a> {

    let b: Box<B> = Box::new(B {
        i: 1,
    });

    let bb: &B = &*b;
    make_a(bb)
}

fn main() {
    let a = make_make_a();
    println!("{}", a.p.get_i());
}
