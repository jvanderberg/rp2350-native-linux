//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/traits/object/trait-object-lifetime-conversion.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/47638
#![allow(unused_variables)]
fn id<'c, 'b>(f: &'c &'b dyn Fn(&i32)) -> &'c &'b dyn Fn(&'static i32) {
    f
}

fn main() {
    let f: &dyn Fn(&i32) = &|x| {};
    id(&f);
}
