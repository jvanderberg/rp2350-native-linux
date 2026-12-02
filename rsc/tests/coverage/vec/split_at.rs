//@ rank: 2
//@ item: split_at, split_first, split_last
//@ src: std
fn main() {
    let v = [1, 2, 3, 4, 5];
    let (l, r) = v.split_at(2);
    println!("{:?} {:?}", l, r);
    if let Some((first, rest)) = v.split_first() { println!("{first} {:?}", rest); }
    if let Some((last, init)) = v.split_last() { println!("{last} {:?}", init); }
    let mut m = [1, 2, 3, 4];
    let (a, b) = m.split_at_mut(2);
    a[0] = b[1];
    println!("{:?}", m);
}
