//@ milestone: M3
//@ expect: E0621
// A named lifetime stored behind an elided one: the elided lifetime
// might be longer.
fn put<'a>(x: &'a i32, slot: &mut &i32) {
    *slot = x;
}

fn main() {
    let a = 1;
    let b = 2;
    let mut r = &a;
    put(&b, &mut r);
    println!("{}", r);
}
