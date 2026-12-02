//@ milestone: M5
//@ expect: E0506
// From rustc's tests/ui/nll/guarantor-issue-46974.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that NLL analysis propagates lifetimes correctly through
// field accesses, Box accesses, etc.

fn foo(s: &mut (i32,)) -> i32 {
    let t = &mut *s; // this borrow should last for the entire function
    let x = &t.0;
    *s = (2,);
    *x
}

fn bar(s: &Box<(i32,)>) -> &'static i32 {
    &s.0
}

fn main() {
    foo(&mut (0,));
    bar(&Box::new((1,)));
}
