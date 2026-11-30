//@ rank: 2
//@ item: extend, extend_from_slice, append
//@ src: std
fn main() {
    let mut v = vec![1, 2];
    v.extend(vec![3, 4]);
    v.extend_from_slice(&[5, 6]);
    v.extend([7].iter());
    let mut w = vec![8, 9];
    v.append(&mut w);
    v.extend((10..12).map(|x| x * 10));
    println!("{:?} {:?}", v, w);
}
