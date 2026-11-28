//@ milestone: M3
//@ expect: E0499
// The same element bound twice through two patterns.
fn main() {
    let mut arr = [1, 2];
    let [a, _] = &mut arr;
    let [b, _] = &mut arr;
    *a += 1;
    *b += 1;
    println!("{:?}", arr);
}
