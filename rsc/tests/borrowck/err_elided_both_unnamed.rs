//@ milestone: M3
//@ expect: reject
// Two elided lifetimes, one stored into the other: rustc's general
// lifetime error, without a code (not E0621: neither is named).
fn put(x: &i32, slot: &mut &i32) {
    *slot = x;
}

fn main() {
    let a = 1;
    let b = 2;
    let mut r = &a;
    put(&b, &mut r);
    println!("{}", r);
}
