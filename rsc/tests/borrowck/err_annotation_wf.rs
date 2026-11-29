//@ milestone: M5
//@ expect: reject
// A type annotation must be well-formed: in each `&'x T` written, the
// regions written in T outlive 'x (rustc: "lifetime may not live long
// enough"), through ADTs and tuples too.

struct P<'a> {
    x: &'a usize,
}

fn nested<'a, 'b>(_a: &'a usize, _b: &'b usize) {
    let _z: Option<&'b &'a usize> = None;
}

fn adt<'a, 'b>(_a: &'a usize, _b: &'b usize) {
    let _z: Option<&'b P<'a>> = None;
}

fn to_static<'a>(_a: &'a usize) {
    let _z: Option<&'static &'a usize> = None;
}

fn in_tuple<'a, 'b>(a: &'a usize, _b: &'b usize) {
    let _z: (&'a usize, Option<&'b (&'a usize, i32)>) = (a, None);
}

fn main() {
    let _ = (nested, adt, to_static, in_tuple, P { x: &0 });
}
