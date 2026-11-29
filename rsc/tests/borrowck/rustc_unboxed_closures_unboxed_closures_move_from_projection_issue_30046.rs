//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/unboxed-closures/unboxed-closures-move-from-projection-issue-30046.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused)]

fn foo<F>(f: F)
    where F: FnOnce()
{
}

fn main() {
    // Test that this closure is inferred to `FnOnce`
    // because it moves from `y.as<Option::Some>.0`:
    let x = Some(vec![1, 2, 3]);
    foo(|| {
        match x {
            Some(y) => { }
            None => { }
        }
    });

    // Test that this closure is inferred to `FnOnce`
    // because it moves from `y.0`:
    let y = (vec![1, 2, 3], 0);
    foo(|| {
        let x = y.0;
    });
}
