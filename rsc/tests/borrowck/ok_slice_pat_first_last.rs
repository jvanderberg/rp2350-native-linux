//@ milestone: M3
//@ expect: accept
// `[first, .., last]` on `&mut [T]`: the two ends are distinct elements.
fn ends(s: &mut [i32]) {
    if let [first, .., last] = s {
        let t = *first;
        *first = *last;
        *last = t;
    }
}

fn main() {
    let mut a = [1, 2, 3, 4];
    ends(&mut a);
    println!("{:?}", a);
}
