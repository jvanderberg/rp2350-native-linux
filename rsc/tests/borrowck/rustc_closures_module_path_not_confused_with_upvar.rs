//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/module-path-not-confused-with-upvar.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/29522

#![allow(unused_variables)]
// check that we don't accidentally capture upvars just because their name
// occurs in a path

fn assert_static<T: 'static>(_t: T) {}

mod foo {
    pub fn scope() {}
}

fn main() {
    let scope = &mut 0;
    assert_static(|| {
       foo::scope();
    });
}
