//@ rank: 2
//@ item: v.swap(i, j)
//@ src: std
fn main() {
    let mut v = vec!['a', 'b', 'c', 'd'];
    v.swap(0, 3);
    println!("{:?}", v);
    let n = v.len();
    for i in 0..n / 2 {
        v.swap(i, n - 1 - i);
    }
    println!("{:?}", v);
}
