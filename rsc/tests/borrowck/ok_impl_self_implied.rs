//@ milestone: M5
//@ expect: accept
//@ known: E: SigRegions.self_ty not filled yet (borrowck takes the self type's implied bounds once it is)
// A method may assume its impl's self type is well-formed (rustc's implied
// bounds): `Foo<'a, 'b>` with `'b: 'a`, declared or implied by a field
// `&'a &'b ()`, even where no parameter mentions `Self`.

struct Declared<'a, 'b: 'a>(&'a &'b ());

impl<'a, 'b> Declared<'a, 'b> {
    fn shorten(x: &'b ()) -> &'a () {
        x
    }
}

struct Inferred<'a, 'b>(&'a &'b ());

impl<'a, 'b> Inferred<'a, 'b> {
    fn shorten(x: &'b ()) -> &'a () {
        x
    }
}

struct S<'a>(&'a ());

impl<'a> S<'a> {
    fn get(x: &'a &'static ()) -> &'a () {
        *x
    }
}

fn main() {
    let u = ();
    let _ = Declared::shorten(&u);
    let _ = Inferred::shorten(&u);
    let _ = S::get(&&());
}
