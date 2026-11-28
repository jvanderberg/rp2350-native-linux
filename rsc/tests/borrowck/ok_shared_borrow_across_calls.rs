//@ milestone: M3
//@ expect: accept
// A shared borrow held across calls that only read.
fn total(a: &[i32; 3]) -> i32 {
    a[0] + a[1] + a[2]
}

fn main() {
    let a = [1, 2, 3];
    let r = &a;
    let t1 = total(r);
    let t2 = total(&a);
    let t3 = total(r);
    println!("{} {} {}", t1, t2, t3);
}
