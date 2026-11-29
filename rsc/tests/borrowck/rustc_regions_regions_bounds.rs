//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/regions/regions-bounds.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Check that explicit region bounds are allowed on the various
// nominal types (but not on other types) and that they are type
// checked.

struct TupleStruct<'a>(&'a isize);
struct Struct<'a> { x:&'a isize }

fn a_fn1<'a,'b>(e: TupleStruct<'a>) -> TupleStruct<'b> {
    return e;
}

fn a_fn3<'a,'b>(e: Struct<'a>) -> Struct<'b> {
    return e;
}

fn main() { }
