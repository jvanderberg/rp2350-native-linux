//@ milestone: M2
fn part(a: &[i32], lo: usize, hi: usize) -> usize {
    a[lo..hi].len()
}

fn main() {
    let a = [1, 2, 3, 4, 5];
    println!("{}", part(&a, 1, 4));
    println!("{}", part(&a, 2, 9));
}
