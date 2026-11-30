//@ milestone: M5
//@ expect: E0521,E0597
//@ known: S: G126: E0502 from a turbofish `Box<dyn FnMut>` ascribed `+ 'static` (inferred in rustc); borrowck: E0521 into a higher-ranked dyn FnMut's argument not modelled
// From rustc's tests/ui/regions/regions-nested-fns.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn ignore<T>(t: T) {}

fn nested<'x>(x: &'x isize) {
    let y = 3;
    let mut ay = &y;

    ignore::<Box<dyn for<'z> FnMut(&'z isize)>>(Box::new(|z| {
        ay = x;
        ay = &y;
        ay = z;
    }));

    ignore::< Box<dyn for<'z> FnMut(&'z isize) -> &'z isize>>(Box::new(|z| {
        if false { return x; }
        if false { return ay; }
        return z;
    }));
}

fn main() {}
