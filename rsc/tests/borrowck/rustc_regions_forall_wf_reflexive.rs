//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/forall-wf-reflexive.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that we consider `for<'a> T: 'a` to be sufficient to prove
// that `for<'a> T: 'a`.
//

#![allow(warnings)]

fn self_wf1<T>()
where
    for<'a> T: 'a,
{
    self_wf1::<T>();
}

fn main() {}
