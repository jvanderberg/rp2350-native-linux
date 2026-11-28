//@ milestone: M3
//@ expect: accept
// Covariance: a struct over `&'b` shortens to `&'a`, and one holding
// `&'a mut T` is still covariant in 'a.
struct R<'a> {
    r: &'a i32,
}

struct M<'a> {
    m: &'a mut i32,
}

fn shorter<'a, 'b: 'a>(x: R<'b>) -> R<'a> {
    x
}

fn shorter_mut<'a, 'b: 'a>(x: M<'b>) -> M<'a> {
    x
}

fn main() {
    let v = 5;
    let mut w = 6;
    let r = shorter(R { r: &v });
    let m = shorter_mut(M { m: &mut w });
    *m.m += *r.r;
    println!("{}", w);
}
