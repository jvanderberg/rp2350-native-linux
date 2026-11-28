//@ milestone: M3
//@ expect: accept
// Borrows ending at `continue` in a loop.
fn main() {
    let mut a = [1, -2, 3, -4];
    let mut neg = 0;
    for i in 0..4 {
        let r = &mut a[i];
        if *r < 0 {
            neg += 1;
            continue;
        }
        *r *= 10;
    }
    let s = &a;
    println!("{} {:?}", neg, s);
}
