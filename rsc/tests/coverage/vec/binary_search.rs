//@ rank: 3
//@ item: binary_search
//@ src: std
fn main() {
    let v = vec![1, 3, 5, 7, 9];
    println!("{:?} {:?} {:?}", v.binary_search(&7), v.binary_search(&4), v.binary_search(&100));
    let pos = v.binary_search(&6).unwrap_or_else(|p| p);
    let mut w = v.clone();
    w.insert(pos, 6);
    println!("{:?}", w);
    println!("{:?}", v.binary_search_by(|x| x.cmp(&3)));
    println!("{}", v.partition_point(|&x| x < 6));
}
