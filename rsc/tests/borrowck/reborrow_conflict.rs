//@ milestone: M3
//@ expect: E0506
// The shared reborrow is still live when *r is assigned through the &mut.
fn main() {
    let mut a = 1;
    let r = &mut a;
    let s = &*r;
    *r += 1;
    println!("{}", s);
}
