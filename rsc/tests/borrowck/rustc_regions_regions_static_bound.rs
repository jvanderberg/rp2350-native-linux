//@ milestone: M5
//@ expect: E0521
// From rustc's tests/ui/regions/regions-static-bound.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![warn(unused_lifetimes, redundant_lifetimes)]

fn static_id<'a,'b>(t: &'a ()) -> &'static () where 'a: 'static { t }

fn static_id_indirect<'a,'b>(t: &'a ()) -> &'static ()
    where 'a: 'b, 'b: 'static { t }

fn static_id_wrong_way<'a>(t: &'a ()) -> &'static () where 'static: 'a {
    t
}

fn error(u: &(), v: &()) {
    static_id(&u);
    static_id_indirect(&v);
}

fn main() {}
