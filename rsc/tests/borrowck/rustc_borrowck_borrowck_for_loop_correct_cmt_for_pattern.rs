//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/borrowck/borrowck-for-loop-correct-cmt-for-pattern.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Issue #16205.



struct Foo {
    a: [Box<isize>; 3],
}

fn main() {
    let mut y = 1;
    let x = Some(&mut y);
    for &a in x.iter() {
    }

    let f = Foo {
        a: [Box::new(3), Box::new(4), Box::new(5)],
    };
    for &a in &f.a {
    }

    let x: Option<Box<_>> = Some(Box::new(1));
    for &a in x.iter() {
    }
}
