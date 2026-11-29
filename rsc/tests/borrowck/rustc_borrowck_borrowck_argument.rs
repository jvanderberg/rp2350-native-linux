//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/borrowck-argument.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#[derive(Copy, Clone)]
struct S;

impl S {
    fn mutate(&mut self) {
    }
}

fn func(arg: S) {
    arg.mutate();
}

impl S {
    fn method(&self, arg: S) {
        arg.mutate();
    }
}

trait T {
    fn default(&self, arg: S) {
        arg.mutate();
    }
}

impl T for S {}

fn main() {
    let s = S;
    func(s);
    s.method(s);
    s.default(s);
    (|arg: S| { arg.mutate() })(s);
}
