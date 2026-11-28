//@ milestone: M3
//@ expect: accept
// Swapping slice elements through index assignment.
fn swap(a: &mut [i32], i: usize, j: usize) {
    let t = a[i];
    a[i] = a[j];
    a[j] = t;
}

fn reverse(a: &mut [i32]) {
    let n = a.len();
    for i in 0..n / 2 {
        swap(a, i, n - 1 - i);
    }
}

fn main() {
    let mut a = [1, 2, 3, 4, 5];
    reverse(&mut a);
    println!("{:?}", a);
}
