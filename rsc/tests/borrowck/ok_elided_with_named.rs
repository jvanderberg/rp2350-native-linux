//@ milestone: M3
//@ expect: accept
// Elided and named lifetimes side by side, each used within its own
// bounds.
struct Holder<'a> {
    r: &'a i32,
}

fn first<'a>(x: &'a i32, y: &i32) -> &'a i32 {
    if *y > 0 { x } else { x }
}

fn field<'a>(h: &Holder<'a>) -> &'a i32 {
    h.r
}

fn put<'a>(slot: &mut &'a i32, x: &'a i32, _y: &i32) {
    *slot = x;
}

fn main() {
    let a = 1;
    let b = 2;
    let h = Holder { r: &a };
    let mut r = first(&a, &b);
    put(&mut r, field(&h), &b);
    println!("{}", r);
}
