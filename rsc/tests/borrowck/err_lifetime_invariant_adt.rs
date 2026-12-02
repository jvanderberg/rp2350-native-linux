//@ milestone: M3
//@ expect: reject
// Invariance: W<'a, 'b> can't become W<'a, 'a> even though 'b: 'a.
struct W<'a, 'b> {
    r: &'a mut &'b i32,
}

fn same<'a, 'b: 'a>(w: W<'a, 'b>) -> W<'a, 'a> {
    w
}

fn main() {
    let x = 1;
    let mut p = &x;
    let w = same(W { r: &mut p });
    println!("{}", w.r);
}
