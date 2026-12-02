//@ milestone: M3
//@ expect: accept
// A cursor `&mut` reassigned inside a loop.
fn main() {
    let mut a = [1, 2, 3, 4];
    let mut b = [5, 6, 7, 8];
    let mut cur = &mut a;
    for i in 0..4 {
        cur[i] += 1;
        if i == 1 {
            cur = &mut b;
        }
    }
    println!("{:?} {:?}", a, b);
}
