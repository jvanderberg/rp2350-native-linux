//@ milestone: M3
//@ expect: accept
// Working on two halves of a slice through subslices, one after the other.
fn sum(a: &[i32]) -> i32 {
    let mut s = 0;
    for i in 0..a.len() {
        s += a[i];
    }
    s
}

fn double(a: &mut [i32]) {
    for i in 0..a.len() {
        a[i] *= 2;
    }
}

fn main() {
    let mut a = [1, 2, 3, 4, 5, 6];
    double(&mut a[..3]);
    let lo = sum(&a[..3]);
    let hi = sum(&a[3..]);
    double(&mut a[3..]);
    println!("{} {} {:?}", lo, hi, a);
}
