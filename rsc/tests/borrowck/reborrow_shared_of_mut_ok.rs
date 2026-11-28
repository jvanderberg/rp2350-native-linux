//@ milestone: M3
//@ expect: accept
// A shared reborrow of a &mut, used before the &mut is used again.
fn read(x: &i32) -> i32 {
    *x
}

fn main() {
    let mut a = 1;
    let r = &mut a;
    let s = &*r;
    let v = read(s);
    *r += v;
    println!("{}", a);
}
