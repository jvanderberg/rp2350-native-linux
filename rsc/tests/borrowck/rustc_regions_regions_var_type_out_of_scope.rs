//@ milestone: M5
//@ expect: E0716
// From rustc's tests/ui/regions/regions-var-type-out-of-scope.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn id<T>(x: T) -> T { x }

fn foo(cond: bool) {
    // Here we will infer a type that uses the
    // region of the if stmt then block:
    let mut x;

    if cond {
        x = &id(3);
        assert_eq!(*x, 3);
    }
}

fn main() {}
