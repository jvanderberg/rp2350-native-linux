//@ milestone: M3
//@ expect: E0506
// Writing through a `&mut` while a shared reborrow of it is alive.
fn main() {
    let mut x = 1;
    let m = &mut x;
    let s = &*m;
    *m = 2;
    println!("{}", s);
}
