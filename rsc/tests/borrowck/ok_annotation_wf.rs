//@ milestone: M5
//@ expect: accept
// Well-formed annotations: a bound that proves it, 'static inside, the
// parameter's own type (its implied bound), and `'_` (inferred).

fn bounded<'a, 'b: 'a>(_a: &'a usize, _b: &'b usize) {
    let _z: Option<&'a &'b usize> = None;
}

fn statics<'a>(_a: &'a usize) {
    let _z: Option<&'a &'static usize> = None;
    let _y: Option<&'static &'static usize> = None;
}

fn implied<'a, 'b>(x: &'a &'b usize) {
    let _z: Option<&'a &'b usize> = Some(x);
}

fn inferred<'a>(_a: &'a usize) {
    let _z: Option<&'_ &'a usize> = None;
    let _w: &'a [&'a usize] = &[];
}

fn main() {
    let _ = (bounded, statics, implied, inferred);
}
