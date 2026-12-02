//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/regions/issue-28848.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Foo<'a, 'b: 'a>(&'a &'b ());

impl<'a, 'b> Foo<'a, 'b> {
    fn xmute(a: &'b ()) -> &'a () {
        unreachable!()
    }
}

pub fn foo<'a, 'b>(u: &'b ()) -> &'a () {
    Foo::<'a, 'b>::xmute(u)
}

fn main() {}
