//@ milestone: M3
//@ expect: accept
// A `while` loop advancing an index into a `&mut` slice.
fn compact(a: &mut [i32]) -> usize {
    let mut w = 0;
    let mut r = 0;
    while r < a.len() {
        if a[r] != 0 {
            a[w] = a[r];
            w += 1;
        }
        r += 1;
    }
    w
}

fn main() {
    let mut a = [1, 0, 2, 0, 3];
    let n = compact(&mut a);
    println!("{} {:?}", n, &a[..n]);
}
