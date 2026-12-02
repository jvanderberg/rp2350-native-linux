//@ milestone: M5
//@ expect: E0597
// `T: 'static` on a fn's type parameter: a borrow of a local doesn't
// satisfy it (SigRegions::param_bounds).
fn keep<T: 'static>(_: T) {}

fn main() {
    let x = 5;
    keep(&x);
}
