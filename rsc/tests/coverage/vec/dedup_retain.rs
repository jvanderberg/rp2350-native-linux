//@ rank: 2
//@ item: dedup, retain
//@ src: std
fn main() {
    let mut v = vec![1, 1, 2, 3, 3, 3, 1];
    v.dedup();
    println!("{:?}", v);
    let mut w = vec![1, 2, 3, 4, 5, 6];
    w.retain(|&x| x % 2 == 0);
    println!("{:?}", w);
    let mut s = vec!["a".to_string(), "bb".to_string(), "ccc".to_string()];
    s.retain(|x| x.len() != 2);
    println!("{:?}", s);
}
