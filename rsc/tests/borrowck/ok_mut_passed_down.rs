//@ milestone: M3
//@ expect: accept
// A `&mut` passed down several calls, then used again by the caller.
fn level3(x: &mut i32) {
    *x += 3;
}

fn level2(x: &mut i32) {
    level3(x);
    *x += 2;
}

fn level1(x: &mut i32) {
    level2(x);
    level2(x);
    *x += 1;
}

fn main() {
    let mut v = 0;
    level1(&mut v);
    let r = &mut v;
    level1(r);
    level1(r);
    println!("{}", v);
}
