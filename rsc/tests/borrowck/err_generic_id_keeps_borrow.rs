//@ milestone: M5
//@ expect: E0506
// What a generic `id` returns borrows what it was given: assigning to the
// borrowed variable while the result is still used is an error.
fn id<T>(x: T) -> T {
    x
}

fn main() {
    let mut v = 1;
    let r = id(&mut v);
    v = 2;
    *r += 1;
    println!("{}", v);
}
