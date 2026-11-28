//@ milestone: M3
//@ expect: E0506
fn main() {
    let mut a = 1;
    let r = &a;
    a = 2;
    println!("{} {}", r, a);
}
