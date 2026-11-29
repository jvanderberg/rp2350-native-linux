//@ rank: 1
//@ item: sort, sort_unstable, reverse
//@ src: std
fn main() {
    let mut v = vec![5, 3, 8, 1, 9, 2];
    v.sort();
    println!("{:?}", v);
    v.reverse();
    println!("{:?}", v);
    let mut w = vec![3, 1, 2];
    w.sort_unstable();
    println!("{:?}", w);
    let mut s = vec!["b", "c", "a"];
    s.sort();
    println!("{:?} {}", s, v.is_sorted());
}
