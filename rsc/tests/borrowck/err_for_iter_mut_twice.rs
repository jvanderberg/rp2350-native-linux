//@ milestone: M6
//@ expect: E0499
// A second mutable borrow inside an `iter_mut` loop over the same Vec.

fn main() {
    let mut v = vec![1, 2, 3];
    for x in v.iter_mut() {
        *x += 1;
        v.clear();
    }
}
