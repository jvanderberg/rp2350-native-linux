//@ milestone: M3
//@ expect: E0499
// Two indexes always overlap (plan 5.2), even with different constants.
fn main() {
    let mut a = [1, 2, 3];
    let x = &mut a[0];
    let y = &mut a[1];
    *x += 1;
    *y += 1;
    println!("{}", a[0]);
}
