//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/object-lifetime/object-lifetime-default-from-rptr-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that the lifetime of the enclosing `&` is used for the object
// lifetime bound.


#![allow(dead_code, unused)]

trait Test {
    fn foo(&self) { }
}

struct SomeStruct<'a> {
    t: &'a mut dyn Test,
    u: &'a mut (dyn Test+'a),
}

fn a<'a>(t: &'a mut dyn Test, mut ss: SomeStruct<'a>) {
    ss.t = t;
}

fn b<'a>(t: &'a mut dyn Test, mut ss: SomeStruct<'a>) {
    ss.u = t;
}

fn c<'a>(t: &'a mut (dyn Test+'a), mut ss: SomeStruct<'a>) {
    ss.t = t;
}

fn d<'a>(t: &'a mut (dyn Test+'a), mut ss: SomeStruct<'a>) {
    ss.u = t;
}


fn main() {
}
