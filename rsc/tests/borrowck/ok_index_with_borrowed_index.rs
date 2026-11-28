//@ milestone: M3
//@ expect: accept
// Using a borrowed value as an index while the array is mutated.
fn main() {
    let mut a = [10, 20, 30];
    let idx = [2, 0, 1];
    for k in 0..3 {
        let i = &idx[k];
        a[*i] += 1;
    }
    println!("{:?}", a);
}
