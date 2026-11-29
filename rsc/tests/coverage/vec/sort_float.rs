//@ rank: 2
//@ item: sort_by(|a, b| a.partial_cmp(b).unwrap())
//@ src: std
fn main() {
    let mut v: Vec<f64> = vec![2.5, -1.0, 3.75, 0.0];
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("{:?}", v);
    v.sort_by(|a, b| b.total_cmp(a));
    println!("{:?}", v);
    let max = v.iter().cloned().fold(f64::MIN, f64::max);
    println!("{max}");
}
