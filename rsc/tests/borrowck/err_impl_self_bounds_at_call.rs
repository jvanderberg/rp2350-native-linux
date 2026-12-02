//@ milestone: M5
//@ expect: reject
// A call to a method of `impl<'a, 'b> Foo<'a, 'b>` must prove the self
// type's declared bounds for the lifetimes there (rustc: the user type's
// well-formedness): `'b: 'a` unproven in `foo<'a, 'b>` (rustc's
// user-annotations/wf-self-type).

struct Foo<'a, 'b: 'a>(&'a &'b ());

impl<'a, 'b> Foo<'a, 'b> {
    fn xmute(_a: &'b ()) -> &'a () {
        unreachable!()
    }
}

pub fn foo<'a, 'b>(u: &'b ()) -> &'a () {
    Foo::xmute(u)
}

fn main() {
    let _ = foo(&());
}
