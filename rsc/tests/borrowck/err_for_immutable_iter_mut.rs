//@ milestone: M6
//@ expect: E0596
// `iter_mut` on an immutable local.

fn main() {
    let v = vec![1, 2, 3];
    for x in v.iter_mut() {
        *x += 1;
    }
}
