//@ milestone: M5
//@ expect: accept
// Declared `T: 'a` bounds a caller can meet: a `'static` borrow for
// `T: 'static`, a borrow outliving `'a`, and `for<'a> T: 'a` (all
// lifetimes: `'static`) with an owned type.
static N: u32 = 1;

fn keep<T: 'static>(_: T) {}

fn pick<'a, T: 'a>(t: T, _: &'a u8) -> T {
    t
}

fn all<T>(_: T)
where
    for<'a> T: 'a,
{
}

fn main() {
    keep(&N);
    keep("str");
    let y = 1u8;
    let x = 5;
    let r = pick(&x, &y);
    all(7u64);
    println!("{}", r);
}
