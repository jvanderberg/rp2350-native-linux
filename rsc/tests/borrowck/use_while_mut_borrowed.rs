//@ milestone: M3
//@ expect: E0503
fn main() {
    let mut a = 1;
    let r = &mut a;
    let b = a + 1;
    *r += 1;
    println!("{}", b);
}
