//@ milestone: M6
//@ expect: E0502
// Pushing to a Vec while a `for` iterates it by reference.

fn main() {
    let mut v = vec![1, 2, 3];
    for x in &v {
        if *x == 2 {
            v.push(4);
        }
    }
}
