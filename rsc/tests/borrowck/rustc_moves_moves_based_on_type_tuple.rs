//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/moves/moves-based-on-type-tuple.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn dup(x: Box<isize>) -> Box<(Box<isize>,Box<isize>)> {


    Box::new((x, x))
}

fn main() {
    dup(Box::new(3));
}
