//@ rank: 2
//@ item: flat_map, flatten
//@ src: std
fn main() {
    let lines = vec!["a b", "c d e"];
    let words: Vec<&str> = lines.iter().flat_map(|l| l.split(' ')).collect();
    println!("{:?}", words);
    let vv = vec![vec![1, 2], vec![3]];
    let flat: Vec<i32> = vv.into_iter().flatten().collect();
    println!("{:?}", flat);
    let pairs: Vec<(i32, i32)> = (1..3).flat_map(|i| (0..2).map(move |j| (i, j))).collect();
    println!("{:?}", pairs);
}
