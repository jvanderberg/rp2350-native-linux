//@ milestone: M6
//@ expect: reject
// From rustc's tests/ui/traits/object/issue-44454-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Taken from https://github.com/rust-lang/rust/issues/44454#issue-256435333

trait Animal<X>: 'static {}

fn foo<Y, X>()
where
    Y: Animal<X> + ?Sized,
{
    // `Y` implements `Animal<X>` so `Y` is 'static.
    baz::<Y>()
}

fn bar<'a>(_arg: &'a i32) {
    foo::<dyn Animal<&'a i32>, &'a i32>()
}

fn baz<T: 'static + ?Sized>() {}

fn main() {
    let a = 5;
    bar(&a);
}
