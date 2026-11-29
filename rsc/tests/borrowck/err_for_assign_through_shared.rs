//@ milestone: M6
//@ expect: E0594
// Assigning through the shared items of `for x in &v`.

fn main() {
    let mut v = vec![1, 2, 3];
    for x in &v {
        *x = 0;
    }
    v.push(1);
}
