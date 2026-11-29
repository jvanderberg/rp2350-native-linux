//@ milestone: M6
//@ expect: reject
// From rustc's tests/ui/closures/2229_closure_analysis/unique-borrows-are-invariant-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// regression test for #112056

fn extend_lifetime<'a, 'b>(x: &mut (&'a str,), y: &'b str) {
    let mut closure = |input| x.0 = input;
    closure(y);
}

fn main() {
    let mut tuple = ("static",);
    {
        let x = String::from("temporary");
        extend_lifetime(&mut tuple, &x);
    }
    println!("{}", tuple.0);
}
