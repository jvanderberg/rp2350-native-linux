//@ milestone: M3
//@ expect: E0621
// A reference with an elided lifetime stored where a named one is
// required.
fn put<'a>(slot: &mut &'a i32, x: &i32) {
    *slot = x;
}

fn main() {
    let a = 1;
    let b = 2;
    let mut r = &a;
    put(&mut r, &b);
    println!("{}", r);
}
