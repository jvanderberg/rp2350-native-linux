//@ milestone: M3
//@ expect: E0499
// A mutable borrow stored outside the loop conflicts with the next iteration's.
fn main() {
    let mut a = [1, 2, 3];
    let mut last = &mut 0;
    for i in 0..3 {
        let r = &mut a[i];
        *last += 1;
        last = r;
    }
    *last += 1;
    println!("{}", a[0]);
}
