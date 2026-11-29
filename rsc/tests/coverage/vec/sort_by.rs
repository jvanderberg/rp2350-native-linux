//@ rank: 2
//@ item: sort_by(|a, b| b.cmp(a)), sort_by_key
//@ src: std
fn main() {
    let mut v = vec![3, 1, 4, 1, 5, 9, 2, 6];
    v.sort_by(|a, b| b.cmp(a));
    println!("{:?}", v);
    let mut words = vec!["banana", "kiwi", "apple", "fig"];
    words.sort_by_key(|w| w.len());
    println!("{:?}", words);
    words.sort_by(|a, b| a.len().cmp(&b.len()).then(b.cmp(a)));
    println!("{:?}", words);
    let mut pairs = vec![(2, 'b'), (1, 'z'), (2, 'a')];
    pairs.sort_by_key(|&(n, c)| (std::cmp::Reverse(n), c));
    println!("{:?}", pairs);
}
